//! The Scene ROS overlays (#354, spec #349): `/scan` points, the `/odom`
//! path of the last 30 s and each `/tf` frame's axes, drawn by the scene
//! worker from the observer's feed, with the nearest-return readout and the
//! latest `/rosout` line.
use crate::state::{OutputSource, WorkbenchState};
use crate::tokens;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

/// One overlay of the Scene's Overlays menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneOverlay {
    Scan,
    Odom,
    Tf,
}

impl SceneOverlay {
    pub const ALL: [Self; 3] = [Self::Scan, Self::Odom, Self::Tf];
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Scan => "sensor_msgs/msg/LaserScan",
            Self::Odom => "nav_msgs/msg/Odometry",
            Self::Tf => "tf2_msgs/msg/TFMessage",
        }
    }
    /// The topic name chosen first when several have the type.
    fn usual_topic(self) -> &'static str {
        match self {
            Self::Scan => "/scan",
            Self::Odom => "/odom",
            Self::Tf => "/tf",
        }
    }
    fn what(self, topic: &str) -> String {
        match self {
            Self::Scan => format!("{topic} points"),
            Self::Odom => format!("{topic} path, last 30 s"),
            Self::Tf => format!("{topic} frames"),
        }
    }
    fn short_type(self) -> &'static str {
        match self {
            Self::Scan => "LaserScan",
            Self::Odom => "Odometry",
            Self::Tf => "TF",
        }
    }
}

/// One row of the Overlays menu: its label, and why it is disabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayRow {
    pub overlay: SceneOverlay,
    pub label: String,
    pub on: bool,
    pub reason: Option<String>,
}

/// The overlay topics' latest messages, as the observer sent them.
#[derive(Clone, Debug, Default)]
pub struct SceneFeed {
    scan: Option<Value>,
    /// The `/odom` positions of the last 30 s by message stamp, and the
    /// frame they are in.
    path: VecDeque<(u64, [f64; 3])>,
    odom: Option<Value>,
    /// Each TF child frame's parent and pose in it.
    tf: BTreeMap<String, (String, Pose)>,
    /// Counts each change, so the scene thread sends only new geometry.
    pub revision: u64,
}

/// A translation and an `x y z w` quaternion, as ROS sends them.
type Pose = [f64; 7];
const IDENTITY: Pose = [0., 0., 0., 0., 0., 0., 1.];
const PATH_NS: u64 = 30_000_000_000;
/// The axis length and width of a TF frame, in metres, so the axes read at
/// the default camera distance in both themes (#357).
const AXIS: f64 = 0.5;
const AXIS_WIDTH: f64 = 0.06;
/// Caps that keep one overlay request under the 64 KiB channel.
const SCAN_POINTS: usize = 1000;
const PATH_POINTS: usize = 250;
/// The `/odom` path's width on the ground and its lift above the grid, so
/// it reads as a solid line in both themes (#350).
const PATH_WIDTH: f64 = 0.04;
const PATH_LIFT: f64 = 0.01;
/// Each frame's axes are 36 points, so 16 frames keep the request small.
const FRAMES: usize = 16;

fn pose(value: &Value) -> Option<Pose> {
    let items = value.as_array()?;
    let mut pose = IDENTITY;
    for (slot, item) in pose.iter_mut().zip(items) {
        *slot = item.as_f64().filter(|v| v.is_finite())?;
    }
    (items.len() == 7).then_some(pose)
}

fn rotate(q: &[f64], v: [f64; 3]) -> [f64; 3] {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let t = [
        2. * (y * v[2] - z * v[1]),
        2. * (z * v[0] - x * v[2]),
        2. * (x * v[1] - y * v[0]),
    ];
    [
        v[0] + w * t[0] + y * t[2] - z * t[1],
        v[1] + w * t[1] + z * t[0] - x * t[2],
        v[2] + w * t[2] + x * t[1] - y * t[0],
    ]
}

