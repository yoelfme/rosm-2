# Launch files to simulation configuration v2: a corpus study

Status: research note, 2026-11-05. It records facts and recommendations. The
owner decides. Facts carry a source. Recommendations are in section 6 and carry
the label **Recommendation**.

Question: which shapes do real ROS 2 (Jazzy, Humble) and Gazebo (Harmonic,
Garden) `ros_gz` launch files take? Which rules let a deterministic converter
map them to the simulation configuration v2 of
[docs/development/reset.md](../development/reset.md)?

## 1. Method and sources

### 1.1 Target format (ROSM-2 at `fd454cb`)

- The v2 fields are `version`, `world`, `world_name`, `initial_state`,
  `scope_topics`, `record_topics`, `harmonic_prefix`, `models`, `helpers`,
  `resource_paths` and `bridge` (reset.md, the field table).
- `models[]` takes `name` (ASCII letters, digits, underscores), `source` (an SDF
  path or a `model://` URI) and `pose` with `position` and a quaternion
  `orientation: [x,y,z,w]`. The world must load the UserCommands system
  (reset.md, "Spawned models").
- `helpers[]` takes `name`, `argv` and an optional `node`. A helper gets its
  files "as written". The Burger URDF must be expanded from xacro before use
  (reset.md, the helpers paragraph).
- `resource_paths` appends folders to `GZ_SIM_RESOURCE_PATH` after the
  defaults. A missing folder is refused (reset.md, field table).
- `bridge` is a mapping set, version 1, with at most 16 mappings
  (`MAX_MAPPINGS`, `crates/rosm-bridge/src/lib.rs` line 46). Each mapping has
  `id`, `kind`, `gz_topic`, `ros_topic`, `frame_id`, optional `child_frame_id`,
  `entity`, optional `bulk` and `qos {reliability, depth}` (lib.rs lines 89–105).
  Depth is 1 to 64 (`QUEUE_DEPTH`, lib.rs). Note (2026-11-19, #369): the
  limit is now 32 mappings; the 16 in these notes is historical.
- The nine kinds (`MappingKind`, lib.rs lines 8–25) and their message pairs
  (`docs/development/bridge.md` lines 21–29):

  | Kind | Gazebo type | ROS type | Direction | Frame rule |
  | --- | --- | --- | --- | --- |
  | `clock` | `gz.msgs.Clock` | `rosgraph_msgs/msg/Clock` | gz → ROS | no frame |
  | `pose` | `gz.msgs.Pose_V` | `geometry_msgs/msg/PoseStamped` | gz → ROS | `entity` + world `frame_id` |
  | `imu` | `gz.msgs.IMU` | `sensor_msgs/msg/Imu` | gz → ROS | `frame_id` required |
  | `twist` | `gz.msgs.Twist` | `geometry_msgs/msg/Twist` | ROS → gz | `frame_id` must be `body`, reliable |
  | `odometry` | `gz.msgs.Odometry` | `nav_msgs/msg/Odometry` | gz → ROS | `frame_id`, optional `child_frame_id` |
  | `tf` | `gz.msgs.Pose_V` | `tf2_msgs/msg/TFMessage` | gz → ROS | frames from each pose |
  | `joint_state` | `gz.msgs.Model` | `sensor_msgs/msg/JointState` | gz → ROS | no frame |
  | `laser_scan` | `gz.msgs.LaserScan` | `sensor_msgs/msg/LaserScan` | gz → ROS | `frame_id`, `bulk` required |
  | `image` | `gz.msgs.Image` | `sensor_msgs/msg/Image` | gz → ROS | `frame_id`, `bulk`, reliable only |

- The two hand-written examples are `examples/fsm-demo/sim/obstacles.json`
  (one `model://` model, one RSP helper, seven mappings) and
  `examples/e2e-pilot/simple_circuit.json` (one URDF model, two helpers, four
  mappings, one resource path).

### 1.2 How ROSM-2 reads launch files today

- XML and YAML launch files go through a native reader
  (`read_launch_file`, `crates/rosm-workspace/src/launch.rs` line 44). It accepts
  only the tags `arg`, `set_env`, `include`, `node` and `executable` (launch.rs
  line 546). It refuses an include of a `.py` file (launch.rs line 590).
- Python launch files go through `workers/launch_description.py`
  (`read_python_launch_file`, launch.rs line 83). The worker imports the
  environment's `launch` library and calls `generate_launch_description()`
  (worker lines 1–10). It handles `DeclareLaunchArgument`,
  `SetEnvironmentVariable`, `IncludeLaunchDescription`, `OpaqueFunction`,
  `ExecuteProcess`/`Node` and `RegisterEventHandler` with `OnProcessExit` to
  `Shutdown` only (worker lines 121–172). Any other action is refused (worker
  line 172). It refuses `shell=True` (line 72) and an explicit `env` (line 74).
  It accepts `additional_env`: that value is a separate attribute of the launch
  `Executable` (ros2/launch `descriptions/executable.py` lines 52–99) and reaches
  the record through `final_env` (worker line 108).
- Evaluation runs code. The worker performs a `Node`'s substitutions (worker
  line 84). The launch `Command` substitution runs `subprocess.run`
  (ros2/launch `substitutions/command.py` line 110). A launch file can also run
  any Python at import time.

### 1.3 Corpus collection

- Date of download: 2026-11-05. Tool: `gh api` for branch heads and trees, then
  `curl` of `https://raw.githubusercontent.com/{repo}/{sha}/{path}`.
- Every file was read as text only. Nothing was run, imported or built.
- Scope of the corpus: 40 launch units (rows C01–C40). A unit is one launch
  file. Three units (C36–C38) are code blocks from two Gazebo documentation
  pages. A third page, `harmonic/ros2_integration.md`, was read for the bridge
  syntax. Ten companion bridge YAML files were read with
  their launch files. Four `ros_gz` library launch files (I1–I4) were read as
  include targets. Seven `ros_gz` source files, two `ros2/launch` files and one gz-math header
  were read for defaults. Three
  bridge test YAML files were read for the YAML schema.
- Left out on purpose: the Humble `ros_gz_sim_demos/launch/diff_drive.launch.py`
  at `856e319` has the same actions as C02, so it adds no shape. Also left out:
  `gz_ros2_control` `diff_drive_example_namespaced.launch.py` (same shape as C27
  plus `namespace='r1'`), JdeRobot `follow_person_harmonic.launch.py` (same
  shape as C32), and the thin wrappers `turtlebot4_gz.launch.py` and Clearpath
  `simulation.launch.py` (two includes each).
- The course lab files were also compared with the local clone at
  `/Users/yoel/Code/galileo/ia/robotica/labs`. Its `HEAD` is the same commit
  `9d5f4d9`. Nothing was written there.

### 1.4 Source repositories

