//! Installs and removes the host pose callback and forwards filtered poses.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::atomic::{AtomicPtr, Ordering},
};

use openvr_driver_sys::{DriverPose_t, IVRServerDriverHost, IVRServerDriverHost__bindgen_vtable};

use crate::pose::pose_update;

/// Slot index of the pose callback in the generated host vtable.
const POSE_UPDATED_VTABLE_SLOT: usize = std::mem::offset_of!(
    IVRServerDriverHost__bindgen_vtable,
    IVRServerDriverHost_TrackedDevicePoseUpdated
) / std::mem::size_of::<*mut c_void>();

/// ABI of the host pose callback.
type TrackedDevicePoseUpdatedFn = unsafe extern "C" fn(
    this: *mut IVRServerDriverHost,
    which: u32,
    new_pose: *const DriverPose_t,
    size: u32,
);

/// Host whose pose callback is currently patched.
static HOST_INSTANCE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// Original host callback, published before the replacement is installed.
static ORIG_POSE_UPDATED: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Installs the pose hook and saves the original callback on success.
///
/// # Safety
///
/// - `host` must be a live host for the generated interface version and remain
///   live until uninstallation.
/// - Install once per lifecycle with pose dispatch quiescent.
pub(super) unsafe fn install(host: NonNull<IVRServerDriverHost>) {
    // SAFETY: The host version matches the generated slot and the caller
    // excludes dispatch.
    let hooked = unsafe {
        write_vtable_slot(
            host.cast(),
            POSE_UPDATED_VTABLE_SLOT,
            hooked_pose_updated as _,
            Some(&ORIG_POSE_UPDATED),
        )
    };
    if hooked {
        HOST_INSTANCE.store(host.as_ptr().cast(), Ordering::Release);
    }
}

/// Restores the original pose callback.
///
/// # Safety
///
/// - The patched host and its vtable must still be live.
/// - Pose dispatch must remain quiescent through uninstallation.
pub(super) unsafe fn uninstall() {
    let host_ptr = HOST_INSTANCE.swap(std::ptr::null_mut(), Ordering::AcqRel);
    let original_ptr = ORIG_POSE_UPDATED.load(Ordering::Acquire);
    if let Some(host) = NonNull::new(host_ptr)
        && !original_ptr.is_null()
    {
        // SAFETY: The live host owns the slot and the saved callback has the
        // matching ABI.
        unsafe {
            write_vtable_slot(host, POSE_UPDATED_VTABLE_SLOT, original_ptr, None);
        }
    }
    ORIG_POSE_UPDATED.store(std::ptr::null_mut(), Ordering::Release);
}

/// Replaces a host vtable entry during the `OpenVR` lifecycle callbacks.
///
/// # Safety
/// - `instance` must point to a live host object whose first field is its
///   vtable pointer.
/// - `slot_index` must identify an initialized function pointer in that vtable.
/// - `replacement` must have the same signature and calling convention as the
///   slot.
/// - The caller must prevent races with all dispatches and mutations of the
///   slot while patching it and keep the replacement callable until the
///   original is restored.
unsafe fn write_vtable_slot(
    instance: NonNull<c_void>,
    slot_index: usize,
    replacement: *mut c_void,
    save_original_to: Option<&AtomicPtr<c_void>>,
) -> bool {
    // SAFETY: The live host object starts with its vtable pointer.
    let vtable = unsafe { *instance.as_ptr().cast::<*mut *mut c_void>() };
    if vtable.is_null() {
        return false;
    }
    // SAFETY: The caller provides an index within this non-null vtable.
    let slot = unsafe { vtable.add(slot_index) };
    let byte_len = std::mem::size_of::<*mut c_void>();
    let Ok(mapping) = region::query(slot) else {
        return false;
    };
    // SAFETY: The slot is within a live vtable. Installation and removal run
    // during OpenVR lifecycle callbacks, which must exclude concurrent mutation
    // of this slot.
    let Ok(_protection) = (unsafe {
        region::protect_with_handle(
            slot,
            byte_len,
            mapping.protection() | region::Protection::WRITE,
        )
    }) else {
        return false;
    };
    if let Some(target) = save_original_to {
        // SAFETY: The slot is initialized and readable under the caller's
        // vtable contract.
        let original = unsafe { slot.read() };
        target.store(original, Ordering::Release);
    }

    // SAFETY: The protection change succeeded and the replacement matches the
    // slot ABI.
    unsafe { *slot = replacement };
    true
}

/// Filters a pose and forwards it to the saved host callback.
///
/// # Safety
/// - `this` and the pose arguments must satisfy the original host callback's
///   contract.
/// - A non-null `new_pose` with the expected size must point to an aligned,
///   initialized pose readable for the call.
/// - The original host callback and installed interfaces must remain live
///   throughout this call.
/// - The original callback must consume the forwarded pose synchronously.
unsafe extern "C" fn hooked_pose_updated(
    this: *mut IVRServerDriverHost,
    which: u32,
    new_pose: *const DriverPose_t,
    size: u32,
) {
    let original_ptr = ORIG_POSE_UPDATED.load(Ordering::Acquire);
    if original_ptr.is_null() {
        return;
    }
    // SAFETY: original is stored before this hook is written into the vtable.
    let original_fn: TrackedDevicePoseUpdatedFn = unsafe { std::mem::transmute(original_ptr) };
    if new_pose.is_null() || size as usize != std::mem::size_of::<DriverPose_t>() {
        // SAFETY: Forward the original OpenVR arguments unchanged.
        unsafe { original_fn(this, which, new_pose, size) };
        return;
    }
    // SAFETY: OpenVR supplies an aligned, initialized pose for a non-null
    // matching-size update.
    let incoming = unsafe { new_pose.read() };
    // SAFETY: The installed runtime interfaces remain live throughout this
    // callback.
    let filtered = unsafe { pose_update(which, &incoming) };
    // SAFETY: The stack pose matches the checked size and lives through the
    // synchronous call.
    unsafe { original_fn(this, which, &raw const filtered, size) };
}
