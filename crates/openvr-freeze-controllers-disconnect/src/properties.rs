//! Reads device properties from the runtime-owned properties interface.

use std::{
    ffi::CStr,
    ptr::NonNull,
    sync::atomic::{AtomicPtr, Ordering},
};

use openvr_driver_sys::{
    ETrackedDeviceClass, ETrackedDeviceProperty, IVRProperties, IVRProperties__bindgen_vtable,
    Prop_DeviceClass_Int32, PropertyContainerHandle_t, PropertyRead_t, PropertyTypeTag_t,
    TrackedDeviceIndex_t, TrackedProp_Success, k_ulInvalidPropertyContainer, k_unInt32PropertyTag,
    k_unStringPropertyTag,
};

/// Runtime-owned properties interface used while processing poses.
static PROPS_INSTANCE: AtomicPtr<IVRProperties> = AtomicPtr::new(std::ptr::null_mut());

/// Publishes the properties interface for subsequent pose callbacks.
///
/// # Safety
///
/// A non-null interface must have the generated layout and remain live and
/// callable until it is cleared and all readers have finished.
pub(super) unsafe fn set_interface(props: *mut IVRProperties) {
    PROPS_INSTANCE.store(props, Ordering::Release);
}

/// Stops publishing the properties interface to new readers.
pub(super) fn clear_interface() {
    PROPS_INSTANCE.store(std::ptr::null_mut(), Ordering::Release);
}

/// Reads the class of a tracked device from `OpenVR`'s property store.
///
/// # Safety
/// - A published properties interface must remain live and callable for the
///   duration of this call.
/// - The device index must be within the runtime's tracked-device index range.
pub(super) unsafe fn device_class(device_id: TrackedDeviceIndex_t) -> Option<ETrackedDeviceClass> {
    // SAFETY: The caller guarantees a valid device index and a live properties
    // interface.
    let value = unsafe { read_device_i32(device_id, Prop_DeviceClass_Int32) }?;
    // The property is Int32.
    // The generated enum can be signed or unsigned.
    Some(ETrackedDeviceClass::from_ne_bytes(value.to_ne_bytes()))
}

/// Reads a string property of a tracked device.
///
/// # Safety
/// Same requirements as [`device_class`].
pub(super) unsafe fn device_string(
    device_id: TrackedDeviceIndex_t,
    property: ETrackedDeviceProperty,
) -> Option<String> {
    let props = NonNull::new(PROPS_INSTANCE.load(Ordering::Acquire))?;
    // SAFETY: The published interface and its vtable are live.
    let vtable = unsafe { (*props.as_ptr()).vtable_.as_ref() }?;
    // SAFETY: The caller provides a valid device index.
    let container = unsafe {
        (vtable.IVRProperties_TrackedDeviceToPropertyContainer)(props.as_ptr(), device_id)
    };
    // SAFETY: The container was obtained from this interface.
    unsafe { container_string(container, property) }
}

/// Reads a string property from a property container.
///
/// # Safety
/// - The published properties interface must remain live for this call.
/// - `container` must be invalid or a container of that interface.
pub(super) unsafe fn container_string(
    container: PropertyContainerHandle_t,
    property: ETrackedDeviceProperty,
) -> Option<String> {
    if container == k_ulInvalidPropertyContainer {
        return None;
    }
    let props = NonNull::new(PROPS_INSTANCE.load(Ordering::Acquire))?;
    // SAFETY: The published interface and its vtable are live.
    let vtable = unsafe { (*props.as_ptr()).vtable_.as_ref() }?;

    let mut buffer = [0u8; 1024];
    // SAFETY: A byte array matches the string tag and any bytes are valid.
    unsafe {
        read_property(
            props,
            vtable,
            container,
            property,
            k_unStringPropertyTag,
            &mut buffer,
        )
    }?;
    let text = CStr::from_bytes_until_nul(&buffer).ok()?;
    Some(text.to_string_lossy().into_owned())
}

/// Reads a single Int32 property for a tracked device.
///
/// # Safety
/// - The cached properties interface must remain live and callable for this
///   read.
/// - `device_id` must be within the runtime's tracked-device index range.
unsafe fn read_device_i32(
    device_id: TrackedDeviceIndex_t,
    property: ETrackedDeviceProperty,
) -> Option<i32> {
    let props = NonNull::new(PROPS_INSTANCE.load(Ordering::Acquire))?;
    // SAFETY: The runtime supplies this interface and its vtable for the
    // lifetime of the callback.
    let vtable = unsafe { (*props.as_ptr()).vtable_.as_ref() }?;
    // SAFETY: The object matches the vtable and device_id is an OpenVR device
    // index.
    let container = unsafe {
        (vtable.IVRProperties_TrackedDeviceToPropertyContainer)(props.as_ptr(), device_id)
    };
    if container == k_ulInvalidPropertyContainer {
        return None;
    }

    let mut value = 0i32;
    // SAFETY: The container belongs to this interface and the Int32 tag matches
    // the i32 storage.
    unsafe {
        read_property(
            props,
            vtable,
            container,
            property,
            k_unInt32PropertyTag,
            &mut value,
        )
    }?;
    Some(value)
}

/// Reads one property into caller-provided storage and checks its reported
/// type.
///
/// # Safety
///
/// - `props` and `vtable` must belong to the same live properties interface.
/// - `container` must be a valid property container from that interface.
/// - `T` must match the property representation and alignment for
///   `expected_tag`. All writes the runtime may make must leave a valid value
///   of `T`.
/// - The runtime must respect the supplied buffer size and use the buffer only
///   during the call.
unsafe fn read_property<T>(
    props: NonNull<IVRProperties>,
    vtable: &IVRProperties__bindgen_vtable,
    container: PropertyContainerHandle_t,
    property: ETrackedDeviceProperty,
    expected_tag: PropertyTypeTag_t,
    buffer: &mut T,
) -> Option<()> {
    let mut read = PropertyRead_t {
        prop: property,
        pvBuffer: std::ptr::from_mut(buffer).cast(),
        unBufferSize: u32::try_from(size_of::<T>()).ok()?,
        unTag: expected_tag,
        unRequiredBufferSize: 0,
        eError: TrackedProp_Success,
    };
    // SAFETY: The live interface owns the container and the request describes a
    // writable buffer.
    let result = unsafe {
        (vtable.IVRProperties_ReadPropertyBatch)(props.as_ptr(), container, &raw mut read, 1)
    };
    (result == TrackedProp_Success
        && read.eError == TrackedProp_Success
        && read.unTag == expected_tag)
        .then_some(())
}
