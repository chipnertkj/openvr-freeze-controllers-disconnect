//! Exposes the provider object and coordinates its runtime lifecycle.

use std::{
    ffi::{CStr, c_char, c_void},
    path::Path,
    ptr::NonNull,
};

use openvr_driver_sys::{
    EVRInitError, IServerTrackedDeviceProvider, IServerTrackedDeviceProvider__bindgen_vtable,
    IServerTrackedDeviceProvider_Version, IVRDriverContext, IVRProperties_Version,
    IVRServerDriverHost_Version, Prop_InstallPath_String, VRInitError_Init_InterfaceNotFound,
    VRInitError_None,
};

use crate::{config, pose, pose_hook, properties};

/// Holds the generated provider object in static storage.
#[repr(transparent)]
struct ProviderObject(IServerTrackedDeviceProvider);

// SAFETY: The object points to an immutable static vtable. Callbacks do not
// mutate it.
unsafe impl Sync for ProviderObject {}

/// Acquires runtime interfaces and installs the pose callback.
///
/// # Safety
/// - A non-null `ctx` must point to a live driver context with the generated
///   layout and a valid vtable if present.
/// - Any interfaces it returns successfully must match the requested versions
///   and remain live through cleanup.
/// - Call once per lifecycle, with host pose dispatch quiescent during
///   installation.
unsafe extern "C" fn init(
    _this: *mut IServerTrackedDeviceProvider,
    ctx: *mut IVRDriverContext,
) -> EVRInitError {
    let Some(ctx_ptr) = NonNull::new(ctx) else {
        return VRInitError_Init_InterfaceNotFound;
    };

    // SAFETY: Init receives a live context that provides the requested
    // interface versions.
    let Ok(host) = (unsafe { get_interface(ctx_ptr, IVRServerDriverHost_Version) }) else {
        return VRInitError_None;
    };

    // SAFETY: The same context remains live and the properties version is
    // NUL-terminated.
    if let Ok(props) = unsafe { get_interface(ctx_ptr, IVRProperties_Version) }
        && !props.is_null()
    {
        // SAFETY: The negotiated interface matches the type and remains live
        // through cleanup.
        unsafe { properties::set_interface(props.cast()) };
        // SAFETY: The context is live and the properties interface published.
        unsafe { start_config(ctx_ptr) };
    }
    if let Some(host_ptr) = NonNull::new(host.cast()) {
        // SAFETY: The negotiated host matches the generated layout and dispatch
        // is quiescent.
        unsafe { pose_hook::install(host_ptr) };
    }
    VRInitError_None
}

/// Loads the rule list from the driver's install directory.
///
/// # Safety
/// `context` must point to a live driver context, and the properties interface
/// must be published.
unsafe fn start_config(context: NonNull<IVRDriverContext>) {
    // SAFETY: The caller guarantees a live context.
    let Some(vtable) = (unsafe { (*context.as_ptr()).vtable_.as_ref() }) else {
        return;
    };
    // SAFETY: The context matches this vtable.
    let driver = unsafe { (vtable.IVRDriverContext_GetDriverHandle)(context.as_ptr()) };
    // SAFETY: The driver handle is this driver's property container.
    if let Some(path) = unsafe { properties::container_string(driver, Prop_InstallPath_String) } {
        config::start(Path::new(&path));
    }
}

/// Looks up a versioned interface through the driver context.
///
/// # Safety
/// - `context` must point to a live driver context with a valid vtable if
///   present.
/// - `version` must be a NUL-terminated interface name.
/// - Before dereferencing the result, the caller must check for null and use
///   the type and lifetime associated with the requested interface version.
unsafe fn get_interface(
    context: NonNull<IVRDriverContext>,
    version: &[u8],
) -> Result<*mut c_void, EVRInitError> {
    // SAFETY: The caller guarantees a live context and a valid vtable if
    // present.
    let vtable = unsafe { (*context.as_ptr()).vtable_.as_ref() }
        .ok_or(VRInitError_Init_InterfaceNotFound)?;
    let mut error = VRInitError_None;
    // SAFETY: The context matches this vtable, the name is NUL-terminated, and
    // error is writable.
    let interface = unsafe {
        (vtable.IVRDriverContext_GetGenericInterface)(
            context.as_ptr(),
            version.as_ptr().cast(),
            &raw mut error,
        )
    };
    if error == VRInitError_None {
        Ok(interface)
    } else {
        Err(error)
    }
}