fn apply(p: &Pose, v: [f64; 3]) -> [f64; 3] {
    let r = rotate(&p[3..], v);
    [r[0] + p[0], r[1] + p[1], r[2] + p[2]]
}

fn compose(a: &Pose, b: &Pose) -> Pose {
    let t = apply(a, [b[0], b[1], b[2]]);
    let (ax, ay, az, aw) = (a[3], a[4], a[5], a[6]);
    let (bx, by, bz, bw) = (b[3], b[4], b[5], b[6]);
    [
        t[0],
        t[1],
        t[2],
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// A configuration model's pose, translation then `x y z w`, if it has one,
/// on the ground: the spawn height is a drop, and the robot lands at z 0.
pub fn spawn_pose(model: &Value) -> Option<[f64; 7]> {
    let (position, orientation) = (&model["pose"]["position"], &model["pose"]["orientation"]);
    let items = position.as_array()?.iter().chain(orientation.as_array()?);
    let mut spawn = pose(&Value::Array(items.cloned().collect()))?;
    spawn[2] = 0.;
    Some(spawn)
}

/// The nearest valid range of a LaserScan feed: a non-finite range (the
/// `.inf` and `.nan` spellings, or any non-number) and a range outside
/// `[range_min, range_max]` are skipped, never an error (#104).
pub fn nearest_return(scan: &Value) -> Option<f64> {
    let (min, max) = (scan["range_min"].as_f64()?, scan["range_max"].as_f64()?);
    scan["ranges"]
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .filter(|r| r.is_finite() && (min..=max).contains(r))
        .min_by(f64::total_cmp)
}

/// Now in wall-clock nanoseconds.
fn received_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// Keep a millimetre, so a request stays small.
fn mm(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}

/// The path as a flat triangle strip `PATH_WIDTH` wide, lifted above the
/// grid: a left and a right point per path point, facing up (#350).
fn ribbon(path: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut strip = Vec::with_capacity(2 * path.len());
    for (i, p) in path.iter().enumerate() {
        let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let (nx, ny) = if length > 0. {
            (
                -dy / length * PATH_WIDTH / 2.,
                dx / length * PATH_WIDTH / 2.,
            )
        } else {
            (0., PATH_WIDTH / 2.)
        };
        let z = p[2] + PATH_LIFT;
        strip.extend([[p[0] + nx, p[1] + ny, z], [p[0] - nx, p[1] - ny, z]]);
    }
    strip
}

/// An axis from `a` to `b` as a flat quad `AXIS_WIDTH` wide across `side`,
/// lifted above the grid: two triangles drawn from both faces, so the
/// marker's culling never hides it (#357).
fn quad(a: [f64; 3], b: [f64; 3], side: [f64; 3]) -> [[f64; 3]; 12] {
    let at = |p: [f64; 3], s: f64| {
        [
            p[0] + s * side[0] * AXIS_WIDTH / 2.,
            p[1] + s * side[1] * AXIS_WIDTH / 2.,
            p[2] + s * side[2] * AXIS_WIDTH / 2. + PATH_LIFT,
        ]
    };
    let (a0, a1, b0, b1) = (at(a, -1.), at(a, 1.), at(b, -1.), at(b, 1.));
    [a0, a1, b1, a0, b1, b0, a0, b1, a1, a0, b0, b1]
}

/// Every `n`th item so at most `cap` stay.
fn thin<T: Copy>(items: &[T], cap: usize) -> impl Iterator<Item = T> + '_ {
    items
        .iter()
        .copied()
        .step_by(items.len().div_ceil(cap).max(1))
}

fn layer(points: impl IntoIterator<Item = [f64; 3]>, token: &str) -> Value {
    let points: Vec<f64> = points.into_iter().flatten().map(mm).collect();
    let rgb = tokens::color(token);
    let color: Vec<f64> = [16, 8, 0]
        .iter()
        .map(|shift| ((rgb >> shift) & 0xff) as f64 / 255.)
        .collect();
    json!({"points": points, "color": color})
}

impl WorkbenchState {
    /// The topics of `overlay`'s type on the graph, the usual name first.
    fn overlay_topics(&self, overlay: SceneOverlay) -> Vec<String> {
        let mut topics: Vec<String> = self
            .graph
            .as_ref()
            .and_then(|graph| graph["topics"].as_array())
            .into_iter()
            .flatten()
            .filter(|topic| {
                topic["types"]
                    .as_array()
                    .is_some_and(|types| types.iter().any(|t| t == overlay.type_name()))
            })
            .filter_map(|topic| topic["name"].as_str().map(str::to_owned))
            .collect();
        topics.sort_by_key(|topic| topic != overlay.usual_topic());
        topics
    }
    /// The Overlays menu (#354): one row for each overlay, named after the
    /// topic it draws, disabled with its reason when the graph has no topic
    /// of its type.
    pub fn overlay_rows(&self) -> Vec<OverlayRow> {
        SceneOverlay::ALL
            .into_iter()
            .map(|overlay| {
                let topics = self.overlay_topics(overlay);
                let reason = if self.graph.is_none() {
                    Some("The graph is not connected.".to_owned())
                } else if topics.is_empty() {
                    Some(format!("No {} topic on the graph.", overlay.short_type()))
                } else {
                    None
                };
                OverlayRow {
                    overlay,
                    label: overlay.what(topics.first().map_or(overlay.usual_topic(), |t| t)),
                    on: self.scene_overlays[overlay as usize] && reason.is_none(),
                    reason,
                }
            })
            .collect()
    }
    /// The overlays whose feed the drawn overlays need: the scan is placed
    /// through TF, or at the odometry pose.
    fn fed(&self) -> [bool; 3] {
        let [scan, odom, tf] = self.scene_overlays;
        [scan, odom || scan, tf || scan]
    }
    /// The topics the observer reads for the overlays that are on: the
    /// menu's topic, and for TF every TF topic, so `/tf_static` frames
    /// join `/tf` ones.
    pub fn scene_feed_topics(&self) -> Value {
        let fed = self.fed();
        SceneOverlay::ALL
            .into_iter()
            .filter(|overlay| fed[*overlay as usize])
            .flat_map(|overlay| {
                let topics = self.overlay_topics(overlay);
                let count = if overlay == SceneOverlay::Tf {
                    topics.len()
                } else {
                    1
                };
                topics
                    .into_iter()
                    .take(count)
                    .map(move |topic| json!({"topic": topic, "type": overlay.type_name()}))
            })
            .collect()
    }
    /// Turn overlays on and off; a feed no overlay needs is forgotten.
    pub fn set_scene_overlays(&mut self, on: [bool; 3]) {
        self.scene_overlays = on;
        let [scan, odom, tf] = self.fed();
        let feed = &mut self.scene_feed;
        if !scan {
            feed.scan = None;
        }
        if !odom {
            feed.odom = None;
            feed.path.clear();
        }
        if !tf {
            feed.tf.clear();
        }
        feed.revision += 1;
    }
    /// One observer feed (#354). A path stamp that goes back, as after a
    /// world reset, starts a new path.
    pub fn apply_scene_feed(&mut self, value: Value) {
        let feed = &mut self.scene_feed;
        match value["type"].as_str() {
            Some(t) if t == SceneOverlay::Scan.type_name() => feed.scan = Some(value),
            Some(t) if t == SceneOverlay::Odom.type_name() => {
                let (Some(stamp), Some(p)) = (value["stamp_ns"].as_u64(), pose(&value["pose"]))
                else {
                    return;
                };
                // An unstamped message is placed at its receipt time, so the
                // 30 s trim still works (#349).
                let stamp = if stamp == 0 { received_ns() } else { stamp };
                if feed.path.back().is_some_and(|(last, _)| *last > stamp) {
                    feed.path.clear();
                }
                feed.path.push_back((stamp, [p[0], p[1], p[2]]));
                while feed
                    .path
                    .front()
                    .is_some_and(|(first, _)| first + PATH_NS < stamp)
                {
                    feed.path.pop_front();
                }
                feed.odom = Some(value);
            }
            Some(t) if t == SceneOverlay::Tf.type_name() => {
                for transform in value["transforms"].as_array().into_iter().flatten() {
                    if let (Some(parent), Some(child), Some(p)) = (
                        transform["parent"].as_str(),
                        transform["child"].as_str(),
                        pose(&transform["pose"]),
                    ) {
                        feed.tf.insert(child.to_owned(), (parent.to_owned(), p));
                    }
                }
            }
            _ => return,
        }
        feed.revision += 1;
    }
    /// The odometry frame: the `/odom` message's frame, else `odom`. The
    /// overlays place it at the robot's spawn pose (#360).
    // shortcut: assumes odometry starts at zero at spawn (DiffDrive, AckermannSteering); a world-frame odometry such as gz OdometryPublisher would be offset twice, read a world-to-odom transform if one shows up.
    fn world_frame(&self) -> &str {
        self.scene_feed
            .odom
            .as_ref()
            .and_then(|odom| odom["frame"].as_str())
            .filter(|frame| !frame.is_empty())
            .unwrap_or("odom")
    }
    /// `frame`'s pose in the world frame through the TF tree, if it reaches it.
    fn in_world(&self, frame: &str) -> Option<Pose> {
        let world = self.world_frame();
        let mut pose = IDENTITY;
        let mut current = frame;
        for _ in 0..=self.scene_feed.tf.len() {
            if current == world {
                return Some(pose);
            }
            let (parent, in_parent) = self.scene_feed.tf.get(current)?;
            pose = compose(in_parent, &pose);
            current = parent;
        }
        None
    }
    /// The overlay request for the scene worker: each layer's world points
    /// and token colour, empty for an overlay that is off or not received.
    pub fn overlay_geometry(&self) -> Value {
        let feed = &self.scene_feed;
        let on = |overlay: SceneOverlay| self.scene_overlays[overlay as usize];
        let mut scan = Vec::new();
        if let Some(value) = feed.scan.as_ref().filter(|_| on(SceneOverlay::Scan)) {
            // A scan frame the TF tree does not reach is drawn at the odometry pose.
            let sensor = value["frame"]
                .as_str()
                .and_then(|frame| self.in_world(frame))
                .or_else(|| pose(&feed.odom.as_ref()?["pose"]));
            if let (Some(sensor), Some(angle_min), Some(step), Some(min), Some(max)) = (
                sensor,
                value["angle_min"].as_f64(),
                value["angle_increment"].as_f64(),
                value["range_min"].as_f64(),
                value["range_max"].as_f64(),
            ) {
                for (i, range) in value["ranges"].as_array().into_iter().flatten().enumerate() {
                    if let Some(r) = range
                        .as_f64()
                        .filter(|r| r.is_finite() && (min..=max).contains(r))
                    {
                        let angle = angle_min + i as f64 * step;
                        scan.push(apply(&sensor, [r * angle.cos(), r * angle.sin(), 0.]));
                    }
                }
            }
        }
        let path: Vec<[f64; 3]> = if on(SceneOverlay::Odom) {
            let points: Vec<[f64; 3]> = feed.path.iter().map(|(_, p)| *p).collect();
            ribbon(&thin(&points, PATH_POINTS).collect::<Vec<_>>())
        } else {
            Vec::new()
        };
        let mut axes: [Vec<[f64; 3]>; 3] = Default::default();
        if on(SceneOverlay::Tf) {
            let world = self.world_frame().to_owned();
            let frames = std::iter::once(&world).chain(feed.tf.keys()).take(FRAMES);
            for frame in frames.filter_map(|frame| self.in_world(frame)) {
                let origin = [frame[0], frame[1], frame[2]];
                for (i, axis) in axes.iter_mut().enumerate() {
                    let mut unit = [0.; 3];
                    unit[i] = AXIS;
                    // X and Y lie flat across the frame's Y and X; Z stands across X.
                    let mut side = [0.; 3];
                    side[if i == 0 { 1 } else { 0 }] = 1.;
                    axis.extend(quad(origin, apply(&frame, unit), rotate(&frame[3..], side)));
                }
            }
        }
        let [x, y, z] = axes;
        // Every layer is in the odometry frame; the spawn pose places it in the world (#360).
        let spawn = self.robot_spawn.unwrap_or(IDENTITY);
        let world = |points: Vec<[f64; 3]>| points.into_iter().map(move |p| apply(&spawn, p));
        json!({
            "scan": layer(world(thin(&scan, SCAN_POINTS).collect()), "overlay-scan"),
            "path": layer(world(path), "overlay-path"),
            "x": layer(world(x), "axis-x"),
            "y": layer(world(y), "axis-y"),
            "z": layer(world(z), "axis-z"),
        })
    }
    /// "Nearest return 0.42 m" while the `/scan` overlay is on (#354).
    pub fn nearest_return_label(&self) -> Option<String> {
        let row = &self.overlay_rows()[SceneOverlay::Scan as usize];
        if !row.on {
            return None;
        }
        Some(match &self.scene_feed.scan {
            None => "Nearest return, waiting for the first scan".to_owned(),
            Some(scan) => match nearest_return(scan) {
                Some(range) => format!("Nearest return {range:.2} m"),
                None => "No return in range".to_owned(),
            },
        })
    }
    /// The latest `/rosout` line, its node then its text (#354).
    pub fn latest_rosout(&self) -> Option<String> {
        self.log
            .iter()
            .rev()
            .find(|line| line.source == OutputSource::Rosout)
            .map(|line| format!("[{}] {}", line.node, line.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(topics: &[(&str, &str)]) -> Value {
        json!({"topics": topics.iter().map(|(name, kind)| json!({"name": name, "types": [kind]})).collect::<Vec<_>>()})
    }

    #[test]
    fn nearest_return_skips_infinite_nan_and_out_of_range_values() {
        // The observer spells inf and NaN as finite_json does (#104).
        let scan = json!({"range_min": 0.12, "range_max": 3.5,
            "ranges": [".inf", "-.inf", ".nan", 0.05, 4.0, 0.42, 1.3, null]});
        assert_eq!(nearest_return(&scan), Some(0.42));
        let none = json!({"range_min": 0.12, "range_max": 3.5, "ranges": [".inf", ".nan"]});
        assert_eq!(nearest_return(&none), None);
        assert_eq!(nearest_return(&json!({"ranges": [1.0]})), None);

        let mut state = WorkbenchState {
            graph: Some(graph(&[("/scan", "sensor_msgs/msg/LaserScan")])),
            ..Default::default()
        };
        assert_eq!(state.nearest_return_label(), None, "overlay off");
        state.set_scene_overlays([true, false, false]);
        state.apply_scene_feed(json!({"type": "tf2_msgs/msg/TFMessage", "transforms": [
            {"parent": "odom", "child": "base_scan", "pose": [0, 0, 0.2, 0, 0, 0, 1]}]}));
        state.apply_scene_feed(
            json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
            "frame": "base_scan", "angle_min": 0.0, "angle_increment": 0.1,
            "range_min": 0.12, "range_max": 3.5, "ranges": [".inf", 0.42, ".nan"]}),
        );
        assert_eq!(
            state.nearest_return_label().as_deref(),
            Some("Nearest return 0.42 m")
        );
        // Only the finite ray is drawn, 0.42 m out at 0.1 rad, at the
        // sensor's height; the TF frames are not drawn with TF off.
        let geometry = state.overlay_geometry();
        assert_eq!(geometry["scan"]["points"], json!([0.418, 0.042, 0.2]));
        assert_eq!(geometry["x"]["points"], json!([]));
    }

    #[test]
    fn the_menu_lists_overlay_topics_and_says_why_one_is_missing() {
        let mut state = WorkbenchState::default();
        let reasons: Vec<_> = state.overlay_rows().into_iter().map(|r| r.reason).collect();
        assert!(
            reasons
                .iter()
                .all(|r| r.as_deref() == Some("The graph is not connected."))
        );
        state.graph = Some(graph(&[
            ("/f1/odom", "nav_msgs/msg/Odometry"),
            ("/tf_static", "tf2_msgs/msg/TFMessage"),
            ("/tf", "tf2_msgs/msg/TFMessage"),
        ]));
        state.set_scene_overlays([true, true, true]);
        let rows = state.overlay_rows();
        assert_eq!(rows[0].label, "/scan points");
        assert_eq!(
            rows[0].reason.as_deref(),
            Some("No LaserScan topic on the graph.")
        );
        assert!(!rows[0].on, "a missing topic is never on");
        assert_eq!(rows[1].label, "/f1/odom path, last 30 s");
        assert_eq!(rows[2].label, "/tf frames");
        assert!(rows[1].on && rows[2].on);
        assert_eq!(
            state.scene_feed_topics(),
            json!([
                {"topic": "/f1/odom", "type": "nav_msgs/msg/Odometry"},
                {"topic": "/tf", "type": "tf2_msgs/msg/TFMessage"},
                {"topic": "/tf_static", "type": "tf2_msgs/msg/TFMessage"},
            ])
        );
    }

    #[test]
    fn the_path_keeps_30_s_and_frames_chain_to_the_world() {
        let mut state = WorkbenchState::default();
        state.set_scene_overlays([false, true, true]);
        for second in [0u64, 10, 31] {
            state.apply_scene_feed(json!({"type": "nav_msgs/msg/Odometry", "frame": "odom",
                "stamp_ns": second * 1_000_000_000, "pose": [second as f64, 0, 0, 0, 0, 0, 1]}));
        }
        // A ribbon along X: a left and a right point per path point (#350).
        assert_eq!(
            state.overlay_geometry()["path"]["points"],
            json!([
                10.0, 0.02, 0.01, 10.0, -0.02, 0.01, 31.0, 0.02, 0.01, 31.0, -0.02, 0.01
            ])
        );
        // A quarter turn about Z, then a child 1 m along its parent's X.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        state.apply_scene_feed(json!({"type": "tf2_msgs/msg/TFMessage", "transforms": [
            {"parent": "odom", "child": "base", "pose": [1, 0, 0, 0, 0, half, half]},
            {"parent": "base", "child": "laser", "pose": [1, 0, 0, 0, 0, 0, 1]}]}));
        let laser = state.in_world("laser").unwrap();
        assert!((laser[0] - 1.).abs() < 1e-9 && (laser[1] - 1.).abs() < 1e-9);
        // The world, base and laser frames each draw an X axis as a
        // two-faced quad (#357): 12 points of 3 numbers.
        let x = state.overlay_geometry()["x"]["points"].clone();
        assert_eq!(x.as_array().unwrap().len(), 3 * 12 * 3);
        // The laser's X axis: AXIS long along world Y, AXIS_WIDTH wide across X.
        let laser_x: Vec<f64> = x.as_array().unwrap()[72..]
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let (xs, ys): (Vec<f64>, Vec<f64>) = laser_x.chunks(3).map(|p| (p[0], p[1])).unzip();
        let span = |v: &[f64]| {
            v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min)
        };
        assert!((span(&ys) - AXIS).abs() < 1e-3 && (span(&xs) - AXIS_WIDTH).abs() < 1e-3);
    }

    #[test]
    fn the_overlays_start_at_the_robot_spawn_pose_not_the_world_origin() {
        // An F1 car spawned at (10, 0) facing world Y; its odometry starts at zero.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let car = json!({"name": "f1", "pose": {"position": [10, 0, 0.1], "orientation": [0, 0, half, half]}});
        let mut state = WorkbenchState {
            robot_spawn: spawn_pose(&car),
            ..Default::default()
        };
        state.set_scene_overlays([false, true, true]);
        state.apply_scene_feed(json!({"type": "nav_msgs/msg/Odometry", "frame": "odom",
            "stamp_ns": 5, "pose": [1, 0, 0, 0, 0, 0, 1]}));
        // 1 m forward in odometry is 1 m along world Y from the spawn point.
        let geometry = state.overlay_geometry();
        let path: Vec<f64> = geometry["path"]["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert!(
            (path[0] - 10.).abs() < 0.03 && (path[1] - 1.).abs() < 0.03,
            "{path:?}"
        );
        assert_eq!(
            spawn_pose(&car).unwrap()[2],
            0.,
            "the spawn height is dropped"
        );
        // The odom frame's axes start at the spawn point.
        let x = &geometry["x"]["points"];
        assert!((x[0].as_f64().unwrap() - 10.).abs() < 0.04 && x[1].as_f64().unwrap().abs() < 0.04);
        assert_eq!(spawn_pose(&json!({"name": "ground"})), None);
    }

    #[test]
    fn an_unstamped_odometry_is_placed_at_its_receipt_time() {
        let mut state = WorkbenchState::default();
        state.set_scene_overlays([false, true, false]);
        state.apply_scene_feed(json!({"type": "nav_msgs/msg/Odometry", "frame": "odom",
            "stamp_ns": 0, "pose": [1, 0, 0, 0, 0, 0, 1]}));
        let (stamp, _) = state.scene_feed.path[0];
        assert!(stamp + PATH_NS > received_ns() && stamp > PATH_NS);
    }

    #[test]
    fn a_disconnect_clears_the_drawn_overlays_and_keeps_them_on() {
        let mut state = WorkbenchState::default();
        state.set_scene_overlays([false, true, false]);
        state.apply_scene_feed(json!({"type": "nav_msgs/msg/Odometry", "frame": "odom",
            "stamp_ns": 5, "pose": [1, 0, 0, 0, 0, 0, 1]}));
        let revision = state.scene_feed.revision;
        state.disconnect("Observer stopped.");
        assert_eq!(state.overlay_geometry()["path"]["points"], json!([]));
        assert!(state.scene_feed.revision > revision);
        assert_eq!(state.scene_overlays, [false, true, false]);
    }

    #[test]
    fn a_full_overlay_request_stays_under_the_64_kib_channel() {
        let mut state = WorkbenchState::default();
        state.set_scene_overlays([true, true, true]);
        for second in 0..600u64 {
            state.apply_scene_feed(json!({"type": "nav_msgs/msg/Odometry", "frame": "odom",
                "stamp_ns": second * 40_000_000, "pose": [-123.456, -123.456, -1.234, 0, 0, 0, 1]}));
        }
        let transforms: Vec<_> = (0..70)
            .map(|i| json!({"parent": "odom", "child": format!("f{i}"), "pose": [-123.4, -123.4, 1, 0, 0, 0, 1]}))
            .collect();
        state.apply_scene_feed(json!({"type": "tf2_msgs/msg/TFMessage", "transforms": transforms}));
        state.apply_scene_feed(json!({"type": "sensor_msgs/msg/LaserScan", "frame": "f0",
            "angle_min": 0.0, "angle_increment": 0.001, "range_min": 0.1, "range_max": 10.0,
            "ranges": vec![3.456; 4000]}));
        let request = serde_json::to_string(&state.overlay_geometry()).unwrap();
        assert!(request.len() < 56_000, "{} bytes", request.len());
    }
}
