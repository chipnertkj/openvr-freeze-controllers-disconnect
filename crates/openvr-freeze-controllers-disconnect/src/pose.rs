//! Tracks controller poses and freezes disconnected controllers at their last
//! valid pose.

use std::sync::LazyLock;

use openvr_driver_sys::{
    DriverPose_t, Prop_InputProfilePath_String, Prop_ManufacturerName_String,
    Prop_ModelNumber_String, Prop_RegisteredDeviceType_String, Prop_SerialNumber_String,
    TrackedDeviceClass_Controller, TrackedDeviceClass_Invalid, TrackedDeviceIndex_t,
    TrackingResult_Running_OK, k_unMaxTrackedDeviceCount,
};
use parking_lot::Mutex;
use serde::Serialize;

use crate::{
    config::{Decision, Rules},
    properties,
};

/// The maximum number of tracked devices supported by `OpenVR` (converted to
/// usize).
const MAX_TRACKED_DEVICES: usize = k_unMaxTrackedDeviceCount as _;

/// Checks if a pose is valid.
const fn is_valid_sample(pose: &DriverPose_t) -> bool {
    pose.deviceIsConnected && pose.poseIsValid && pose.result == TrackingResult_Running_OK
}

/// Modifies a pose to a freeze pose (valid empty pose for a connected device).
const fn freeze_pose(mut pose: DriverPose_t) -> DriverPose_t {
    pose.poseTimeOffset = 0.;
    pose.vecVelocity = [0.; _];
    pose.vecAcceleration = [0.; _];
    pose.vecAngularVelocity = [0.; _];
    pose.vecAngularAcceleration = [0.; _];
    pose.result = TrackingResult_Running_OK;
    pose.poseIsValid = true;
    pose.deviceIsConnected = true;
    pose
}

/// Identifying strings of a device.
/// Empty if `OpenVR` provides none.
#[derive(Debug, Clone, Default)]
pub(super) struct Identity {
    /// Manufacturer name.
    pub manufacturer: String,
    /// Model number.
    pub model: String,
    /// Serial number.
    pub serial: String,
    /// Registered device type.
    pub device_type: String,
    /// Input profile path.
    pub input_profile: String,
}

/// What is known about a device seen this session.
#[derive(Debug, Clone)]
struct Device {
    /// Whether the device is a controller.
    is_controller: bool,
    /// Result of applying the configured filters.
    decision: Decision,
    /// Identifying strings.
    identity: Identity,
}

/// One device in the report.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct ReportEntry<'a> {
    /// Manufacturer name.
    #[serde(skip_serializing_if = "str::is_empty")]
    manufacturer: &'a str,
    /// Model number.
    #[serde(skip_serializing_if = "str::is_empty")]
    model: &'a str,
    /// Serial number.
    #[serde(skip_serializing_if = "str::is_empty")]
    serial: &'a str,
    /// Registered device type.
    #[serde(rename = "type", skip_serializing_if = "str::is_empty")]
    device_type: &'a str,
    /// Input profile path.
    #[serde(skip_serializing_if = "str::is_empty")]
    input_profile: &'a str,
    /// How the driver treats the device.
    status: &'static str,
}

/// Driver state.
#[derive(Debug)]
struct PoseFreezer {
    /// The last valid pose for each tracked device.
    last_valid: Box<[Option<DriverPose_t>]>,
    /// Devices seen this session, by index.
    devices: Box<[Option<Device>]>,
    /// Rules that determine which controllers may freeze.
    rules: Rules,
    /// Whether the device report changed since it was last taken.
    dirty: bool,
}

impl Default for PoseFreezer {
    fn default() -> Self {
        Self {
            last_valid: vec![None; MAX_TRACKED_DEVICES].into_boxed_slice(),
            devices: vec![None; MAX_TRACKED_DEVICES].into_boxed_slice(),
            rules: Rules::default(),
            dirty: true,
        }
    }
}