| Key | Repository @ ref | Commit SHA (date) | Licence |
| --- | --- | --- | --- |
| RGJ | gazebosim/ros_gz @ jazzy | `3c15c8edeb747824066e86990f6a4ebfda913c50` (2026-10-29) | Apache-2.0 |
| RGR | gazebosim/ros_gz @ ros2 (rolling) | `c430c9d1eb909570958069df86aa0e5fa345a9e8` (2026-10-27) | Apache-2.0 |
| TB3 | ROBOTIS-GIT/turtlebot3_simulations @ jazzy | `45633014a14e8f438495b532a723e4ad45cbbd31` (2025-06-27) | Apache-2.0 |
| TB4 | turtlebot/turtlebot4_simulator @ jazzy | `b7d0f3b973258481f6cd8137bef9240fb567f566` (2024-10-30) | Apache-2.0 |
| NM | ros-navigation/nav2_minimal_turtlebot_simulation @ main | `f2e881b71061bd0569d5df449b43f9336dd62ff5` (2026-09-21) | Apache-2.0 |
| N2 | ros-navigation/navigation2 @ jazzy | `94d1c2a345dda6ff637e6a72c9101d927ee99f19` (2026-11-03) | GitHub: NOASSERTION. `nav2_bringup/package.xml` and file headers: Apache-2.0 |
| GC | ros-controls/gz_ros2_control @ jazzy | `b49f1ff7de1b1114356241ade5c17aeb1b509761` (2026-11-03) | Apache-2.0 |
| CP | clearpathrobotics/clearpath_simulator @ jazzy | `a26140b5beb3a866f45e493fcd827ad6b57ae4d7` (2026-11-03) | BSD-3-Clause |
| JD | JdeRobot/RoboticsInfrastructure @ humble-devel | `83de16b7bc9829a646f50d21acf7824aaed62b9a` (2026-11-03) | GPL-3.0 (copyleft: no text copied) |
| AO | joshnewans/articubot_one @ new_gazebo | `e8a355fe8eb52c5a40a5240347bc204350a61266` (2024-10-08) | No licence file, GitHub licence null (no text copied) |
| TP | gazebosim/ros_gz_project_template @ main | `045e981d03aac1cc3712ab6bb086f52ea79aebf9` (2026-09-16) | Apache-2.0 |
| DOC | gazebosim/docs @ master | `05287873c23e4a9cfc148e0ad6a08a109fc406d8` (2026-11-04) | CC-BY-4.0 |
| PIA | Invimann/robotica-PIA @ main | `9d5f4d961396a7a9a4d97e3020c067a27744421c` (2026-10-21) | `fsm_demo/LICENSE` Apache-2.0, `end2end_control/LICENSE` GPL-3.0 (read in the local clone) |
| LCH | ros2/launch @ jazzy | `ede227f7d0d0bf37ad09168dc05eca3ddc76a4a4` | Apache-2.0 |
| GM | gazebosim/gz-math @ gz-math7 | `cdac44c31329a04946cfd924024a7d57a34f3b7f` | Apache-2.0 |

A file reference `RGJ:ros_gz_sim/launch/gz_sim.launch.py.in` means
`https://raw.githubusercontent.com/gazebosim/ros_gz/3c15c8edeb747824066e86990f6a4ebfda913c50/ros_gz_sim/launch/gz_sim.launch.py.in`.

### 1.5 Include targets and upstream defaults

These library files are what most corpus rows include. They are not corpus
rows.

| ID | File | What it does |
| --- | --- | --- |
| I1 | `RGJ:ros_gz_sim/launch/gz_sim.launch.py.in` | Declares `gz_args` (default empty), `gz_version`, `on_exit_shutdown` and others (lines 155–178). An `OpaqueFunction` (line 180) builds one `ExecuteProcess` with `shell=True` and `additional_env` (lines 142–143). It adds every package's `<gazebo_ros gazebo_model_path>` export to `GZ_SIM_RESOURCE_PATH` (class `GazeboRosPaths`, line 45, and line 98). |
| I2 | `RGJ:ros_gz_sim/launch/gz_spawn_model.launch.py` | One `create` node. All inputs go as ROS parameters `world, file, string, topic, name, allow_renaming, x, y, z, R, P, Y`. |
| I3 | `RGJ:ros_gz_sim/launch/ros_gz_spawn_model.launch.py` | `RosGzBridge` action plus an include of I2. |
| I4 | `RGJ:ros_gz_bridge/launch/ros_gz_bridge.launch.py` | One `RosGzBridge` action with `config_file`, `bridge_params`, composition options. |

Upstream facts used below:

- `create` flags: `-world -file -param -string -topic -name -allow_renaming
  -x -y -z -R -P -Y`, all pose values default 0 (`RGJ:ros_gz_sim/src/create.cpp`
  lines 42–54). The same names exist as ROS parameters (lines 126–137). A
  parameter overrides the flag only when it is not zero (lines 230–242). The
  pose is `gz::math::Pose3d{x, y, z, R, P, Y}` (line 243). Without `-world`,
  `create` asks the server for its first world (lines 147–173).
- gz-math converts Euler angles as "roll, pitch, yaw around a fixed body frame
  axis. Roll is a rotation about x, pitch is about y, yaw is about z"
  (`GM:include/gz/math/Quaternion.hh` lines 379–383).
- Bridge CLI: `@` is bidirectional, `[` is Gazebo to ROS, `]` is ROS to Gazebo
  (`RGJ:ros_gz_bridge/src/parameter_bridge.cpp` lines 33–36, 87–89).
- Bridge YAML keys: `topic_name, ros_topic_name, gz_topic_name, ros_type_name,
  gz_type_name, direction, publisher_queue, subscriber_queue, qos_profile, lazy,
  frame_id`, plus service keys (`RGJ:ros_gz_bridge/src/bridge_config.cpp` lines
  29–42).
- Bridge defaults: queue 10 each way, `lazy` false, direction BIDIRECTIONAL
  (`RGJ:ros_gz_bridge/include/ros_gz_bridge/bridge_config.hpp` lines 37–46).
  Without `qos_profile`, the QoS is `rclcpp::QoS(KeepLast(10))`
  (`bridge_config.cpp` lines 277–295), which uses the rclcpp default policies.
- `qos_profile` takes `CLOCK, SENSOR_DATA, PARAMETERS, SERVICES,
  PARAMETER_EVENTS, ROSOUT, SYSTEM_DEFAULT, BEST_AVAILABLE`
  (`bridge_config.cpp` lines 49–68).
- `qos_overrides.<topic>.<publisher|subscriber>.<policy>` can change deadline,
  depth, durability, history, liveliness and reliability
  (`RGJ:ros_gz_bridge/src/factory.hpp` lines 64–78).
- A Gazebo-to-ROS message keeps the Gazebo header frame unless the YAML
  `frame_id` overrides it (`factory.hpp` lines 194–201).
- The bridge node declares `config_file`, `expand_gz_topic_names` and
  `override_timestamps_with_wall_time` (`RGJ:ros_gz_bridge/src/ros_gz_bridge.cpp`
  lines 36–38).
- The `GzServer` action (XML tag `<gz_server>`) starts the `ros_gz_sim gzserver`
  node, or a `component_container` when `use_composition` is true
  (`RGJ:ros_gz_sim/ros_gz_sim/actions/gzserver.py` lines 244–283).

## 2. Corpus table

