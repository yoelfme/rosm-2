//! The versioned bridge mapping format (#191), typed here so the simulation
//! configuration v3 reader types its `bridge` block (#321); rosm-bridge
//! re-exports it.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MappingKind {
    Clock,
    Pose,
    Imu,
    Twist,
    /// `gz.msgs.Odometry` to `nav_msgs/msg/Odometry` with declared frames (#209).
    Odometry,
    /// `gz.msgs.Pose_V` to `tf2_msgs/msg/TFMessage`, frames from each entry (#210).
    Tf,
    /// `gz.msgs.Model` to `sensor_msgs/msg/JointState`, no frame (#211).
    JointState,
    /// `gz.msgs.LaserScan` to `sensor_msgs/msg/LaserScan` through a leased
    /// shared-memory ring; the descriptor rides the exchange (#213).
    LaserScan,
    /// `gz.msgs.Image` to `sensor_msgs/msg/Image` through the same ring,
    /// with the gz pixel format mapped to the ROS encoding (#214).
    Image,
    /// `geometry_msgs/msg/TwistStamped` to `gz.msgs.Twist`, twist's rules (#322).
    TwistStamped,
    /// `gz.msgs.CameraInfo` to `sensor_msgs/msg/CameraInfo` (#322).
    CameraInfo,
    /// `gz.msgs.PointCloudPacked` to `sensor_msgs/msg/PointCloud2` through
    /// the bulk ring (#322).
    PointCloud2,
    /// `std_msgs/msg/Int32` to `gz.msgs.Int32`, no frame (#322).
    Int32,
    /// `std_msgs/msg/String` to `gz.msgs.StringMsg`, no frame (#322).
    String,
    /// `gz.msgs.NavSat` to `sensor_msgs/msg/NavSatFix` (#322).
    NavSatFix,
    /// `gz.msgs.Int32` to `std_msgs/msg/Int32`, no frame (#330).
    Int32ToRos,
}
impl MappingKind {
    /// Every kind, for the document drift test; extend it with the enum.
    pub const ALL: [MappingKind; 16] = [
        MappingKind::Clock,
        MappingKind::Pose,
        MappingKind::Imu,
        MappingKind::Twist,
        MappingKind::Odometry,
        MappingKind::Tf,
        MappingKind::JointState,
        MappingKind::LaserScan,
        MappingKind::Image,
        MappingKind::TwistStamped,
        MappingKind::CameraInfo,
        MappingKind::PointCloud2,
        MappingKind::Int32,
        MappingKind::String,
        MappingKind::NavSatFix,
        MappingKind::Int32ToRos,
    ];
    /// The kinds whose samples travel through a bulk ring, not as JSON.
    pub fn is_bulk(&self) -> bool {
        matches!(
            self,
            MappingKind::LaserScan | MappingKind::Image | MappingKind::PointCloud2
        )
    }
    /// The ROS → Gazebo kinds: commands, delivered reliably.
    pub fn is_command(&self) -> bool {
        matches!(
            self,
            MappingKind::Twist
                | MappingKind::TwistStamped
                | MappingKind::Int32
                | MappingKind::String
        )
    }
}
/// Mappings per set and the queue depth of each, the limits table of
/// docs/development/bridge.md's exchange budget (#212).
pub const MAX_MAPPINGS: usize = 32;
pub const QUEUE_DEPTH: std::ops::RangeInclusive<u16> = 1..=64;
/// The ring of a bulk mapping (#213, spec #184): `buffers` leased buffers of
/// `max_bytes` each, in POSIX shared memory the session creates. The limits
/// table of docs/development/bridge.md states these bounds.
pub const BULK_DEFAULT_BUFFERS: u16 = 3;
pub const BULK_MAX_BUFFERS: u16 = 16;
pub const BULK_MAX_BYTES: u32 = 1 << 26;
/// Consecutive full rings a reliable bulk mapping tolerates before the
/// bridge faults (#215). Above the startup drops bridge.md records (17 scans
/// at 5 Hz with three buffers before #218, 4 after), so a reliable scan
/// survives the first ROS exchange's wait for rclpy.
pub const BULK_DEFAULT_FAULT_AFTER: u16 = 32;
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bulk {
    #[serde(default = "default_buffers")]
    pub buffers: u16,
    pub max_bytes: u32,
    /// Always written, so bridge.json gives the native the count.
    #[serde(default = "default_fault_after")]
    pub fault_after: u16,
}
fn default_buffers() -> u16 {
    BULK_DEFAULT_BUFFERS
}
fn default_fault_after() -> u16 {
    BULK_DEFAULT_FAULT_AFTER
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reliability {
    BestEffort,
    Reliable,
}
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Qos {
    pub reliability: Reliability,
    pub depth: u16,
}
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub id: String,
    pub kind: MappingKind,
    pub gz_topic: String,
    pub ros_topic: String,
    pub frame_id: Option<String>,
    /// The odometry's child frame; absent leaves the ROS field empty (#209)
    /// and is not written, so mapping sets without it keep their form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_frame_id: Option<String>,
    pub entity: Option<String>,
    /// The ring of a bulk kind, refused on the others; not written when
    /// absent so mapping sets without it keep their form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulk: Option<Bulk>,
    pub qos: Qos,
}
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MappingSet {
    pub version: u16,
    pub mappings: Vec<Mapping>,
}
impl MappingSet {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 || self.mappings.is_empty() || self.mappings.len() > MAX_MAPPINGS {
            return Err(format!("unsupported mapping version or count (1..{MAX_MAPPINGS})").into());
        }
        let mut ids = BTreeSet::new();
        let mut ros = BTreeSet::new();
        let mut gz = BTreeSet::new();
        for m in &self.mappings {
            let name = |n: &str| {
                !n.is_empty()
                    && n.len() <= 160
                    && n.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'/')
            };
            if !name(&m.id)
                || m.id.contains('/')
                || !ids.insert(&m.id)
                || !name(&m.gz_topic)
                || !name(&m.ros_topic)
                || !m.gz_topic.starts_with('/')
                || !m.ros_topic.starts_with('/')
                || m.gz_topic.contains("//")
                || m.ros_topic.contains("//")
                || !ros.insert(&m.ros_topic)
                || !gz.insert(&m.gz_topic)
                || !QUEUE_DEPTH.contains(&m.qos.depth)
            {
                return Err("invalid/duplicate mapping name, topic or queue depth".into());
            }
            if [
                MappingKind::Clock,
                MappingKind::Int32,
                MappingKind::String,
                MappingKind::Int32ToRos,
            ]
            .contains(&m.kind)
            {
                if m.frame_id.is_some() || m.entity.is_some() {
                    return Err(format!(
                        "{} has no spatial frame/entity: frame_id and entity are refused",
                        serde_json::to_value(&m.kind)?.as_str().unwrap_or_default()
                    )
                    .into());
                }
            } else if m.kind == MappingKind::Tf {
                if m.frame_id.is_some() {
                    return Err(
                        "tf declares no frame_id: each Pose_V entry carries its frames".into(),
                    );
                }
            } else if m.kind == MappingKind::JointState {
                if m.frame_id.is_some() {
                    return Err(
                        "joint_state takes its joint names from the sample and declares no frame_id"
                            .into(),
                    );
                }
            } else if m.kind == MappingKind::Pose && m.frame_id.is_none() {
                return Err(
                    "pose requires explicit frame_id: a Pose_V entry has no frame to copy".into(),
                );
            } else if m.frame_id.as_deref().is_some_and(|f| !name(f)) {
                return Err("frame_id is not a valid frame name".into());
            }
            // An absent frame_id copies the Gazebo header's frame at run time (#322).
            if m.kind == MappingKind::Pose {
                if !m
                    .entity
                    .as_deref()
                    .is_some_and(|s| name(s) && !s.contains('/'))
                {
                    return Err("pose requires a unique top-level model entity name".into());
                }
            } else if m.entity.is_some() {
                return Err("entity selector is only supported for pose mapping".into());
            }
            if let Some(child) = m.child_frame_id.as_deref() {
                if m.kind != MappingKind::Odometry {
                    return Err("child_frame_id is only supported for odometry mapping".into());
                }
                if !name(child) {
                    return Err("odometry child_frame_id is not a valid frame name".into());
                }
            }
            match &m.bulk {
                Some(_) if !m.kind.is_bulk() => {
                    return Err(
                        "bulk is only supported for laser_scan, image and point_cloud2 mappings"
                            .into(),
                    );
                }
                None if m.kind.is_bulk() => {
                    return Err(
                        "laser_scan, image and point_cloud2 require bulk { buffers, max_bytes }"
                            .into(),
                    );
                }
                Some(bulk) if !(1..=BULK_MAX_BUFFERS).contains(&bulk.buffers) => {
                    return Err(format!("bulk buffers must be 1..={BULK_MAX_BUFFERS}").into());
                }
                Some(bulk) if !(1..=BULK_MAX_BYTES).contains(&bulk.max_bytes) => {
                    return Err(format!("bulk max_bytes must be 1..={BULK_MAX_BYTES}").into());
                }
                Some(bulk) if bulk.fault_after == 0 => {
                    return Err("bulk fault_after must be at least 1".into());
                }
                _ => {}
            }
            if m.kind.is_command() && m.qos.reliability != Reliability::Reliable {
                return Err("a ROS to Gazebo command requires reliable delivery".into());
            }
            if [MappingKind::Twist, MappingKind::TwistStamped].contains(&m.kind)
                && (m.frame_id.as_deref() != Some("body")
                    || m.qos.reliability != Reliability::Reliable)
            {
                return Err(
                    "Twist requires explicit body-frame semantics and reliable command delivery"
                        .into(),
                );
            }
            // Measured (#214): best effort delivered 43 of 282 frames over loopback.
            if m.kind == MappingKind::Image && m.qos.reliability != Reliability::Reliable {
                return Err("image requires reliable delivery: an image is many UDP fragments over loopback and best effort loses most of them".into());
            }
        }
        Ok(())
    }
}