impl PoseFreezer {
    /// Returns the saved pose for a disconnected controller when one is
    /// available.
    ///
    /// # Safety
    ///
    /// Any published properties interface must remain live and callable through
    /// classification of this pose.
    unsafe fn filter(
        &mut self,
        device_id: TrackedDeviceIndex_t,
        incoming: &DriverPose_t,
    ) -> DriverPose_t {
        if device_id == 0 || (device_id as usize) >= MAX_TRACKED_DEVICES {
            return *incoming;
        }
        let idx = device_id as usize;

        if self.devices[idx].is_none() {
            // SAFETY: OpenVR keeps its properties interface alive for the pose
            // callback.
            if let Some(device) = unsafe { read_device(device_id) } {
                self.insert(idx, device);
            }
        }
        if !self.devices[idx]
            .as_ref()
            .is_some_and(|device| device.is_controller && device.decision == Decision::Allowed)
        {
            return *incoming;
        }
        let slot = &mut self.last_valid[idx];
        if incoming.deviceIsConnected {
            if is_valid_sample(incoming) {
                *slot = Some(*incoming);
            }
            return *incoming;
        }
        slot.map_or(*incoming, freeze_pose)
    }

    /// Remembers a newly seen device.
    fn insert(&mut self, idx: usize, mut device: Device) {
        device.decision = self.rules.decision(&device.identity);
        self.devices[idx] = Some(device);
        self.dirty = true;
    }

    /// Replaces the device filters and applies them to known devices.
    fn set_rules(&mut self, rules: Rules) {
        self.rules = rules;
        for (device, last_valid) in self.devices.iter_mut().zip(&mut self.last_valid) {
            let Some(device) = device else { continue };
            device.decision = self.rules.decision(&device.identity);
            if device.decision != Decision::Allowed {
                *last_valid = None;
            }
        }
        self.dirty = true;
    }

    /// Returns the device report if it may have changed.
    fn take_report(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        let mut entries: Vec<ReportEntry<'_>> = self
            .devices
            .iter()
            .flatten()
            .filter_map(|device| {
                device.is_controller.then_some(ReportEntry {
                    manufacturer: &device.identity.manufacturer,
                    model: &device.identity.model,
                    serial: &device.identity.serial,
                    device_type: &device.identity.device_type,
                    input_profile: &device.identity.input_profile,
                    status: match device.decision {
                        Decision::Allowed => "freezing enabled",
                        Decision::NotAllowed => "not allowed",
                        Decision::Ignored => "ignored",
                    },
                })
            })
            .collect();
        // A stable order avoids rewrites when only device indices differ.
        entries.sort_unstable();
        entries.dedup();
        serde_json::to_string_pretty(&entries).ok()
    }
}

/// Reads the class and identity of a device.
///
/// # Safety
/// Any published properties interface must remain live and callable through
/// this call, and `device_id` must be a valid device index.
unsafe fn read_device(device_id: TrackedDeviceIndex_t) -> Option<Device> {
    // SAFETY: Guaranteed by the caller.
    let class = unsafe { properties::device_class(device_id) }?;
    if class == TrackedDeviceClass_Invalid {
        return None;
    }
    let text = |property| {
        // SAFETY: Guaranteed by the caller.
        unsafe { properties::device_string(device_id, property) }.unwrap_or_default()
    };
    Some(Device {
        is_controller: class == TrackedDeviceClass_Controller,
        decision: Decision::Allowed,
        identity: Identity {
            manufacturer: text(Prop_ManufacturerName_String),
            model: text(Prop_ModelNumber_String),
            serial: text(Prop_SerialNumber_String),
            device_type: text(Prop_RegisteredDeviceType_String),
            input_profile: text(Prop_InputProfilePath_String),
        },
    })
}

/// Pose history for the active driver.
static FREEZER: LazyLock<Mutex<PoseFreezer>> = LazyLock::new(|| Mutex::new(PoseFreezer::default()));

