# Typed ROS–Harmonic bridge

Issue #56 connects two separately supervised adapters. The Jazzy Python process
imports actual `rclpy` and ordinary ROS message types; the Harmonic C++ process
loads Gazebo Transport/Msgs. The Rust owner pumps bounded versioned batches between
them. Neither native closure enters GPUI or the other adapter. The bridge connects
to an existing world and cannot launch, reset or stop it.

## Declared mappings

The mapping set lives in the simulation configuration's `bridge` field, inline
(#191, [reset.md](reset.md)); its presence switches the bridge on for that
simulation, and the window validates it at open with the same refusals as the
file form. `workers/bridge/mappings.json` is a concrete example for `world.sdf`
in the file form, which `workers/bridge/check.py` reads and the two adapters
receive inside `bridge.json`. Version 1 supports these explicit directions, with
SI units and native simulation stamps:

| Mapping | Gazebo | Ordinary ROS | Semantics |
| --- | --- | --- | --- |
| clock | `gz.msgs.Clock` | `rosgraph_msgs/msg/Clock` | Gazebo → ROS; native `sim` timestamp; no frame fields (`frame_id` and `entity` are refused) |
| pose | `gz.msgs.Pose_V` | `geometry_msgs/msg/PoseStamped` | Gazebo → ROS; one uniquely named top-level model (`entity`), declared world frame (`frame_id`) |
| imu | `gz.msgs.IMU` | `sensor_msgs/msg/Imu` | Gazebo → ROS; sensor frame (`frame_id`, or the header's); radians/s and m/s²; native quaternion |
| twist | `gz.msgs.Twist` | `geometry_msgs/msg/Twist` | ROS → Gazebo; explicit body frame (`frame_id` must be `body`), reliable, no fabricated timestamp |
| odometry | `gz.msgs.Odometry` | `nav_msgs/msg/Odometry` | Gazebo → ROS; `frame_id` (or the header's) and optional `child_frame_id` (absent leaves the ROS field empty); pose and twist copied; header stamp |
| tf | `gz.msgs.Pose_V` | `tf2_msgs/msg/TFMessage` | Gazebo → ROS; one `TransformStamped` per pose with the frames of that pose's own header and the first pose's stamp; the mapping declares no frame, and an entry with an empty frame is refused by its index, so no transform is invented |
| joint_state | `gz.msgs.Model` | `sensor_msgs/msg/JointState` | Gazebo → ROS; no frame fields (`frame_id` is refused); joint `name`, `position` and `velocity` from each joint's first axis; `effort` empty; header stamp |
| laser_scan | `gz.msgs.LaserScan` | `sensor_msgs/msg/LaserScan` | Gazebo → ROS through the bulk ring (below); sensor frame (`frame_id` wins over the lidar's own `frame`, which is used when `frame_id` is absent); `bulk { buffers, max_bytes }` required; `ranges` and `intensities` float32 with infinities intact; `angle_increment` from `angle_step`; `time_increment` and `scan_time` 0, which gz does not carry; header stamp |
| image | `gz.msgs.Image` | `sensor_msgs/msg/Image` | Gazebo → ROS through the bulk ring (below); camera frame (`frame_id`, or the header's); `bulk { buffers, max_bytes }` required; `width`, `height` and `step` from the sample, the bytes as the camera wrote them, `is_bigendian` 0; `encoding` is the ROS name of the gz pixel format (the table in the bulk section), an unknown format is refused by name; reliable (an image is many UDP fragments over loopback and best effort loses most of them, so `best_effort` is refused naming the reason); header stamp |
| twist_stamped | `gz.msgs.Twist` | `geometry_msgs/msg/TwistStamped` | ROS → Gazebo (#322); the rules of `twist`: `frame_id` must be `body`, reliable; the ROS header is not sent, and no timestamp is fabricated. TurtleBot3 Jazzy and Nav2 publish `cmd_vel` with this type |
| camera_info | `gz.msgs.CameraInfo` | `sensor_msgs/msg/CameraInfo` | Gazebo → ROS (#322); camera frame (`frame_id`, or the header's); `width`, `height`, `d` from the distortion `k`, `k` from the intrinsics, `r` from `rectification_matrix`, `p` from the projection; `distortion_model` `plumb_bob`, `rational_polynomial` or `equidistant` from the gz model, another model is a native fault; header stamp |
| point_cloud2 | `gz.msgs.PointCloudPacked` | `sensor_msgs/msg/PointCloud2` | Gazebo → ROS through the bulk ring (below, #322); sensor frame (`frame_id`, or the header's); `bulk { buffers, max_bytes }` required; `height`, `width`, `point_step`, `row_step`, `is_dense`, `is_bigendian` and the fields from the sample, each field's `datatype` the ROS `PointField` number (the gz enum plus 1); the bytes as the sensor wrote them; header stamp. A `gpu_lidar` publishes it on `<topic>/points` |
| int32 | `gz.msgs.Int32` | `std_msgs/msg/Int32` | ROS → Gazebo (#322); no frame fields (`frame_id` and `entity` are refused); reliable; no timestamp |
| string | `gz.msgs.StringMsg` | `std_msgs/msg/String` | ROS → Gazebo (#322); no frame fields (`frame_id` and `entity` are refused); reliable; no timestamp |
| int32_to_ros | `gz.msgs.Int32` | `std_msgs/msg/Int32` | Gazebo → ROS (#330); no frame fields (`frame_id` and `entity` are refused); reliable or best effort; the Gazebo header stamp travels with the sample (0 when the publisher sets none) and the ROS message has no header |
| nav_sat_fix | `gz.msgs.NavSat` | `sensor_msgs/msg/NavSatFix` | Gazebo → ROS (#322); sensor frame (`frame_id`, or the header's; the `navsat` sensor writes its frame in the message's own `frame_id` field, which is used when the header has none); `latitude` and `longitude` in degrees and `altitude` in metres; `status` 0 (fix) and `service` 1 (GPS), as upstream `ros_gz_bridge`; covariance zero with type 0 (unknown); header stamp |

Frames (#322, spec #320 Q11): `frame_id` is optional on `imu`, `odometry`,
`laser_scan`, `image`, `camera_info`, `point_cloud2` and `nav_sat_fix`. When
it is absent, the native sends the frame of the Gazebo message header (the
`frame_id` entry of the header data) with each sample, and the ROS adapter
writes it in the ROS header. A Gazebo sensor writes its scoped name, for
example `lidar_post::post::lidar`. A frame that the mapping declares wins.
When the Gazebo header has no frame either, the ROS header frame is empty,
as with upstream `ros_gz_bridge`. `pose` still requires `frame_id`: a
`Pose_V` entry has no frame to copy. The Gazebo directions follow the
launch-file corpus (`docs/research/launch-to-simulation-corpus.md`, section
4): `int32` is ROS → Gazebo, like 8 of the 9 corpus entries; `int32_to_ros`
carries the ninth, Gazebo → ROS (#330). The converter takes the kind of the
entry's direction. In C21 the ninth entry (`/hmi/buttons/_set`) gets
`int32_to_ros`. The Create 3 include of C21 has one more Gazebo → ROS Int32
(`/create3_buttons`). Both are mapped: in the real environment C21 converts
to 31 mappings, and a bridge takes up to 32 (#369). Before #369 the limit was
16, and 15 entries of C21, `/hmi/buttons/_set` among them, were skipped. A bidirectional Int32
entry gets one mapping, `int32`, because a topic has one mapping.

IMU covariance is zero (unknown): the Gazebo message has no covariance. The
odometry's pose and twist covariances are zero for the same reason:
`gz.msgs.Odometry` carries none, and zero means unknown in ROS. The joint
state's `effort` list is empty: the JointStatePublisher system writes no
joint force, and an empty list means not reported in ROS. Mapping
frame IDs are explicit assertions about the selected world, not inferred frame
transforms. Twist submission reports transport publication, not observed motion;
the separate pose/IMU observations establish effects. Duplicate topic mappings,
unknown schemas, missing frames, invalid quaternions/vectors, replayed sequences,
backwards time, and mismatched context/run generations fail visibly. A ROS →
Gazebo command whose Gazebo topic has no subscriber is a native fault.

Each mapping declares ordinary ROS KEEP_LAST, VOLATILE QoS, reliability and depth
1–64. Each native per-mapping queue, and each ROS command queue, has the same
capacity. A full queue drops its oldest message and counts it in the mapping's
`dropped`, whatever the reliability, the same as a ROS reliable publisher with
KEEP_LAST depth N (#311). A full queue never faults the bridge or the session.
A reliable mapping's drops are also logged in the worker's stderr, at most one
line a second per mapping, with the drops since the last line and the total:
`bridge: full reliable queue {mapping} (depth {n}) dropped its oldest {k} message(s); {total} dropped in all`.
A best-effort mapping's drops are only counted: they are the throttle of a
1 kHz source. The bridge status carries `dropped` per mapping from both
adapters. Before #311 a full reliable queue faulted the session (`reliable
native queue saturated`, `reliable ROS command queue saturated`); a slow
consumer, such as two recorders on a loaded machine, then stopped the whole
bridge. A dropped command leaves a gap in the sequence numbers, which the
exchange check accepts (it requires increasing sequences, not consecutive
ones). A bulk descriptor that a full queue drops frees its ring buffer at
once: it never reached the ROS side. Every ROS → Gazebo kind (`twist`, `twist_stamped`, `int32`,
`string`) requires reliable delivery. Each exchange carries at most 16
small scalar messages and 64 KiB. At most 32 mappings are accepted. These queues
are independent of the lossy viewport frame transport. A bulk kind's samples do
not pass through the JSON exchange: they take the bulk ring below, and only
their descriptors ride the exchange. Depth images, arbitrary ROS
types, transforms ROSM-2 did not receive, and generic bridge qualification are
unsupported.

## Bulk transport

A bulk mapping (`laser_scan`, `image`, `point_cloud2`) carries its samples
through a ring of leased POSIX shared-memory buffers beside the JSON exchange
(#213, spec #184), with the lease discipline of the scene frame ring
([scene.md](scene.md)). The mapping entry declares
`bulk: { buffers, max_bytes, fault_after }`: one ring per mapping, `buffers`
buffers of `max_bytes` each, buffer `i` at offset `i × max_bytes`, and
`fault_after` for the full-ring policy below. `BridgeSession::start` creates each ring with exclusive
creation and mode 0600 under a short name (`/rb<pid><nonce><index>`, within
macOS's 31-character limit), sizes it with `ftruncate` and never maps it; the
names reach both adapters as `rings` in `bridge.json`, the native maps it
read-write and the ROS adapter read-only, both after checking the length
against `buffers × max_bytes` (macOS may round it up to a page). The session
unlinks every ring after the first completed round trip, when both peers have
mapped it, and again when it stops, so no named shared memory outlives the
session.

The native writes a sample into a free buffer, which is leased from that
moment, and queues a `bulk_sample` packet for the mapping: the ordinary
exchange packet with the sample's `sequence` and simulation `stamp_ns`, whose
`data` is the descriptor:

```json
{"index": 0, "length": 2880, "lease": 7, "kind": "laser_scan", "shape": [2, 360],
 "encoding": "float32", "stride": 4, "frame": "lidar_link", "generation": 1,
 "angle_min": 0.0, "angle_max": 6.28, "angle_increment": 0.0175,
 "time_increment": 0.0, "scan_time": 0.0, "range_min": 0.08, "range_max": 8.0}
```

`shape` is `[rows, count]`: the ranges, then the intensities when the sample
has them, each `count` float32 values; `length` is `rows × count × stride`;
`generation` is the run generation of the bridge identity; the seven scalars
are finite JSON numbers (an infinity never enters JSON, #104). A descriptor
whose `generation` is older than the session's run generation is a sample
from an earlier generation, historical (#216, spec #184): the ROS adapter
discards it without publishing, counts it in the mapping's `historical`
counter and still answers with
its `bulk_release`, so the buffer frees; its stamp bounds nothing, since the
next sample's simulation time starts again at zero. A newer or malformed
`generation` is refused by name like any other field. The window stops the
bridge before Reset and starts a new session after it, and a packet from
another session is refused earlier by its identity, so in the lab run the
counter reads 0: the rule guards the one session against a producer that
outlives its generation, and `scripts/test_bridge_bulk.py` proves it. An `image`
descriptor (#214) has the first nine keys only: `shape` is `[height, width]`,
`stride` the row step in bytes, `length` is `height × stride`, and `encoding`
the ROS name the native wrote for the gz pixel format: `L_INT8` → `mono8`,
`L_INT16` → `mono16`, `RGB_INT8` → `rgb8`, `BGR_INT8` → `bgr8`, `R_FLOAT32` →
`32FC1`, `BAYER_RGGB8`/`BGGR8`/`GBRG8`/`GRBG8` → `bayer_rggb8`/`bayer_bggr8`/
`bayer_gbrg8`/`bayer_grbg8` (the formats an SDF camera can declare, except
`R_FLOAT16`, which ROS has no encoding for); any other format is a native
fault naming it, and the descriptor check refuses an encoding outside that
table by name and a stride shorter than a row of it. A `point_cloud2` descriptor
(#322) has the nine keys and `fields`, `row_step`, `is_dense` and
`is_bigendian`: `shape` is `[height, width]`, `stride` the point step,
`encoding` is `bytes`, `length` is `height × row_step`, each field is
`{name, offset, datatype, count}` with the ROS `PointField` datatype 1–8, and
the check refuses a field that does not fit the point step and a row step
shorter than `width × stride`, by name. The ROS adapter
refuses a descriptor whose length, shape, stride, index, kind, generation or a
scalar disagree, naming the field, copies the buffer, publishes with the
mapping's QoS, and answers with a `bulk_release` packet on the same mapping
(`data: {index, lease}`, unstamped, the sample's sequence) in the next
exchange, which the native applies before its commands. A buffer therefore
stays leased for one to two round trips, so a 5 Hz scan fits a three-buffer
ring at a 50 ms round trip (#218; 100 ms before it). The first ROS exchange is the exception:
it waits for rclpy to initialize (about 2 s), the buffers leased in it stay
out that long, and the native counts the scans it drops meanwhile (17 on this
Mac before #218's relay fix, 4 after it), after which the cadence is the sensor's.

| Limit | Value | Enforced by |
| --- | --- | --- |
| buffers per ring | 1–16 | `MappingSet::validate` (`BULK_MAX_BUFFERS`) |
| default buffers | 3 | `Bulk` deserialization (`BULK_DEFAULT_BUFFERS`) |
| bytes per buffer | 1–67108864 | `MappingSet::validate` (`BULK_MAX_BYTES`); a longer sample is a native fault |
| element encoding | float32, stride 4 | the descriptor check in `workers/bridge/common.py` |
| image encodings | mono8, mono16, rgb8, bgr8, 32FC1, bayer_rggb8, bayer_bggr8, bayer_gbrg8, bayer_grbg8 | `IMAGE_ENCODINGS` in `workers/bridge/common.py`; the native refuses any other gz pixel format by name |
| lease rule | a leased buffer is never overwritten; an unknown or duplicate release is a fault | `workers/bridge/native.cc` |
| drop rule | no free buffer: the newest sample is dropped and counted in the mapping's `dropped`; a reliable mapping faults after `fault_after` consecutive full rings | `workers/bridge/native.cc` |
| ROS shared-memory segment | 10485760 | `ROS_SHM_SEGMENT_BYTES` in `crates/rosm-bridge/src/session.rs`, carried in `adapter_policy`; `workers/bridge/ros.py` refuses less than 1 MiB (see "ROS publication policy") |
| default fault_after | 32 | `Bulk` deserialization (`BULK_DEFAULT_FAULT_AFTER`); at least 1 |

The full-ring policy (#215, the runtime contract's drop and backpressure
rule): a sample that finds no free buffer is the newest, and it is dropped
and counted in the mapping's `dropped`, whatever the mapping's reliability.
A best-effort mapping goes on like that for as long as the consumer is slow.
A reliable mapping also counts the run of consecutive samples that found no
free buffer (`full`, reset by the next sample that gets a buffer), and when
that run reaches the mapping's `fault_after` the native faults the session with
`reliable bulk ring saturated: {mapping} after {n} consecutive full rings; evidence {path}`,
where the path is the session's evidence folder; the native's failure line
names the mapping again in its `mapping` field (the queue saturation fault
below carries it too), the Harmonic adapter relays it in the failed
completion, and `BridgeStatus` carries it as `fault_mapping`, absent on
every other fault and in records from before it. The run is counted only
once the ring has been released once: until the consumer has shown it
releases, a full ring is the startup window described above (the first ROS
exchange's wait for rclpy, which holds every lease while the sensor keeps
sampling: the scan counts above, about 24 camera frames at 15 Hz on this
Mac), not saturation, and those samples are dropped and counted without
starting the run. The default of 32 is therefore a steady-state stall of 6.4 s at 5 Hz
or about 2 s at 15 Hz; a mapping that wants a shorter or longer leash
declares its own count. The ring's fault is a stalled-consumer check (the ROS
side holds every lease), not a full queue; a full descriptor queue drops its
oldest descriptor like any other queue (#311).
An exchange that misses its deadline faults with the adapter (`ROS adapter:` or
`Harmonic adapter:`) and a sentence the window shows as it is (#258):
`bridge_ros exchange did not complete in its 2000 ms deadline (no answer after
3004 ms). The machine is possibly overloaded: stop other work or record fewer
topics.` Then the reason (the state is unknown), the request and the `journal`
that recorded the timeout. The fault keeps `timeout_ms`, `waited_ms`,
`request_id` and `journal` as fields of its detail.

The native counters of a bulk mapping add `leased` (the buffers out on
lease), `buffers`, `max_bytes`, `full`, `fault_after` and `ros_topic`, so the
bridge status carries each ring's capacity, drops and distance from its fault
in every exchange, and the ROS counters of a bulk mapping add `historical`, the
samples discarded for an earlier generation; the failed exchange itself answers with the error and no
counters, so the status keeps the last good ones beside the fault. The window
draws one line per bulk mapping from them under the launch bar, beside the
`Typed bridge fault` diagnostic (`WorkbenchState::bridge_bulk_lines`, see
[workbench.md](workbench.md)), with `faulted` appended on the mapping
`fault_mapping` names, since its `full` count is the one from before the fault. The Python-only proof is
`scripts/test_bridge_bulk.py` (run by `crates/rosm-bridge/tests/conversions.rs`):
a fake producer writes a scan with infinite ranges into a ring, the ROS-side
conversion yields 360 float32 ranges with the infinities intact and the
release empties the producer's lease table, an rgb8 and a mono8 image come
out with their shape, step and bytes, and an unknown encoding is refused by
name; the same producer, as a model of
the native's bookkeeping with a ring of one buffer and a consumer that never
releases, counts drops on a best-effort mapping and faults a reliable one
after the declared count with the message above. The native proof is the
`bulk-drop` and `bulk-fault` cases of `workers/bridge/check.py` (below).

## Exchange budget

The pump is two legs, one thread per adapter (#247). The Harmonic leg hands
each batch of samples to the ROS leg at once (one batch in flight, so a slow
ROS leg holds it back) and polls the sensors again after a 5 ms pause, or at
once when the ROS leg hands it commands; the ROS leg exchanges each batch as
it arrives and, with none for 5 ms, exchanges an empty one to collect the
commands. A frame therefore waits for one Harmonic exchange, not for a ROS
exchange and a pause too, and a twist waits for neither. Before #247 the pump
was one thread (a Harmonic exchange, a ROS exchange, a pause). Measured with
the e2e example's F1 camera on `simple_circuit` (2026-11-01, two probed runs
each): a twist's median from the follower to Gazebo went from 29–30 ms to
20–22 ms; a
frame's path is unchanged (about 46 ms, half of it Fast DDS carrying the
921,600 bytes to the follower), and the extra exchanges grow the journals
about 60%. Each exchange
carries at most 16 messages and each line at most 64 KiB, so the ceiling is
16 messages per round trip. With the two exchanges costing
nothing that would be 3,200 messages per second; the measured round trip on
this Mac is the number that counts, and the seven-kind lab test below measures
it. A drift test reads every row of the limits table and the kinds of the
rates table.

| Limit | Value | Enforced by |
| --- | --- | --- |
| messages per exchange | 16 | `MAX_BATCH` in `workers/bridge/common.py`, the native's batch bound |
| bytes per line | 65536 | `MAX_LINE` in `workers/bridge/common.py` (both adapters) and the native's line bound; a longer frame is refused |
| pump sleep | 5 ms | `PUMP_SLEEP_MS` in `crates/rosm-bridge/src/session.rs` |
| mappings | 32 | `MappingSet::validate` (`MAX_MAPPINGS`) |
| queue depth per mapping | 1–64 | `MappingSet::validate` (`QUEUE_DEPTH`); the native queue has the same capacity |

The native drains its queues round-robin, one message per non-empty mapping
per pass, until the exchange holds 16. The messages per exchange stay at 16
when a set has more than 16 mappings (#369): the 64 KiB line bounds the
exchange, and the counters of every mapping share that line. Each exchange
starts its passes at the first mapping (the native in mapping-id order, the
ROS adapter in set order), so with more than 16 non-empty queues the later
mappings wait for a later exchange and can drop at their depth. A best-effort mapping whose source
outruns its share drops its oldest messages and counts them; that drop is the
design for a 1 kHz source, not an overflow. A reliable mapping whose queue
fills drops its oldest message too, counted and logged (#311). "No overflow"
therefore means: the reliable mappings' `dropped` counters zero.

The budget was checked with all seven kinds mapped at once against the lab's
TurtleBot3 Burger in `obstacles.sdf` (#212,
`the_lab_burger_s_seven_kinds_reach_their_subscribers_at_their_rates_within_the_exchange_budget`
in `crates/rosm-workbench/tests/example_environment.rs`), at the rates the
Burger really publishes, measured on the simulation stamps; the spec's 30 Hz
for odometry, tf and joint states was the Burger's misspelled
`odom_publisher_frequency`, which the DiffDrive ignores. Measured on this Mac
(2026-10-29) before #218: one round trip took 95–100 ms under that load (63 ms
with one odometry mapping), about 10 exchanges and 160 messages per second;
the workers answered in about 1 ms each and the rest was the supervision
chain's four 5 ms sleep-polling relay loops (guardian and supervisor, per
worker). With the relay loops waking on the next frame (#218) the same run
makes at least 20 exchanges per second (the test's lower bound from the
published counters over its 8–9 s of driving), about 320 messages per second,
and the remaining cost is the packet bytes each hop journals (see "Lifecycle
and GUI boundary"). The pump sleep was 5 ms of it; since #247 a leg pauses
only when it has nothing to carry.

| Kind | Source rate | Share at ~20 exchanges/s | Delivery |
| --- | --- | --- | --- |
| clock | 1,000 Hz (`/world/obstacles/clock`, one per 1 ms step, also while paused) | ~4 per exchange, ~80 Hz, the rest dropped | best effort, depth 4; drops are the throttle |
| pose | 60 Hz (`/world/obstacles/dynamic_pose/info`, SceneBroadcaster) | all but a few: ~59 Hz, 36 dropped in 9 s | best effort, depth 16 |
| imu | 200 Hz declared by `tb3_imu` | nothing: `obstacles.sdf` loads no Imu system, the mapping stays silent | best effort, depth 16 |
| twist | 10 Hz from the peer (ROS → Gazebo) | all, in the request side of the exchange | reliable, depth 16 |
| odometry | 50 Hz (`/odom`) | all: 50 Hz, none dropped | best effort, depth 16 |
| tf | 50 Hz (`/tf`) | all: 50 Hz, none dropped, no saturation | reliable, depth 16, as tf2's listener requires |
| joint_state | 1,000 Hz (`/joint_states`, also while paused) | ~4 per exchange, 84–94 Hz, the rest dropped | best effort, depth 64 |
| laser_scan | 5 Hz (`/scan`, the Burger's `hls_lfcd_lds`) | one descriptor per sample; the bytes take the bulk ring | best effort, depth 4, 3 buffers; a full ring drops the newest sample |
| twist_stamped | 10 Hz from the kinds peer (ROS → Gazebo, `check.py --case kinds`) | all, in the request side of the exchange | reliable, depth 16 |
| camera_info | 5 Hz (`/bridge/camera_info`, the kinds world's 320×240 camera) | all: 45 received, 45 published | reliable, depth 10 |
| point_cloud2 | 5 Hz (`/bridge/scan/points`, the kinds world's `gpu_lidar`, 360 points of 32 bytes) | one descriptor per sample; the 11,520 bytes take the bulk ring; 2 of 46 dropped in the startup window | best effort, depth 4, 3 buffers of 65,536 bytes |
| int32 | 10 Hz from the kinds peer (ROS → Gazebo) | all: 77 published | reliable, depth 10 |
| string | 10 Hz from the kinds peer (ROS → Gazebo) | all: 77 published | reliable, depth 10 |
| int32_to_ros | one `gz topic -p` process per value, in a loop in `check.py --case kinds` (Gazebo → ROS, `/bridge/button`, 330, 331, …) (#330) | all: 11 received, 11 published, 0 dropped; the kinds peer subscribed after the first 4 and got 336–342 in order | reliable, depth 10 |
| nav_sat_fix | 10 Hz (`/bridge/navsat`, the kinds world's `navsat` sensor) | all: 90 received, 90 published | best effort, depth 10 |
| image | 15 Hz (`/bridge/image`, the bridge test world's 640×480 rgb8 camera; the Burger has none) | one descriptor per frame; the 921,600 bytes take the bulk ring | reliable, depth 4, 3 buffers of 921,600 bytes: a 921,600-byte message is over a hundred UDP fragments on this Mac's loopback (Fast DDS sends it outside its shared-memory segment), and best effort delivered 43 of 282 in a plain rclpy probe where reliable delivered 280 of 281; a full ring drops the newest frame |

Result: the seven kinds fit at these rates. Before #218 the unlossy demand
alone (odometry 50, tf 50, pose 60) matched the whole measured capacity and
the round-robin share left the reliable tf mapping about 30 messages per
second, so the session faulted `reliable native queue saturated: tf` 0.74 s of
simulation after Resume. After #218 the test asserts the rates themselves:
odometry and tf 45–55 Hz at the peer, joint_state at least 30 Hz, the
reliable mappings (twist, tf) with `dropped` zero on both sides and the
session `connected` (2026-10-29: odom 50.0 Hz, tf 50.0 Hz, joint_state
84–94 Hz, clock ~80 Hz, pose ~59 Hz; native counters clock 10,133 received /
9,365 dropped, joints 10,132 / 9,227, pose 596 / 36, odom 457 / 0, tf 457 / 0,
cmd_vel 80 published / 0 dropped). The 1 kHz sources still drop most of their
messages by design; the bulk ring (#213) inherits this cadence.

## ROS publication policy

Only the supervised bridge ROS adapter sets
`RMW_FASTRTPS_PUBLICATION_MODE=ASYNCHRONOUS`. The selected ordinary workspace,
observer, domain, discovery range and static peers are unchanged. `bridge.json`
retains `adapter_policy`, the ROS launch retains its exact environment, and the
worker's Hello dependencies and exchange status report the applied mode. The
worker rejects a mismatched mode, enabled XML QoS overrides, custom middleware
profiles and transport overrides before Hello.

After that check the adapter applies its own Fast DDS profile (#247): Fast
DDS's default transports, shared memory then UDPv4, with the shared-memory
segment `adapter_policy.shm_segment_bytes` sizes (10 MiB, `ROS_SHM_SEGMENT_BYTES`;
the worker refuses a policy under 1 MiB). It writes the profile as
`ros-profile.xml` beside `bridge.json`, names it in
`FASTRTPS_DEFAULT_PROFILES_FILE` inside its own process only (a launch
environment that sets that variable is still refused), and Hello reports
`shm_segment_bytes`. The default 512 KiB segment holds no 640×480 rgb8 frame
(921,600 bytes), so the frame crossed as UDP fragments instead: in a plain
rclpy probe on this Mac (2026-11-01) a reliable depth-1 subscriber got it
after 24 ms (median) against 4 ms at 500 KB and 6 ms with the larger
segment, on any transport choice and either publication mode; on
`simple_circuit` the e2e follower saw image gaps of up to 4.3 s and lost
the last corner in about half its laps. Only the writer's segment matters:
the subscriber's participant maps it with the default transports. The
image soak (`a_camera_image_reaches_a_subscriber_at_its_rate_for_a_minute_without_a_leaked_lease`)
holds each frame to 15 ms (median) from the ROS exchange that published it
to the subscriber: 2.5 ms with the profile, 21.6 ms without it. The selected runtime remains
pinned and verified; this is not a global shell or installed-prefix change.

`published` counts calls accepted by the native ROS publication API, **not**
subscriber delivery acknowledgements. Both Hello and status declare
`published_counter: native_api_accepted`. Mapping KEEP_LAST/VOLATILE QoS,
reliability, depth, bounded bridge queues, maximum batch size, and saturation
behavior are unchanged. Asynchronous middleware transmission can outlive API
acceptance; native lock contention can still fault an exchange at its existing
deadline. No automatic retry or replay turns an unknown result into success.

The policy removes the captured synchronous publication path that held Python's
GIL while waiting for the participant send mutex. It is a mitigation verified for
the declared scalar mappings, not a universal two-second native scheduling or
network guarantee. See the [diagnosis and retained native evidence](../validation/phase2-bridge-deadline.md).

## Lifecycle and GUI boundary

`BridgeConfig` contains absolute supervisor/repository/Harmonic-prefix/native/
evidence paths, the exact resolved ROS `Selection`, full `Identity`, world,
partition and `MappingSet`. Use the coordinator's `scene_connection.ros_selection`
and set its run to `scene_connection.identity.run`. Do not reuse a previous
no-simulation context or infer the simulation's domain.

`BridgeSession::start` starts two workers and a dedicated pump. `status()` is a
bounded in-memory snapshot: `initializing` until both adapters complete an
exchange, then `connected`; faults never masquerade as connection. Status includes
per-mapping counters and the last bounded batch. Initial endpoint registration
allows 10 seconds; ordinary exchanges allow 2 seconds. One round trip is the
Harmonic exchange and the ROS exchange, each on its own leg (see "Exchange
budget"); each exchange rides
the supervision chain (owner, supervisor, guardian, worker and back), whose
relay loops wake on the next frame (#218), so a request the worker answers at
once completes in about 2.5 ms (median, measured 2026-10-29 beside the running
lab world; 21 ms with the earlier 5 ms sleep polls); the ignored test
`a_request_through_the_chain_answers_in_a_few_milliseconds_when_the_worker_answers_at_once`
in `crates/rosm-runtime/tests/relay_latency.rs` measures it on request
(`cargo test --locked -p rosm-runtime --test relay_latency -- --ignored`),
a wall-clock bound the normal suite does not run. Payload size is the rest:
32 KiB each way adds about 8 ms, spent mostly in the guardian's stdout capture and the two
journals writing the frame. Until #261 each journal line went to its file as one
write per JSON token; one write per line took a headless relay round trip
from 6.6–7.2 ms to 0.5 ms (empty payload) and from 18–19 ms to about 3 ms
(32 KiB), and the guardian's CPU at about 230 exchanges per second from 33%
to 12% (2026-11-02, release build, load 3–15). The figure is a measurement, not a constant, so no
drift test reads it; the periodic checks of the relay loops (request deadlines,
the heartbeat budget, child exit) keep their 5 ms cadence. `stop()` blocks the backend
thread until confirmed cleanup (at most 25 seconds), or returns an explicit error.
After a transport fault, stop still confirms both adapters are reaped and preserves the original error in status. The GUI stops the bridge before reset and starts a new session only on explicit
Start or Resume after observing the new generation (#220). Dropping the session revokes owner
pipes; supervisor/guardian/reaper retain escalation and process authority. A
faulted session cannot be reused. Externally launched ROS nodes and the selected
physics world are outside this lease.

The CLI supports `rosm-bridge identity SELECTION.json` and `serve CONFIG.json`;
serve accepts `status` and `stop` lines, and EOF revokes ownership. Protocol-ready
output includes the actual status and is not operational readiness.

## Build and native verification

Use the separately locked installed prefixes; no global Python/shell edits.
`python3 scripts/build-natives.py` runs this build, with the other two
workers, into `target/debug` beside `rosm2-app` (#236; see
[workbench.md](workbench.md)). By hand, the same build is:

```sh
export ROSM_ROS_PREFIX=/absolute/path/to/jazzy/.pixi/envs/default
export ROSM_HARMONIC_PREFIX=/absolute/path/to/harmonic/.pixi/envs/default
"$ROSM_HARMONIC_PREFIX/bin/cmake" -S workers/bridge -B target/bridge-native -G Ninja \
  -DCMAKE_MAKE_PROGRAM="$ROSM_HARMONIC_PREFIX/bin/ninja" \
  -DCMAKE_PREFIX_PATH="$ROSM_HARMONIC_PREFIX"
"$ROSM_HARMONIC_PREFIX/bin/cmake" --build target/bridge-native
export ROSM_HARMONIC_NATIVE="$PWD/target/harmonic-native/harmonic-native"
export ROSM_BRIDGE_NATIVE="$PWD/target/bridge-native/bridge-native"
cargo build --locked -p rosm-runtime -p rosm-bridge
cargo test --locked -p rosm-bridge
cargo test --locked -p rosm-bridge --test native -- --ignored --nocapture
```

The native suite commands a real VelocityControl model from an ordinary external
ROS node and observes real native clock, model movement and IMU angular velocity,
and receives the world's `gpu_lidar` on `/scan` through the bulk ring at 5 Hz
with 360 ranges, infinite where nothing is hit (#213), and the world's
640×480 rgb8 camera on `/camera/image_raw` (#214). The image soak is its own
ignored test,
`a_camera_image_reaches_a_subscriber_at_its_rate_for_a_minute_without_a_leaked_lease`
(`check.py --case image-soak`): `workers/bridge/image_peer.py` receives the
camera for 60 s at its 15 Hz on the simulation stamps, strictly increasing;
every status poll sees strictly increasing descriptor sequences; then the
world is paused and the native's `leased` and `pending` reach zero with
`received − dropped` equal to the ROS side's `published`, so every lease came
back; the session is still `connected` and every status poll saw the
native's `full` count at 0, so the only drops were the startup window's,
before the ring's first release. The lidar and the camera need the
rendering server environment of [ros-contexts.md](ros-contexts.md)
(`OGRE2_RESOURCE_PATH`, `GZ_RENDERING_RESOURCE_PATH`,
`GZ_SIM_SYSTEM_PLUGIN_PATH`, `HOME`), which `check.py` adds to the physics
launch of every case. The ROS prefix must carry every message package the
adapter imports (`tf2_msgs` since #210; the native-feasibility prefix lacks
it); a prefix installed from another lock, such as the example environment's,
names that lock with `ROSM_ROS_LOCK` (`check.py --ros-lock`), while the
Harmonic prefix and the natives built against it stay the repository's.
It also kills the owned native adapter, fills a reliable IMU queue of
depth 1 by stopping the ROS worker for one second once connected (`saturation`:
the session stays `connected`, the native counts and logs the drops, and the
IMU descriptors after the stall arrive in increasing sequence), fills a
reliable ROS command queue of depth 2 by stopping the bridge CLI's exchanges
for one second while the peer sends cmd_vel at 10 Hz (`command-drop`, #311:
the session stays `connected` and the ROS adapter counts and logs the drops),
injects
stale-generation and malformed packets into the actual ROS worker, rejects
mismatched publication mode/XML overrides before Hello, and confirms
that the external ROS node survives bridge stop/death. The full-ring policy
(#215) is proved against the real lidar with a ring of one buffer.
`bulk-drop` maps the scan best-effort: the first ROS exchange's wait for
rclpy holds the only lease for about a second while the lidar keeps
scanning, the ordinary peer check passes, and the native counted those drops
with `full` still 0 and the ring delivering. `bulk-fault` maps it reliable
with `fault_after` 2, waits until the ROS side has published three scans
(the ring released, no fault from the startup drops), then stops the ROS
worker with SIGSTOP for one second (inside the 2 s exchange and 3 s
heartbeat budgets) and continues it: a consumer that stopped releasing, and
the session faults with the documented message naming the mapping, the count
and the evidence path. `reliable-startup` (#272) maps the 60 Hz pose
reliable at depth 16 and starts two bridge sessions in a row against the
running world, as the window does after Reset or a second Start: each
reaches `connected` without a fault, the startup window's drops are counted,
and in the next 2 s the pose drops nothing more. `kinds` (#322) opens
`workers/bridge/kinds.sdf` with `workers/bridge/kinds-mappings.json`, where
`imu`, `camera_info`, `point_cloud2` and `nav_sat_fix` declare no `frame_id`.
`workers/bridge/kinds_peer.py` receives the camera info (320 × 240, fx =
160 / tan 0.6), the lidar's 360-point cloud, the fix at the world's spherical
coordinates and the IMU, each with the frame of its Gazebo sensor, and
publishes `TwistStamped` on `/cmd_vel`, which moves the body, and `Int32`
and `String`, which a `gz topic -e` on each Gazebo topic receives. Domain 93 and a unique
Gazebo partition isolate the fixtures; `check.py --domain N` runs a second
suite beside the first on another domain, and `--bin FOLDER` names a pinned
`rosm-supervisor`/`rosm-bridge` folder when the shared `target/debug` may be
rebuilt by another worktree meanwhile. Original commands, source hashes,
supervision logs and results remain in `target/bridge-evidence/`. Skipped native
tests do not count as passes. This local same-host proof is not LAN, performance,
or arbitrary sensor/asset qualification.

The odometry kind is proved against the lab's TurtleBot3 Burger (#209):
`the_lab_burger_s_odometry_reaches_a_ros_subscriber_at_the_diff_drive_rate` in
`crates/rosm-workbench/tests/example_environment.rs` opens the #203
configuration with an odometry mapping through the window backend, resumes the
world and runs `workers/bridge/lab_peer.py` in the bridge's resolved ROS
context, which measures `/odom` at 50 Hz on the simulation stamps (the
DiffDrive's default rate). It takes the example-environment variables of
[reset.md](reset.md), with `bridge-native` and `harmonic-native` built against
that prefix; evidence stays under `target/example-environment-evidence/lab-bridge-*`.
The conversion itself is checked without ROS by `scripts/test_bridge_convert.py`
against `crates/rosm-bridge/tests/fixtures/odometry.json`, a packet recorded
from the Burger in the form the native emits.

The tf kind is proved the same way (#210):
`the_lab_burger_s_tf_carries_odom_to_base_footprint_while_cmd_vel_drives_it` in
the same file adds a tf mapping on the Burger's `/tf` (reliable, as tf2's
listener QoS requires) and a twist mapping on its `/cmd_vel`;
`workers/bridge/lab_tf_peer.py` drives the robot, receives `/tf` at 50 Hz and
looks `odom` up to `base_scan` through `tf2_echo` (the prefix's tf2_ros buffer
and listener; it has no tf2_ros Python), which joins the bridged transform with
the helper robot_state_publisher's `/tf_static`. Fixture:
`crates/rosm-bridge/tests/fixtures/tf.json`.
The joint_state kind is proved the same way (#211):
`the_lab_burger_s_joint_states_reach_a_ros_subscriber_and_robot_state_publisher_publishes_the_wheel_transforms`
adds a joint_state mapping beside the odometry, expands the Burger's URDF with
the prefix's xacro and an empty namespace (the pinned description's joint
names carry a literal `${namespace}` otherwise), and the peer, given
`joint_state`, receives `/joint_states` with the two wheel joints and the wheel
transforms robot_state_publisher derives from them on `/tf`; evidence under
`target/example-environment-evidence/lab-joints-*`. The JointStatePublisher
system publishes once per 1 ms physics step (1,000 Hz); at depth 64 the native
queue drops most of them and the counters say how many, so the test asserts
arrival, not the rate. The fixture is `crates/rosm-bridge/tests/fixtures/joint_state.json`.
The seven-kind run (#212, the exchange budget section) maps every kind at
once, with `workers/bridge/lab_peer.py` given `joint_state seven` driving
`/cmd_vel` and timing every topic over 8 s; evidence under
`target/example-environment-evidence/lab-seven-*`. On this Mac it ends
`connected` at the rates the budget section records (odometry and tf 50 Hz,
the reliable mappings' `dropped` 0, no saturation fault since #218); the final
status is written to `bridge-after.json`.

Native API semantics were checked against installed Jazzy/Harmonic headers and
[Gazebo's VelocityControl reference](https://gazebosim.org/api/sim/8/classgz_1_1sim_1_1systems_1_1VelocityControl.html).
The selected Gazebo `LinearVelocityCmd` component specifies the entity frame;
ordinary [ROS executors](https://docs.ros.org/en/jazzy/p/rclpy/rclpy.executors.html)
run on the explicitly selected ROS context.

The ROS adapter imports and initialises rclpy before its Hello (#224): the
supervisor gives `bridge_ros`, like `ros_observer`, `harmonic` and
`workspace_operation` (`protocol::STARTUP_ROLES`), 12 seconds before Hello
(`protocol::STARTUP_BUDGET`) instead of the 3-second heartbeat budget
(`protocol::HEALTH_TIMEOUT`), and the owner waits 10 seconds for Ready
(`worker::READY_TIMEOUT`), so a cold start of a few seconds is not a fault and
the live heartbeat budget is unchanged; a document test in
`crates/rosm-bridge/tests/document.rs` reads these numbers and roles.

The Gazebo bridge helper has a separate, interruptible eight-second native
initialization bound inside the existing ten-second first exchange budget.
Protocol Hello still declares the selected adapter; successful exchange waits for
real native readiness. Native live response waits remain 1.5 seconds. Stop before
native readiness sends the owned child one graceful INT because it cannot yet read
EOF; initialized children receive EOF as before. The shared supervisor exclusively
owns TERM/KILL escalation. The `native-startup` case delays the real adapter,
verifies typed Clock/Pose/IMU/Twist exchange, then proves Stop during a second
initialization leaves no completed exchange or escalation.