Column key. **Fmt**: Py = Python, XML. **World**: `inc` = include of I1 with
`gz_args`, `exec` = `ExecuteProcess` with `gz sim`, `tag` = `<gz_server>` or
`GzServer`, `—` = no world. **Spawn**: `create` arguments. **Desc**: how
`robot_description` is made, and whether `robot_state_publisher` (RSP) runs.
**Bridge**: `cli` = `parameter_bridge` arguments, `yaml` = `config_file`,
`img` = `ros_gz_image image_bridge`, `remap`, `qos` = `qos_overrides`. **Flow**:
timers, events, `OpaqueFunction` (OF), conditions (cond), loops, groups.
**Env**: `GZ_SIM_RESOURCE_PATH` handling. **Class**: section 5 (S, S+X, E, O).

| ID | File | Lic | Fmt | World | Spawn | Desc | Bridge | Flow | Env | Other | Class |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C01 | RGJ:`ros_gz_sim_demos/launch/camera.launch.py` | Apache | Py | inc `-r camera_sensor.sdf` | — (sensor in world) | — | cli `@` Image, `@` CameraInfo | cond (rviz) | — | rviz | S |
| C02 | RGJ:`ros_gz_sim_demos/launch/diff_drive.launch.py` | Apache | Py | inc `-r diff_drive.sdf` | — (2 vehicles in world) | — | cli `@` Twist ×2, `@` Odometry ×2, qos reliability ×2 | cond | — | rviz | S |
| C03 | RGJ:`…/gpu_lidar_bridge.launch.py` | Apache | Py | inc `-r gpu_lidar_sensor.sdf` | — | — | cli `@` LaserScan (relative `lidar`), `@` PointCloud2 | cond | — | rviz | S |
| C04 | RGJ:`…/image_bridge.launch.py` | Apache | Py | inc `-r sensors_demo.sdf` | — | — | img ×4 topics | cond | — | rqt | S |
| C05 | RGJ:`…/tf_bridge.launch.py` | Apache | Py | exec `gz sim -r <pkg>/models/double_pendulum_model.sdf` | — (model file is the world) | — | cli `[` JointState/Model, `[` TF/Pose_V, remap to `/tf`, `/joint_states` | — | — | rviz | S |
| C06 | RGJ:`…/joint_states.launch.py` | Apache | Py | inc `-r empty.sdf` | params `name`, `topic` | `xacro.process_file` in Python, RSP | cli `[` Clock, `[` JointState, remap | — | — | rviz | E |
| C07 | RGJ:`…/rgbd_camera_bridge.launch.py` | Apache | Py | inc `-r sensors_demo.sdf` | — | — | cli `@` Image ×3, `@` CameraInfo ×2, `@` PointCloud2, remap | cond | — | rviz | S |
| C08 | RGJ:`…/imu.launch.py` | Apache | Py | inc `-r sensors.sdf` | — | — | cli `@` Imu | cond | — | rqt | S |
| C09 | RGJ:`…/navsat_gpsfix.launch.py` | Apache | Py | inc `-v 4 -r spherical_coordinates.sdf` | — | — | cli `@` GPSFix/NavSat | cond | — | rqt | S |
| C10 | RGJ:`…/robot_description_publisher.launch.py` | Apache | Py | inc `-r empty.sdf` | params `name, x, z, Y, topic` | inline URDF string, RSP | — | — | — | rviz | S |
| C11 | RGR:`ros_gz_sim_demos/launch/diff_drive.launch.xml` + `config/diff_drive.yaml` | Apache | XML | tag `world_sdf_file="diff_drive.sdf"`, composition | — | — | `<ros_gz_bridge>` yaml: Twist ×2 R→G, Odometry ×2, TF ×2, lazy, qos reliability ×2 | — | — | 2 static TF nodes, `<executable cmd="gz sim -g">` | S |
| C12 | RGR:`…/camera.launch.xml` + `camera.yaml` | Apache | XML | tag `camera_sensor.sdf` | — | — | yaml Image, CameraInfo, lazy | — | — | static TF to `camera/link/camera`, gz GUI | S |
| C13 | RGR:`…/tf_bridge.launch.xml` + `tf_bridge.yaml` | Apache | XML | tag `$(find-pkg-share …)/models/double_pendulum_model.sdf` | — | — | yaml JointState, TF (gz name ≠ ROS name), lazy | — | — | gz GUI | S |
| C14 | RGR:`…/rgbd_camera_bridge.launch.xml` + yaml | Apache | XML | tag `sensors_demo.sdf` | — | — | yaml Image ×3, CameraInfo ×2, PointCloud2, lazy | — | — | static TF, gz GUI | S |
| C15 | TB3:`turtlebot3_gazebo/launch/turtlebot3_world.launch.py` | Apache | Py | inc `['-r -s -v2 ', <pkg>/worlds/turtlebot3_world.world]`, client inc `-g -v2` | via C16 (`x_pose` −2.0, `y_pose` −0.5) | via C17 | via C16 | includes ×4 | Append | — | E |
| C16 | TB3:`…/spawn_turtlebot3.launch.py` + `params/turtlebot3_burger_bridge.yaml` | Apache | Py | — | `-name $MODEL -file <pkg>/models/turtlebot3_<model>/model.sdf -x -y -z 0.01` | — | yaml via `--ros-args -p config_file:=`: 7 entries incl. TwistStamped R→G, relative names, plus img `/camera/image_raw` except burger | Python `if` on env | reads `os.environ['TURTLEBOT3_MODEL']` | — | E |
| C17 | TB3:`…/robot_state_publisher.launch.py` | Apache | Py | — | — | `open()` URDF by env model, RSP, `frame_prefix` via `PythonExpression` | — | — | reads `TURTLEBOT3_MODEL` | — | E |
| C18 | TB3:`…/turtlebot3_dqn_stage1.launch.py` | Apache | Py | inc `-r -s -v4` + world path, client inc | via C16 | via C17 | via C16 | includes | Append | — | E |
| C19 | TB4:`turtlebot4_gz_bringup/launch/sim.launch.py` | Apache | Py | inc `[world, '.sdf', ' -r', ' -v 4', ' --gui-config ', …]`, world arg default `warehouse` | — | — | cli `[` Clock | — | Set (4 folders), Set `GZ_GUI_PLUGIN_PATH` | — | S |
| C20 | TB4:`…/turtlebot4_spawn.launch.py` | Apache | Py | — | 2 × `-topic` (robot + dock), `-x -y -z -Y`, offsets by custom substitutions | include `robot_description.launch.py` | via C21 | `GroupAction` + `PushRosNamespace`, cond ×4, loop over args | — | static TF to gz-scoped frames, Create 3 nodes, nav2/slam/rviz includes | E |
| C21 | TB4:`…/ros_gz_bridge.launch.py` | Apache | Py | — | — | — | cli 15 entries: LaserScan, String `]`, Int32 `]` ×8, Int32 `[`, Image ×2, PointCloud2, CameraInfo, remaps, topics built from `world` and `robot_name` | list comprehension, `EqualsSubstitution` cond | — | include of Create 3 bridge (not read) | E |
| C22 | NM:`nav2_minimal_tb3_sim/launch/spawn_tb3.launch.py` + `configs/turtlebot3_waffle_bridge.yaml` | Apache | Py | — | `-name -string Command(xacro namespace:=… gz_waffle.sdf.xacro)`, full `-x -y -z -R -P -Y` | — | yaml via parameters dict, `expand_gz_topic_names: True`, 7 entries incl. TwistStamped | — | Append ×2 | namespace on nodes | S+X |
| C23 | NM:`nav2_minimal_tb4_sim/launch/simulation.launch.py` | Apache | Py | world xacro to temp file by `ExecuteProcess`, then inc `-r -s` on `OnProcessExit`, client inc | via C24 | `Command(['xacro', ' ', robot_sdf])`, RSP | via C24 | `OnProcessExit`, `OnShutdown` + OF to delete temp file, `PythonExpression` cond | Append | rviz | E |
| C24 | NM:`nav2_minimal_tb4_sim/launch/spawn_tb4.launch.py` + `configs/tb4_bridge.yaml` | Apache | Py | — | `-name -topic robot_description -x -y -z -R -P -Y` (−8.0, −0.5, 0.01) | from C23 | yaml 8 entries incl. TwistStamped, CameraInfo, img ×2 | cond | — | namespace on nodes | S |
| C25 | N2:`nav2_bringup/launch/tb3_simulation_launch.py` | Apache | Py | world xacro to temp file, exec `gz sim -r -s <tmp>`, client inc `-v4 -g` | via C22 | `open()` URDF, RSP | via C22 | `OnShutdown` + OF, `PythonExpression` cond | — | nav2 bringup, rviz | E |
| C26 | N2:`nav2_bringup/launch/unique_multi_tb3_simulation_launch.py` | Apache | Py | world xacro, exec `gz sim -r -s <tmp>` | 2 robots via C25 → C22 | via C25 | via C22 per namespace | Python loop over robot dicts, `GroupAction`, `LogInfo`, `OnShutdown` | Append ×2 | multi-robot nav2 | E |
| C27 | GC:`gz_ros2_control_demos/launch/diff_drive_example.launch.py` | Apache | Py | inc `' -r -v 1 empty.sdf'` | `-topic robot_description -name diff_drive -allow_renaming true` | `Command(xacro)` inside OF, RSP | cli `[` Clock | OF, `OnProcessExit` chain spawn → JSB → controller | — | 2 controller spawners | E |
| C28 | GC:`…/cart_example_position.launch.py` | Apache | Py | inc `[gz_args, ' -r -v 1 empty.sdf']` | `-topic … -name cart -allow_renaming true` | `Command(xacro)`, RSP | cli `[` Clock | `OnProcessExit` chain | — | 2 controller spawners | S+X |
| C29 | GC:`…/gripper_mimic_joint_example_position.launch.xml` | Apache | XML | `<include>` of I1 (`.py`) `-r -v 1 empty.sdf` | `-topic /robot_description -name gripper -allow-renaming true` | `<let>` + `$(command '$(find-exec xacro) …')`, RSP | cli `[` Clock as `ignition.msgs.Clock` | `if=` | — | 2 controller spawners (no ordering) | S+X |
| C30 | CP:`clearpath_gz/launch/gz_sim.launch.py` | BSD-3 | Py | inc inside OF: `[world, '.sdf', ' -r', ' -v 4', mode]`, mode `-s --headless-rendering` or `--gui-config <tmp>` | — | — | cli `[` Clock | OF reads `$HOME/clearpath/robot.yaml`, writes temp GUI config | Set (worlds, meshes, every `AMENT_PREFIX_PATH` share) | — | E |
| C31 | CP:`clearpath_gz/launch/robot_spawn.launch.py` | BSD-3 | Py | — | `-topic -name ns/robot -x -y -z -Y` after 4 generator nodes | generated at launch time | in generated launch files | OF, `OnProcessExit` ×4 chain, `GroupAction` cond | — | includes files that generators write under `setup_path` | O |
| C32 | JD:`Launchers/simple_circuit.launch.py` | GPL-3.0 | Py | inc `["-s -v4 ", "/opt/jderobot/Scenes/simple_circuit.world"]` | `-name world -file <same world file>` | — | cli `[` Clock | — | — | absolute world path outside any package | S |
| C33 | JD:`CustomRobots/f1/launch/f1.launch.py` | GPL-3.0 | Py | — | `-topic /<ns>/robot_description -name <entity> -allow_renaming true` + 6 pose args | `xacro.process_file` with mappings in Python, RSP | cli `[` Odometry, `]` Twist, then img camera or `[` LaserScan by arg | OF, Python `if` | — | namespace `f1` | E |
| C34 | AO:`launch/launch_sim.launch.py` + `launch/rsp.launch.py` + `config/gz_bridge.yaml` | none | Py | inc `['-r -v4 ', world]`, world arg default `<pkg>/worlds/empty.world` | `-topic robot_description -name my_bot -z 0.1` | `Command` xacro with two launch-argument mappings, RSP | yaml via `-p config_file:=`: 7 entries, ROS name ≠ gz name for cmd_vel, img | — | — | 2 controller spawners, joystick, twist_mux | S+X |
| C35 | TP:`ros_gz_example_bringup/launch/diff_drive.launch.py` + `config/ros_gz_example_bridge.yaml` | Apache | Py | inc `gz_args` = path only (no `-r`) | — (robot in world) | `open()` of `model.sdf` as `robot_description`, RSP | yaml 7 entries incl. `/tf_static` from `pose_static`, qos `durability: transient_local` | cond | — | rviz | S |
| C36 | DOC:`harmonic/ros2_launch_gazebo.md` lines 35–50 | CC-BY | XML | tag `world_sdf_file="$(var world_sdf_file)"` | — | — | — | — | — | — | S |
| C37 | DOC:`harmonic/ros2_launch_gazebo.md` lines 60–102 | CC-BY | Py | inc `gz_args` = package world path | — | — | cli `@` Imu, remap | — | Set `GZ_SIM_RESOURCE_PATH`, Set `GZ_SIM_PLUGIN_PATH` | — | S |
| C38 | DOC:`harmonic/ros2_spawn_model.md` lines 46–75 | CC-BY | XML | — | `<gz_spawn_model>` tag: world, file, model_string, topic, entity_name, x…yaw | — | — | — | — | — | S |
| C39 | PIA:`fsm_demo/launch/sim.launch.py` | Apache | Py | inc `-r <pkg>/worlds/<world>.sdf` inside OF, world arg with choices | `-name turtlebot3_burger -file <tb3>/models/turtlebot3_burger/model.sdf -x 0 -y 0 -z 0.01 -Y 0`, in `TimerAction(3.0)` | `open()` URDF, RSP | cli `[` Clock, `]` Twist, `[` LaserScan, `[` Odometry, `[` TF | OF, `TimerAction` | Set, Set `TURTLEBOT3_MODEL` | — | E |
| C40 | PIA:`end2end_control/launch/f1_lab.launch.py` | GPL-3.0 | Py | inc `-r -v4 <pkg>/worlds/<world>.world` (or `-r -s -v4`) inside OF | via include of C33 in `TimerAction(spawn_delay)`, pose from `config/spawn_poses.yaml` | via C33 | cli `[` Clock, rest via C33 | OF reads YAML, `TimerAction`, `LogInfo` | Set (prepends `custom_robots/models` to the current value) | cross-repository include | E |