/// Restores the host callback and releases the cached interface pointers.
///
/// # Safety
/// - Call after initialization and before the runtime releases the cached
///   interfaces.
/// - No pose callbacks may be running or start during cleanup.
/// - The patched host vtable must remain mapped until its original entry is
///   restored.
unsafe extern "C" fn cleanup(_this: *mut IServerTrackedDeviceProvider) {
    // SAFETY: The host remains live and dispatch is quiescent during cleanup.
    unsafe { pose_hook::uninstall() };
    config::stop();
    pose::reset();
    properties::clear_interface();
}

/// Returns the null-terminated list of provider interface versions.
extern "C" fn interface_versions(_this: *mut IServerTrackedDeviceProvider) -> *const *const c_char {
    #[repr(transparent)]
    /// Stores pointers to immutable static version strings.
    struct SyncPtrs<const N: usize>([*const c_char; N]);
    // SAFETY: The sole instance contains immutable static strings and a null
    // pointer.
    unsafe impl<const N: usize> Sync for SyncPtrs<N> {}
    /// Provider version followed by the null terminator.
    static INTERFACE_VERSIONS: SyncPtrs<2> = SyncPtrs([
        IServerTrackedDeviceProvider_Version.as_ptr().cast(),
        std::ptr::null(),
    ]);

    INTERFACE_VERSIONS.0.as_ptr()
}

/// Reloads the rule list and updates the device report when due.
extern "C" fn run_frame(_this: *mut IServerTrackedDeviceProvider) {
    config::poll();
}
/// Allows the runtime to enter standby.
const extern "C" fn should_block_standby_mode(_this: *mut IServerTrackedDeviceProvider) -> bool {
    false
}
/// Accepts the runtime standby notification.
const extern "C" fn enter_standby(_this: *mut IServerTrackedDeviceProvider) {}
/// Accepts the runtime wake notification.
const extern "C" fn leave_standby(_this: *mut IServerTrackedDeviceProvider) {}

/// Callbacks in the layout generated from the `OpenVR` header.
static PROVIDER_VTABLE: IServerTrackedDeviceProvider__bindgen_vtable =
    IServerTrackedDeviceProvider__bindgen_vtable {
        IServerTrackedDeviceProvider_Init: init,
        IServerTrackedDeviceProvider_Cleanup: cleanup,
        IServerTrackedDeviceProvider_GetInterfaceVersions: interface_versions,
        IServerTrackedDeviceProvider_RunFrame: run_frame,
        IServerTrackedDeviceProvider_ShouldBlockStandbyMode: should_block_standby_mode,
        IServerTrackedDeviceProvider_EnterStandby: enter_standby,
        IServerTrackedDeviceProvider_LeaveStandby: leave_standby,
    };

/// Singleton provider returned to the runtime.
static PROVIDER: ProviderObject = ProviderObject(IServerTrackedDeviceProvider {
    vtable_: &raw const PROVIDER_VTABLE,
});

/// Returns the driver provider requested by `OpenVR`.
///
/// # Safety
/// - A non-null `iface_name` must point to a readable NUL-terminated string.
/// - A non-null `rc` must point to a writable, aligned integer.
/// - The caller must treat the returned provider object as immutable and use
///   the matching ABI.
#[unsafe(no_mangle)]
unsafe extern "C" fn HmdDriverFactory(iface_name: *const c_char, rc: *mut i32) -> *mut c_void {
    // The factory takes an int pointer even when EVRInitError is unsigned.
    let success = i32::from_ne_bytes(VRInitError_None.to_ne_bytes());
    let interface_not_found = i32::from_ne_bytes(VRInitError_Init_InterfaceNotFound.to_ne_bytes());
    if let Some(name_ptr) = NonNull::new(iface_name.cast_mut()) {
        // SAFETY: The entry point requires a readable NUL-terminated name when
        // non-null.
        let name = unsafe { CStr::from_ptr(name_ptr.as_ptr()) };
        if name.to_bytes_with_nul() == IServerTrackedDeviceProvider_Version {
            if !rc.is_null() {
                // SAFETY: The entry point requires non-null return-code
                // pointers to be writable.
                unsafe { *rc = success };
            }
            return (&raw const PROVIDER.0).cast_mut().cast();
        }
    }
    if !rc.is_null() {
        // SAFETY: The entry point requires non-null return-code pointers to be
        // writable.
        unsafe { *rc = interface_not_found };
    }
    std::ptr::null_mut()
}
