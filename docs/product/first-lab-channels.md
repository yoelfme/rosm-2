# TurtleBot3 fixture ROS topic coverage

Status: accepted topic coverage for the TurtleBot3 fixture. The user confirmed the five original topics, seven additions, and extensible topic inspection with “Those are ok, lets start with those.” The [current product charter](../../PRODUCT.md) defines a general-purpose native ROS environment; this list is neither its topic whitelist nor its first-milestone scope. Linux reference output is measured in the [original reference report](../validation/reference-2026-10-15/README.md) and [corrected sensor-frame verification](../validation/sensor-frames-2026-10-15/README.md). Native producers and application diagnostics remain unverified.

Decision owner: [Define correctness, fidelity, and performance release gates](https://github.com/yoelfme/rosm-2/issues/8). The accepted performance and pause/reset behavior is recorded in the [validation proposal](first-lab-validation.md).

## Accepted fixture inventory

Here, channels means ROS topics. The last column names the producer of each topic in the #203 configuration (spec #182): the lab's `obstacles.sdf` unchanged, `model://turtlebot3_burger` at the lab's spawn point, robot_state_publisher as a helper, a clock bridge mapping and a program beside the simulation. A Gazebo-only topic is one the Burger advertises in Gazebo and no bridge mapping carries into ROS yet. Discovering a topic, decoding its messages, and providing a working publisher are separate capabilities. This fixture must explicitly verify all three where applicable; unrelated projects need not launch these producers.

| Topic | Message type | Producer and fixture status | Producer in the #203 configuration |
| --- | --- | --- | --- |
| `/cmd_vel` | `geometry_msgs/msg/Twist` | Python controller → simulator. Already in the course bridge. Preserve the course's message type when selecting newer dependencies. | Bridge: a twist mapping (reliable, body frame) from ROS `/cmd_vel` to the Burger's DiffDrive `/cmd_vel`; the program publishes it. |
| `/scan` | `sensor_msgs/msg/LaserScan` | Simulator lidar → ROS. Already in the course bridge; verify the actual sensor and renderer. | Gazebo system: the Burger's `gpu_lidar` under the world's Sensors system, advertised as `/scan` in Gazebo. `laser_scan` over the bulk ring, with `frame_id` `base_scan`, proved before and after Reset by the lab test of #216. |
| `/clock` | `rosgraph_msgs/msg/Clock` | Simulator → ROS. Already in the course bridge; this is simulation time, not UI refresh time. | Bridge: the typed clock mapping from `/world/obstacles/clock`. |
| `/odom` | `nav_msgs/msg/Odometry` | Simulator differential drive → ROS. Already in the course bridge; validate frames, units and timestamps. | Bridge: the odometry mapping from the Burger's DiffDrive `/odom` (frames odom → base_footprint), 50 Hz. |
| `/tf` | `tf2_msgs/msg/TFMessage` | Simulator odometry transforms and robot-state publisher's movable-joint transforms. The course bridges simulator TF and launches the state publisher, but does not bridge the joint states needed for wheel updates. Check transform ownership and avoid conflicting publishers. | Bridge: the tf mapping (reliable, as tf2's listener requires) from the Burger's DiffDrive `/tf`, odom → base_footprint at 50 Hz; plus the helper robot_state_publisher's wheel transforms from the bridged `/joint_states`. |
| `/tf_static` | `tf2_msgs/msg/TFMessage` | Robot-state publisher supplies fixed URDF transforms. Expected from the existing launch if initialization succeeds; verify late-joining subscribers. | Helper: robot_state_publisher with the Burger URDF; no bridge kind. The pinned URDF is a xacro whose link names carry a literal `${namespace}`, so as configured the helper publishes `${namespace}base_scan` and the static tree never joins the DiffDrive's `base_footprint` until the URDF is expanded with an empty namespace (expand the xacro before naming it in the configuration: [reset.md's helpers](../development/reset.md#order-and-state), #225; the expanded file ships with #186). |
| `/joint_states` | `sensor_msgs/msg/JointState` | The selected Burger's wheel-joint publisher and added Gazebo-to-ROS bridge are measured in the reference. Match names, values, frames where applicable, and actual publication rate in the candidate. Robot-state publisher consumes this topic; it does not generate joint motion. | Bridge: the joint_state mapping from the Burger's JointStatePublisher `/joint_states` (best effort; 1,000 Hz at the source, the exchange drops most and counts them). |
| `/imu` | `sensor_msgs/msg/Imu` | The selected sensor, added Imu system and bridge are active in the reference. Validate frame, units, covariance/noise and cadence in the candidate; resolve the observed frame mismatch below. | Imu kind, silent: the lab's `obstacles.sdf` loads no Imu system, so the Burger's `tb3_imu` sensor publishes nothing and an imu mapping on `/imu` carries nothing until the world loads one. |
| `/robot_description` | `std_msgs/msg/String` | Robot-state publisher supplies the URDF description. Expected from the existing launch; inspect the retained description and link it to the robot/frame view. | Helper: robot_state_publisher with the Burger URDF; no bridge kind. |
| `/rosout` | `rcl_interfaces/msg/Log` | ROS client nodes emit logs when rosout is enabled. Preserve node, severity and timestamps. Keep arbitrary process stdout/stderr source-attributed separately. | Helper and program: every ROS node of the simulation's context. |
| `/parameter_events` | `rcl_interfaces/msg/ParameterEvent` | ROS nodes emit parameter declarations/changes/deletions. Inspect actual events; this topic does not supply a retained snapshot of all current parameters. | Helper and program: every ROS node of the simulation's context. |
| `/diagnostics` | `diagnostic_msgs/msg/DiagnosticArray` | ROSM-2 health reporting for the active simulator, bridge, sensor and runtime components exercised by this fixture. No producer was identified in the inspected course. Define actual measurements, component names, cadence, QoS and stale/error policy before implementing it; an unrelated project does not require these components to be running. | Not yet. |

The first five are confirmed source-level mappings in the [pinned course launcher](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py). The [Burger asset](https://github.com/ROBOTIS-GIT/turtlebot3_simulations/blob/45633014a14e8f438495b532a723e4ad45cbbd31/turtlebot3_gazebo/models/turtlebot3_burger/model.sdf) is now selected and exercised in the Linux reference, with the declared adaptations and package/asset hashes in the reference report.

Static transforms, description and joint-state consumption are documented by [Jazzy robot_state_publisher](https://github.com/ros/robot_state_publisher/blob/jazzy/README.md). ROS node events/logging and their message definitions are established by [Jazzy rclpy Node](https://github.com/ros2/rclpy/blob/jazzy/rclpy/rclpy/node.py), [rosout defaults](https://github.com/ros2/rcl/blob/jazzy/rcl/include/rcl/logging_rosout.h), and [DiagnosticArray](https://github.com/ros2/common_interfaces/blob/jazzy/diagnostic_msgs/msg/DiagnosticArray.msg). These branch links are background documentation; the measured reference has exact archive and package pins.

## Measured reference details

The reference emits all eleven non-application topics above. Lidar measures 5 Hz, IMU approximately 200 Hz, odometry 50 Hz, and joint states 1,000 distinct timestamps per simulation second. The odometry asset's `odom_publisher_frequency` spelling is not the plugin's supported `odom_publish_frequency`, so its declared 30 does not describe runtime output. Preserve this measured workload for the fixture's candidate comparison; other projects retain their own configured rates.

The pinned description requires Xacro expansion with an empty namespace to connect the dynamic wheel transforms. Late readers receive `/tf_static` and `/robot_description`; the reference generates real rosout and parameter-change events. Endpoint discovery reports reliability/durability but exposes some history/depth fields as unknown; retain that distinction in the inspector.

The upstream IMU frame (`turtlebot3_burger/imu_link/tb3_imu`) is absent from the original URDF TF tree. The [sensor-frame audit and accepted correction](first-lab-validation.md#sensor-frame-audit-and-accepted-correction-policy) also confirm physical/description placement discrepancies for both IMU and lidar. The user accepted preserving physical sensor locations and correcting the description/transforms in a new versioned profile. Verification includes a fixed alias connecting the unchanged IMU header to its actual measurement frame. Topic availability alone does not establish a correct sensor transform tree. Paused clock/joint publishers can emit repeated unchanged timestamps. Application diagnostics are still a required native producer, with no fabricated Linux substitute.

## Required fixture extensions for the accepted additions

- Bridge the simulator's wheel joint states and IMU into ROS using the supported conversions. The course currently bridges neither. See the [Jazzy ros_gz_bridge mappings](https://github.com/gazebosim/ros_gz/blob/jazzy/ros_gz_bridge/README.md).
- Ensure the separate [Gazebo Imu system](https://github.com/gazebosim/gz-sim/blob/gz-sim8/src/systems/imu/Imu.hh) is loaded and producing data. The world's rendering Sensors system alone is not evidence that an IMU is active.
- Preserve the effective joint-state and IMU rates. The selected model declares a 200 Hz IMU; its joint publisher omits a rate. The inspected [JointStatePublisher implementation](https://github.com/gazebosim/gz-sim/blob/gz-sim8/src/systems/joint_state_publisher/JointStatePublisher.cc) publishes each simulation iteration by default, now observed as 1,000 distinct stamps per simulation second. Do not silently lower either workload to pass the accepted performance targets.
- Provide real application diagnostics. Publish observed component health; never synthesize healthy readings for components that have not started or been measured. Gazebo fidelity comparisons use the Linux reference's physics/sensor outputs; ROSM-2-specific health reporting is a separate application acceptance case.
- Apply and record matching sensor/bridge changes in the Linux reference and native candidate. Broader observability is an explicit project-reference extension; it must not be described as unchanged course-launch parity.

## QoS, freshness and reset checks

Preserve the selected producers' endpoint policies and test compatible subscriptions with ordinary Jazzy nodes. The inspected Jazzy defaults illustrate why one global policy or freshness rule is inappropriate:

- `/tf_static` and `/robot_description` are reliable, transient-local snapshots. A newly opened inspector must obtain retained data with suitable QoS.
- `/rosout` is a log stream. Its default profile is reliable and transient-local, with depth 1000 and a 10-second lifespan; it is not a permanent log archive. Persist earlier run logs through the application's accepted log-history behavior.
- `/parameter_events` is reliable and volatile with depth 1000. It is an event stream; a late subscription does not establish the current parameter values.
- The inspected bridge defaults are reliable/volatile with depth 10. Its sensor-data profile uses best effort/depth 5. A reliable subscription will not match a best-effort publisher; select policies deliberately instead of assuming every sensor uses one profile.

Sources: [TF QoS](https://github.com/ros2/geometry2/blob/jazzy/tf2_ros/include/tf2_ros/qos.hpp), [robot-state publisher implementation](https://github.com/ros/robot_state_publisher/blob/jazzy/src/robot_state_publisher.cpp), [parameter/sensor QoS profiles](https://github.com/ros2/rmw/blob/jazzy/rmw/include/rmw/qos_profiles.h), [rosout profile](https://github.com/ros2/rcl/blob/jazzy/rcl/include/rcl/logging_rosout.h), and [bridge defaults](https://github.com/gazebosim/ros_gz/blob/jazzy/ros_gz_bridge/src/bridge_config.cpp).

Silence on an event/log topic or unchanged static data is not a missing-sensor failure. Evaluate periodic sensor freshness using simulation state and time; paused simulation is expected to stop simulated progress. On reset, distinguish retained model metadata from stale dynamic samples, associate observations with the new run, and preserve labelled historical logs.

## Extensible topic inspection

Accepted inspection behavior exercised by this fixture and reusable across ROS projects:

1. Discover topics exposed by the connected ROS graph, including topics outside the twelve-topic baseline. Show their names, advertised types, endpoints and available QoS information.
2. Decode and inspect messages when their definitions and runtime type support are available. Show units/frames/timestamps where the message schema supports them.
3. Keep unknown types discoverable with an explicit definition-unavailable state. Do not promise that arbitrary custom packages can be inspected without their type support or that discovery starts their producers.
4. Distinguish a missing publisher, QoS incompatibility, unavailable type support, expected silence and a producer failure. Specialized viewers can extend the generic inspector without renaming ROS concepts.

This document covers topic discovery/inspection. Services, actions, parameter editing, package/build and launch workflows require their own cases in [the general compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13); their absence from this topic list does not defer or exclude them from the product.

## Fixture boundary and wider coverage

The TurtleBot3 fixture exercises the twelve-topic set above plus extensible topic inspection. Camera/depth, mapping/navigation, other language clients and hardware workflows belong in [the general compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13). This fixture does not determine their product priority or milestone placement.

The inspected Burger/course does not establish camera/depth producers, a SLAM map, a Nav2 stack, or simulated battery telemetry. Providing those channels requires corresponding sensors, robot/world changes or ROS nodes, with their own fidelity and performance cases. They can be discovered when external publishers exist, and generically inspected when type support is available; a generic browser does not itself implement those systems. No battery simulator was added to this fixture, and its absence is not a product-wide exclusion.