Notes on rows:

- C11–C14 come from the `ros2` (rolling) branch. The Jazzy branch has no XML
  demos (tree of RGJ). The `GzServer` action exists in Jazzy (section 1.5).
- C29 uses `-allow-renaming` with hyphens, unlike `-allow_renaming` in
  `create.cpp` line 48. This study did not check whether gflags accepts it.
- C32 starts the server on a world file and then runs `create -file` on the same
  file with the name `world` (JD file, `world_entity_cmd`).
- C37 sets `GZ_SIM_PLUGIN_PATH`. I1 uses the name `GZ_SIM_SYSTEM_PLUGIN_PATH`
  (I1 line 91).

## 3. Frequency summary

Counts are rows out of 40 unless the text says entries.

| Pattern | Count | Rows |
| --- | --- | --- |
| Format Python | 33 | all except the XML rows |
| Format XML | 7 | C11–C14, C29, C36, C38 |
| Format YAML launch | 0 | none in the launch folders of the 14 pinned trees |
| World by include of I1 with `gz_args` | 23 | C01–C04, C06–C10, C15, C18, C19, C23, C27–C30, C32, C34, C35, C37, C39, C40 |
| World by `ExecuteProcess gz sim` | 3 | C05, C25, C26 |
| World by `<gz_server>` or `GzServer` | 5 | C11–C14, C36 |
| No world in the file | 9 | C16, C17, C20, C21, C22, C24, C31, C33, C38 |
| World is a bare file name resolved by Gazebo | 15 | C01–C04, C06–C12, C14, C27–C29 |
| World file name from a launch argument | 9 | C19, C23, C25, C26, C30, C34, C36, C39, C40 |
| World produced by xacro into a temp file | 3 | C23, C25, C26 |
| `-r` (run at start) in the world command | 23 of 31 rows with a world command | C01–C10, C15, C18, C19, C23, C25–C30, C34, C39, C40. Not in C11–C14, C32, C35, C36, C37 |
| `-s` (server only) | 8 | C15, C18, C23, C25, C26, C32, and by argument C30 (`headless`), C40 (`gui:=false`) |
| Separate GUI client (`-g` include or `gz sim -g`) | 8 | C11–C15, C18, C23, C25 |
| `--gui-config` in `gz_args` | 2 | C19, C30 |
| Spawn by `create` (any form) | 14 | C06, C10, C16, C20, C22, C24, C27–C29, C31–C34, C39 |
| Spawn by `<gz_spawn_model>` | 1 | C38 |
| Spawn source `-file` | 3 | C16, C32, C39 |
| Spawn source `-topic` / `topic` param | 10 | C06, C10, C20, C24, C27, C28, C29, C31, C33, C34 |
| Spawn source `-string` | 1 | C22 (xacro output) |
| Robot already inside the world SDF | 5 | C02, C05, C11, C13, C35 |
| Spawn pose has R or P | 3 | C22, C24, C33 (plus C38 attributes) |
| Spawn pose has Y only | 4 | C10, C20, C31, C39 |
| `allow_renaming` true | 4 | C27, C28, C29, C33 |
| RSP in the file | 12 | C06, C10, C17, C23, C25, C27, C28, C29, C33, C34, C35, C39 |
| Description by xacro (any) | 8 | C06, C22, C23, C27, C28, C29, C33, C34 |
| Description by Python `open()` of a file | 4 | C17, C25, C35, C39 |
| Bridge by `parameter_bridge` CLI arguments | 19 | C01–C03, C05–C09, C19, C21, C27–C30, C32, C33, C37, C39, C40 |
| Bridge by YAML `config_file` | 9 | C11–C14 (tag), C16, C34 (`-p` argument), C22, C24, C35 (parameters dict) |
| `ros_gz_image image_bridge` | 5 | C04, C16, C24, C33, C34 |
| Bridge remappings | 5 | C05, C06, C07, C21, C37 |
| `qos_overrides` | 3 | C02, C11 (reliability), C35 (durability) |
| `lazy: true` | 4 | C11–C14 |
| `qos_profile` in YAML | 0 | none in corpus (only the upstream test YAML) |
| `frame_id` in YAML | 0 | none in corpus (only the upstream test YAML) |
| `expand_gz_topic_names` | 1 | C22 |
| Relative (no leading `/`) ROS topic names | 6 | C03, C16, C21, C22, C24, C34 |
| `@` bidirectional entries | 7 rows | C01–C03, C07–C09, C37 |
| `TimerAction` | 2 | C39, C40 |
| `RegisterEventHandler(OnProcessExit)` | 4 | C23, C27, C28, C31 |
| `OnShutdown` | 3 | C23, C25, C26 |
| `OpaqueFunction` | 6 | C27, C30, C31, C33, C39, C40 (and I1, and the `OnShutdown` lambdas of C23, C25, C26) |
| Conditions (`IfCondition`, `UnlessCondition`, `if=`) | 16 | C01–C04, C07–C09, C20, C21, C23–C26, C29, C31, C35 |
| `GroupAction` / `PushRosNamespace` | 3 | C20, C26, C31 |
| Python loop that makes actions | 3 | C20, C21, C26 |
| Python reads files or env, or names temp files, at describe time | 10 | C16, C17, C23, C25, C26, C30, C31, C35, C39, C40 |
| `import xacro` in Python | 2 | C06, C33 |
| `Command` / `$(command)` xacro | 6 | C22, C23, C27, C28, C29, C34 |
| `AppendEnvironmentVariable GZ_SIM_RESOURCE_PATH` | 5 | C15, C18, C22, C23, C26 |
| `SetEnvironmentVariable GZ_SIM_RESOURCE_PATH` | 5 | C19, C30, C37, C39, C40 |
| Other env variables set | 3 | C19 (`GZ_GUI_PLUGIN_PATH`), C37 (`GZ_SIM_PLUGIN_PATH`), C39 (`TURTLEBOT3_MODEL`) |
| Env variable required from the user | 2 | C16, C17 (`TURTLEBOT3_MODEL`, `KeyError` if absent) |
| `ros2_control` controller spawners | 4 | C27, C28, C29, C34 |
| Multi-robot (more than one spawned entity) | 2 | C20 (robot + dock), C26 (2 robots) |
| Namespaced robot nodes | 5 | C20, C22, C24, C26, C33 |
| GUI tools (rviz, rqt) | 20 | C01–C14, C20, C23, C25, C26, C29, C35 |
| Includes of non-library launch files | 10 | C15, C18, C20, C21, C23, C25, C26, C31, C34, C40 |