/// Filters a pose using the shared per-device state.
///
/// # Safety
/// Any published properties interface must remain live and callable until this
/// pose update returns.
pub(super) unsafe fn pose_update(
    device_id: TrackedDeviceIndex_t,
    pose: &DriverPose_t,
) -> DriverPose_t {
    // SAFETY: This function requires the properties interface to stay live.
    unsafe { FREEZER.lock().filter(device_id, pose) }
}

/// Replaces the device filters.
pub(super) fn set_rules(rules: Rules) {
    FREEZER.lock().set_rules(rules);
}

/// Returns the device report if it may have changed.
pub(super) fn take_report() -> Option<String> {
    FREEZER.lock().take_report()
}

/// Forgets all per-session state.
pub(super) fn reset() {
    *FREEZER.lock() = PoseFreezer::default();
}

/// Regression coverage for the per-device pose cache.
#[cfg(test)]
mod tests {
    use openvr_driver_sys::k_unMaxTrackedDeviceCount;

    use super::*;

    /// A controller with the given manufacturer.
    fn controller(manufacturer: &str) -> Device {
        Device {
            is_controller: true,
            decision: Decision::Allowed,
            identity: Identity {
                manufacturer: manufacturer.into(),
                ..Identity::default()
            },
        }
    }

    /// Adding a rule releases an already frozen controller.
    #[test]
    fn ignore_rule_releases_frozen_controller() {
        let mut freezer = PoseFreezer::default();
        freezer.insert(1, controller("LucidVR"));
        let good = DriverPose_t {
            deviceIsConnected: true,
            poseIsValid: true,
            result: TrackingResult_Running_OK,
            ..DriverPose_t::default()
        };
        let lost = DriverPose_t::default();
        // SAFETY: The cached device means no properties interface is needed.
        unsafe { freezer.filter(1, &good) };
        // SAFETY: As above.
        assert!(unsafe { freezer.filter(1, &lost) }.deviceIsConnected);

        freezer.set_rules(Rules {
            ignored: Some(crate::config::Rule::parse_all("manufacturer=LucidVR")),
            ..Rules::default()
        });

        // SAFETY: As above.
        assert!(!unsafe { freezer.filter(1, &lost) }.deviceIsConnected);
    }

    /// The first pose can arrive for the highest valid device index.
    #[test]
    fn first_pose_at_last_device_index_passes_through() {
        let mut freezer = PoseFreezer::default();
        let incoming = DriverPose_t {
            deviceIsConnected: true,
            vecPosition: [1., 2., 3.],
            ..DriverPose_t::default()
        };
        // SAFETY: This test does not publish an OpenVR properties interface.
        let filtered = unsafe { freezer.filter(k_unMaxTrackedDeviceCount - 1, &incoming) };
        assert!(filtered.deviceIsConnected);
        assert_eq!(
            filtered.vecPosition.map(f64::to_bits),
            incoming.vecPosition.map(f64::to_bits)
        );
    }

    /// Verifies reconnecting without a valid pose still keeps the last valid
    /// pose.
    #[test]
    fn keeps_pose_across_bad_reconnect() {
        let mut freezer = PoseFreezer::default();
        freezer.insert(1, controller("Example"));
        let good = DriverPose_t {
            deviceIsConnected: true,
            poseIsValid: true,
            result: TrackingResult_Running_OK,
            vecPosition: [1., 2., 3.],
            ..DriverPose_t::default()
        };
        let lost = DriverPose_t::default();
        let bad = DriverPose_t {
            deviceIsConnected: true,
            ..lost
        };

        for pose in [good, lost, bad] {
            // SAFETY: The cached class means no properties interface is needed.
            unsafe { freezer.filter(1, &pose) };
        }
        // SAFETY: As above.
        let out = unsafe { freezer.filter(1, &lost) };

        assert!(out.deviceIsConnected);
        assert_eq!(
            out.vecPosition.map(f64::to_bits),
            good.vecPosition.map(f64::to_bits)
        );
    }
}
