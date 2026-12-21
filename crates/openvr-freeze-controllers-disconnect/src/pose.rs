//! Tracks controller poses and freezes disconnected controllers at their last
//! valid pose.

use std::sync::LazyLock;

use openvr_driver_sys::{
    DriverPose_t, TrackedDeviceClass_Controller, TrackedDeviceClass_Invalid, TrackedDeviceIndex_t,
    TrackingResult_Running_OK, k_unMaxTrackedDeviceCount,
};
use parking_lot::Mutex;

use crate::properties;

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

/// Driver state.
#[derive(Debug)]
struct PoseFreezer {
    /// The last valid pose for each tracked device.
    last_valid: Box<[Option<DriverPose_t>]>,
    /// Cache of whether each tracked device is a controller.
    is_controller: [Option<bool>; MAX_TRACKED_DEVICES],
}

impl Default for PoseFreezer {
    fn default() -> Self {
        Self {
            last_valid: vec![None; MAX_TRACKED_DEVICES].into_boxed_slice(),
            is_controller: [None; MAX_TRACKED_DEVICES],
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

        let known = self.is_controller[idx].or_else(|| {
            // SAFETY: OpenVR keeps its properties interface alive for the pose
            // callback.
            let class = unsafe { properties::device_class(device_id) }?;
            if class == TrackedDeviceClass_Invalid {
                return None;
            }
            let is_ctrl = class == TrackedDeviceClass_Controller;
            self.is_controller[idx] = Some(is_ctrl);
            Some(is_ctrl)
        });
        if known != Some(true) {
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
}

/// Filters a pose using the shared per-device state.
///
/// # Safety
/// Any published properties interface must remain live and callable until this
/// pose update returns.
pub(super) unsafe fn pose_update(
    device_id: TrackedDeviceIndex_t,
    pose: &DriverPose_t,
) -> DriverPose_t {
    /// Pose history for the active driver.
    static FREEZER: LazyLock<Mutex<PoseFreezer>> =
        LazyLock::new(|| Mutex::new(PoseFreezer::default()));
    // SAFETY: This function requires the properties interface to stay live.
    unsafe { FREEZER.lock().filter(device_id, pose) }
}

/// Regression coverage for the per-device pose cache.
#[cfg(test)]
mod tests {
    use openvr_driver_sys::k_unMaxTrackedDeviceCount;

    use super::*;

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
        freezer.is_controller[1] = Some(true);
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