## 4. Message-type pairs in bridges

Counts are bridge entries (one CLI argument or one YAML item) in the 40 rows.
Direction: G→R = `[` or `GZ_TO_ROS`, R→G = `]` or `ROS_TO_GZ`, Bi = `@` or no
direction. "Supported" means a ROSM-2 kind with the same type pair exists
(section 1.1). Rows C16 count the Burger YAML. The Burger camera YAML adds one
more CameraInfo (TB3:`params/turtlebot3_burger_cam_bridge.yaml`).

| ROS type | Gazebo type | G→R | R→G | Bi | Total | Rows | ROSM-2 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `rosgraph_msgs/msg/Clock` | `gz.msgs.Clock` (C29: `ignition.msgs.Clock`) | 14 | 0 | 0 | 14 | C06, C16, C19, C22, C24, C27–C30, C32, C34, C35, C39, C40 | supported, `clock` |
| `tf2_msgs/msg/TFMessage` | `gz.msgs.Pose_V` | 12 | 0 | 0 | 12 | C05, C11 ×2, C13, C16, C22, C24, C34, C35 ×2, C39 | supported, `tf` |
| `nav_msgs/msg/Odometry` | `gz.msgs.Odometry` | 9 | 0 | 2 | 11 | C02 ×2 (Bi), C11 ×2, C16, C22, C24, C33, C34, C35, C39 | supported, `odometry` (G→R only) |
| `sensor_msgs/msg/Image` | `gz.msgs.Image` | 6 | 0 | 4 | 10 | C01, C07 ×3 (Bi), C12, C14 ×3, C21 ×2 | supported, `image` (G→R, reliable) |
| `sensor_msgs/msg/CameraInfo` | `gz.msgs.CameraInfo` | 6 | 0 | 3 | 9 | C01, C07 ×2 (Bi), C12, C14 ×2, C21, C24, C34 | **not supported** |
| `std_msgs/msg/Int32` | `gz.msgs.Int32` | 1 | 8 | 0 | 9 | C21 | **not supported** |
| `sensor_msgs/msg/JointState` | `gz.msgs.Model` | 8 | 0 | 0 | 8 | C05, C06, C13, C16, C22, C24, C34, C35 | supported, `joint_state` |
| `geometry_msgs/msg/Twist` | `gz.msgs.Twist` | 0 | 6 | 2 | 8 | C02 ×2 (Bi), C11 ×2, C33, C34, C35, C39 | supported, `twist` (R→G only) |
| `sensor_msgs/msg/LaserScan` | `gz.msgs.LaserScan` | 7 | 0 | 1 | 8 | C03 (Bi), C16, C21, C22, C24, C34, C35, C39 | supported, `laser_scan` |
| `sensor_msgs/msg/Imu` | `gz.msgs.IMU` | 3 | 0 | 2 | 5 | C08, C37 (Bi), C16, C22, C24 | supported, `imu` |
| `sensor_msgs/msg/PointCloud2` | `gz.msgs.PointCloudPacked` | 2 | 0 | 2 | 4 | C03, C07 (Bi), C14, C21 | **not supported** |
| `geometry_msgs/msg/TwistStamped` | `gz.msgs.Twist` | 0 | 3 | 0 | 3 | C16, C22, C24 | **not supported** (`twist` takes `Twist` only) |
| `gps_msgs/msg/GPSFix` | `gz.msgs.NavSat` | 0 | 0 | 1 | 1 | C09 | **not supported** |
| `std_msgs/msg/String` | `gz.msgs.StringMsg` | 0 | 1 | 0 | 1 | C21 | **not supported** |
| `geometry_msgs/msg/PoseStamped` | `gz.msgs.Pose_V` | 0 | 0 | 0 | 0 | none | `pose` kind has no use in the corpus |

Totals: 103 `parameter_bridge` entries. 76 entries (74 %) have a supported type
pair. 27 entries do not: CameraInfo 9, Int32 9, PointCloud2 4, TwistStamped 3,
GPSFix 1, String 1. 11 of the 76 supported entries are `@` bidirectional,
which ROSM-2 cannot express (each kind has one direction).

Rows whose bridge entries are all supported: C02, C05, C06, C08, C11, C13,
C19, C27, C28, C29, C30, C32, C33, C35, C37, C39, C40 (17 rows). Rows with some
unsupported entries: C01, C03, C07, C12, C14, C16, C21, C22, C24, C34. C09 has
no supported entry.

`ros_gz_image image_bridge` adds 9 more image topics in 5 rows (C04 ×4, C16 ×1
for non-Burger models, C24 ×2, C33 ×1, C34 ×1). It uses `image_transport`, so
the raw topic maps to the `image` kind. No row bridges camera info through
`image_bridge`. C24 and C34 add a separate CameraInfo entry in YAML.

Upstream also bridges services in YAML (`service_name`, `gz_req_type_name`,
`gz_rep_type_name`, `RGJ:ros_gz_bridge/test/config/full.yaml`). No corpus row
uses them.

## 5. Classification

Classes:

- **S, static-readable**. A text reader that knows the I1–I4 include targets,
  `FindPackageShare` / `get_package_share_directory`, `PathJoinSubstitution`,
  `os.path.join`, string concatenation and `LaunchConfiguration` defaults can
  get world, spawns, RSP and bridge without running Python.
- **S+X**. As S, but the robot description comes from `xacro` with literal
  arguments. The converter must run `xacro` as a tool on a known file.
- **E, needs evaluation**. The values depend on Python logic: `OpaqueFunction`
  bodies, environment reads, file reads, loops, custom substitutions or
  `import xacro`.
- **O, out of scope**. The launch writes the files it later includes, so no
  reader can see the result before it runs.

| Class | Count | Rows |
| --- | --- | --- |
| S | 20 | C01–C05, C07–C14, C19, C24, C32, C35, C36, C37, C38 |
| S+X | 4 | C22, C28, C29, C34 |
| E | 15 | C06, C15, C16, C17, C18, C20, C21, C23, C25, C26, C27, C30, C33, C39, C40 |
| O | 1 | C31 |

Reasons for E, by row: C06 and C33 call `xacro.process_file` in Python. C15
and C18 include C16 and C17, which read `os.environ['TURTLEBOT3_MODEL']`. C16
also adds a node under a Python `if`. C17, C25 and C39 read the URDF with
`open()` (C35 does too, but its path is a constant and the robot is in the
world, so C35 stays S). C20 uses custom substitutions from TurtleBot 4 and
iRobot packages. C21 builds topics with a list comprehension. C23, C25 and C26
make the world with `xacro` into a temp file and order the server with events.
C26 loops over robots. C27, C30, C39 and C40 put the world or RSP in an
`OpaqueFunction`. C30 reads `$HOME/clearpath/robot.yaml`. C40 reads
`config/spawn_poses.yaml`.

Parts that are out of scope in every class: rviz, rqt, the Gazebo GUI client,
Nav2 bringup, SLAM, joystick, `twist_mux`, Create 3 nodes and static transform
publishers that only rename frames. A converter can list them as "not
converted" (section 6).

What the current ROSM-2 readers do with this corpus (reading of the code, not
a run):

- The native XML reader refuses all 7 XML rows: `<gz_server>` (C11–C14, C36),
  `<ros_gz_bridge>` (C11–C14), `<gz_spawn_model>` (C38), and `<let>` plus the
  `.py` include (C29) are outside launch.rs lines 546 and 590.
- The Python worker refuses every row that includes I1 under a true
  condition, because I1 makes an `ExecuteProcess` with `shell=True` (I1 line
  143, worker line 72). That is up to 23 world rows, plus C25 when its GUI
  client include runs. It also refuses `AppendEnvironmentVariable`
  (C15, C18, C22, C23, C26), `TimerAction` (C39, C40), `GroupAction` (C20, C26,
  C31), `LogInfo` (C26, C40) and `OnShutdown` (C23, C25, C26) at worker line
  172, and `OnProcessExit` handlers whose actions are not `Shutdown` (C23, C27,
  C28, C31) at worker line 167 and the `shutdown` helper (worker line 62).
- Rows the worker can describe today: C05, C16 and C17 (with
  `TURTLEBOT3_MODEL` set), C24 and C33. C33 runs `xacro.process_file` while it
  is described. C21 depends on the Create 3 bridge include, which this study
  did not read.

## 6. Implications for a converter

Each item names its evidence rows. Facts come first, then the recommendation.

### 6.1 Reader choice

Facts: 24 of 40 rows are S or S+X. 15 rows need evaluation. Evaluation runs
the launch file's Python and any `Command` subprocess (section 1.2). The
current worker refuses the dominant world pattern (section 5).

**Recommendation R0.** Read statically by default. Recognise I1, I2, I4 and
the `GzServer`, `RosGzBridge` and `GzSpawnModel` tags by name and read their
arguments, instead of evaluating them. Offer evaluation through the worker only
as an explicit owner opt-in, and teach it to intercept an include of I1 the
same way. Evidence: C01–C14, C19, C24, C32, C35–C38 (S), C15–C40 for the
include shapes.

### 6.2 World

**Recommendation R1.** World source, in this order:

1. Include of I1: split `gz_args` like a shell. Take the one token that is not
   a flag or a flag value as the world. Flags seen: `-r`, `-s`, `-g`, `-v N`,
   `--gui-config PATH`, `--headless-rendering`. Evidence: C01–C04, C06–C10,
   C15, C18, C19, C27–C30, C32, C34, C35, C37, C39, C40.
2. `GzServer` / `<gz_server world_sdf_file>`: take `world_sdf_file`. Refuse
   `world_sdf_string`. Evidence: C11–C14, C36.
3. `ExecuteProcess` whose `cmd` starts with `gz sim`: take the non-flag token.
   Evidence: C05, C25, C26.
4. An I1 include whose `gz_args` has `-g` and no world is a GUI client. Drop
   it with a note. Evidence: C15, C18, C23, C25. Also drop `<executable
   cmd="gz sim -g">`. Evidence: C11–C14.

Defaults the converter must choose:

- A bare world name (`empty.sdf`, `sensors_demo.sdf`) is found by Gazebo on
  its resource path. Evidence: C01–C04, C06–C12, C14, C27–C29 (15 rows). Resolve it at
  conversion time against the runtime's Gazebo worlds folder and the resource
  paths, and write the absolute path. Refuse when no file matches.
- A world name without extension plus `'.sdf'` (C19, C30) resolves the same
  way.
- A world made by `xacro` into a temp file (C23, C25, C26) needs the S+X rule
  (R5) on the world, or a refusal.
- `-r` (run at start) has no v2 field. ROSM-2 opens paused and starts on
  `start` (reset.md, "Order and state"). Drop `-r` with a note. Evidence: 23
  rows (section 3).
- `-s`, `-v`, `--gui-config` and `--headless-rendering` have no v2 field. Drop
  them with a note.
- Read `world_name` from the SDF, not from the launch file. No row states it
  except as part of topic names (C21, C35 YAML `/world/demo/...`).

### 6.3 Models and pose

**Recommendation R2.** Map each `create` node (flag form or parameter form) to
one `models[]` entry.

- `name` from `-name` / `name`. Refuse names outside ASCII letters, digits and
  underscore (reset.md). Seen values that fail: `ns/robot` (C31) and any
  namespaced name from `GetNamespacedName` (C20).
- `source` from `-file` (C16, C39). For `-topic robot_description` (C06, C10,
  C20, C24, C27–C29, C31, C33, C34), follow the RSP of the same launch tree to
  its file: `open()` path (C17, C25, C35, C39), `Command(xacro …)` (C23, C27,
  C28, C29, C34) or `xacro.process_file` (C06, C33). Refuse inline strings
  (C10) and `-string` unless it is the `Command(xacro …)` shape (C22).
- `pose.position` from `x, y, z`, default 0 (create.cpp lines 49–54). When the
  file gives both a flag and a parameter, the non-zero parameter wins
  (create.cpp lines 230–242).
- `pose.orientation` from `R, P, Y` with the gz-math rule: fixed axes, roll
  about x, then pitch about y, then yaw about z (Quaternion.hh lines 379–383).
  For yaw only, `[0, 0, sin(Y/2), cos(Y/2)]`. Check: `spawn_poses.yaml` gives
  `simple_circuit` yaw −1.5708, and `simple_circuit.json` holds
  `[0, 0, -0.7071080798594735, 0.7071054825112363]`, which is that formula.
  Evidence: C10, C20, C22, C24, C33, C39, C40.
- `allow_renaming` true (C27, C28, C29, C33) has no v2 field. ROSM-2 spawns
  with no renaming (reset.md). Drop it with a note.
- Pose values that come from custom substitutions (C20 dock offsets) or from a
  YAML that Python reads (C40) need evaluation.
- A `create -file` whose file is the world file (C32) duplicates the world.
  Drop it with a note.
- A spawned model needs UserCommands in the world (reset.md). The converter
  should check the world SDF and refuse early. This study did not check which
  corpus worlds load UserCommands.

### 6.4 Helpers

**Recommendation R3.** Map each RSP to one helper:
`["ros2", "run", "robot_state_publisher", "robot_state_publisher", <file>]`
with `node` `/robot_state_publisher`, as in `obstacles.json`. Evidence: C06,
C10, C17, C23, C25, C27–C29, C33–C35, C39. Refuse RSP parameters that the
positional form cannot carry, such as `frame_prefix` (C17) or a namespace
(C20, C23, C26, C33), or map them to `--ros-args` (owner decides).

**Recommendation R4.** Controller spawners (C27, C28, C29, C34) need the
`gz_ros2_control` plugin inside the robot and an order (`OnProcessExit` in C27
and C28). Helpers start with no order (reset.md, helpers start "after its
first observation and before `ready`"). Refuse spawners in the first version,
or accept them as helpers with a written caveat. Owner decides.

### 6.5 Xacro

**Recommendation R5.** Run `xacro` as a tool on a known file with literal
`name:=value` arguments. Write the expanded file beside the configuration and
name that file in `models[].source` and the RSP helper. reset.md already
requires an expanded URDF for the Burger. Evidence: C06, C22, C23, C27, C28,
C29, C33, C34, and C23, C25, C26 for worlds. Refuse xacro arguments that come
from Python logic (C33 mappings from performed arguments).

### 6.6 Bridge

**Recommendation R6.** One mapping per supported entry:

- Kind by the type pair of section 4. Refuse or skip unsupported pairs (owner
  decides). The most common unsupported pairs in Jazzy robot files are
  TwistStamped (C16, C22, C24) and CameraInfo (C12, C14, C21, C24, C34).
- Direction by kind. `[` / `GZ_TO_ROS` and `]` / `ROS_TO_GZ` must match the
  kind's direction, else refuse. `@` / `BIDIRECTIONAL` takes the kind's
  direction, with a note that the reverse half is lost. Evidence: C01–C03,
  C07–C09, C37.
- Topics: CLI `topic@…` and YAML `topic_name` give the same name on both sides.
  YAML `ros_topic_name` and `gz_topic_name` give two names (C13, C14, C34,
  C35). A remapping of the bridge node renames the ROS side (C05, C06, C07,
  C21, C37). Add a leading `/` to a relative ROS name when the namespace is
  empty (C03, C16, C22, C24, C34). Refuse a non-empty namespace or
  `expand_gz_topic_names` (C22) unless the owner adds a namespace rule.
- `id` from the ROS topic: drop the leading `/` and replace `/` with `_`.
- More than 16 mappings: refuse (lib.rs line 46). C21 has 15 before its
  Create 3 include.
- `lazy` (C11–C14) has no v2 field. Drop it.
- `image_bridge` topics map to `image` (C04, C16, C24, C33, C34).

Defaults the converter must choose:

- **QoS reliability.** Upstream default is `KeepLast(10)` with rclcpp default
  policies (bridge_config.cpp lines 277–295). The corpus overrides reliability
  only in C02 and C11 (`reliable`). The ROSM-2 examples use `best_effort` for
  clock, scan, imu, odometry and joints, and `reliable` for twist, tf and image
  (`obstacles.json`, `simple_circuit.json`). `twist` and `image` must be
  reliable (bridge.md lines 24 and 29). Recommendation: depth 10 and
  `reliable` for every kind, which keeps the upstream behaviour. Honour
  `qos_overrides.*.reliability` and `qos_profile: SENSOR_DATA` when present.
  The owner decides between this and the examples' `best_effort`.
- **QoS durability.** v2 has no durability field. C35 sets `/tf_static` to
  `transient_local`. Refuse or note it.
- **frame_id.** No corpus row states a frame for a bridge. Upstream copies the
  Gazebo header frame (factory.hpp lines 194–201). Gazebo frames are scoped
  names, which the static transform publishers in C12, C14 and C20 show
  (`camera/link/camera`, `<robot>/rplidar_link/rplidar`). ROSM-2 requires an
  explicit `frame_id` for `imu`, `laser_scan`, `image` and `odometry`, and
  `body` for `twist`. Recommendation: take the frame from the sensor's link in
  the robot description (URDF or SDF), and `odom` / the DiffDrive
  `child_frame_id` for odometry. Refuse when it is not found. This is the
  default most likely to be wrong.
- **bulk.** `laser_scan` and `image` need `bulk.max_bytes`. Compute it from the
  sensor in the SDF (image width × height × bytes per pixel, scan samples × 4
  × 2). Refuse when the sensor is not found.
- **Clock topic.** Corpus rows bridge the Gazebo topic `/clock` (14 rows). The
  ROSM-2 examples use `/world/<name>/clock`. This study did not check what
  Gazebo publishes on each. Owner question.
- **`ignition.msgs.*`** names (C29, and the upstream test YAMLs) are older
  spellings of `gz.msgs.*`. Accept them as aliases.

### 6.7 Environment and resource paths

**Recommendation R7.** Map `GZ_SIM_RESOURCE_PATH` from `Set` and `Append`
actions to `resource_paths`, each as an absolute existing folder. Evidence:
C15, C18, C19, C22, C23, C26, C30, C37, C39, C40. Facts to keep in mind:

- `resource_paths` appends after the ROSM-2 defaults (reset.md). A `Set`
  replaces the whole value (C19, C30, C37, C39). The converter cannot keep that
  "replace" meaning. Note it.
- I1 also adds every package's `gazebo_ros gazebo_model_path` export (I1 line
  45). A converter that copies only the explicit actions misses those paths.
  Compute them from the package manifests of the selected runtime, or note the
  gap.
- `os.pathsep`-joined values (C19, C30) split into one entry per folder.
- Other variables (`GZ_GUI_PLUGIN_PATH` C19, `GZ_SIM_PLUGIN_PATH` C37,
  `TURTLEBOT3_MODEL` C39) have no v2 field. Treat `TURTLEBOT3_MODEL` as a
  conversion input (C16, C17 need it). Drop GUI paths. Refuse a system plugin
  path or ask the owner.

### 6.8 Timers and events

**Recommendation R8.**

- `TimerAction` around a spawn (C39, C40) waits for the server. ROSM-2 spawns
  after it observes the world (reset.md, #200). Drop the timer.
- `OnProcessExit` that starts the server after `xacro` (C23) folds into R5.
- `OnProcessExit` chains of controller spawners (C27, C28) follow R4.
- `OnShutdown` cleanup of temp files (C23, C25, C26) is not needed when R5
  writes a kept file. Drop it.
- `OnProcessExit` chains of generators (C31): refuse (class O).

### 6.9 Fields launch files do not give

**Recommendation R9.**

- `scope_topics` is required and non-empty (reset.md). Default: every ROS topic
  of the bridge mappings, plus `/robot_description` and `/tf_static` when an RSP
  helper exists. Evidence: `obstacles.json` lists these and more. Owner
  decides on `/rosout` and `/parameter_events`.
- `record_topics`: default empty, because recording needs rosbag2 in the
  runtime (reset.md). Owner decides.
- `initial_state`: leave it out. reset.md derives it from the world.

### 6.10 What to refuse

**Recommendation R10.** Refuse, with a sentence that names the row's action:

- class O launch files (C31),
- spawn names that fail the v2 name rule (C20, C31),
- more than 16 mappings, an unsupported pair when the owner picks "refuse",
- `world_sdf_string` and `-string` that is not xacro,
- values that only Python logic can make, when evaluation is off (the E rows),
- duplicate spawns of one name (C26 needs namespaces that v2 cannot express).

List, but do not refuse, the parts with no v2 meaning: rviz, rqt, GUI client,
Nav2, SLAM, joystick, `twist_mux`, static transform publishers, `LogInfo`.

### 6.11 Coverage estimate

With R0–R9 and static reading, the world, spawn, RSP and supported bridge
entries of the 24 S and S+X rows convert without Python. Of the 103 bridge
entries, 76 have a kind. 11 of those lose a reverse direction. The 15 E rows
need evaluation or hand edits. This estimate comes from reading, not from a
converter run.

## 7. Open questions for the owner

1. Static reader only, or static plus an opt-in evaluation that runs launch
   Python and `xacro`?
2. QoS default: `reliable` depth 10 (upstream) or `best_effort` for sensors
   (the examples)?
3. Unsupported pairs: refuse the conversion, or skip and warn? Add kinds for
   `TwistStamped` and `CameraInfo` (the two most common gaps)?
4. `@` bidirectional: accept with a note, or refuse?
5. Clock: bridge Gazebo `/clock` or `/world/<name>/clock`?
6. `frame_id` source: robot description, user prompt, or refuse?
7. Xacro: where to write the expanded file, and which xacro (the runtime's)?
8. `SetEnvironmentVariable` versus the append-only `resource_paths`, and the
   implicit `gazebo_model_path` exports of I1.
9. `ros2_control` spawners: refuse, or helpers with a caveat?
10. Default `scope_topics` and `record_topics`.
11. Namespaces and multi-robot launches (C20, C26): out of scope for now?
