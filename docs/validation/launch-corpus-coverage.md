# Launch corpus coverage (2026-11-05)

Gate of spec #320 (decision Q20), issue #327. ROSM-2 at `62b6c7f` plus branch `feat/gate-327`.

## What this page is

Each of the 40 rows of [the corpus study](../research/launch-to-simulation-corpus.md) section 2 gets one result:

- **converted**: the configuration is written, and the report has no dropped, skipped or refused line.
- **converted with warnings**: the configuration is written. The counts are the dropped, skipped and refused lines of the report. A refused line names one part that the converter did not write (for example a world that no resource path holds). The rest of the file converts.
- **refused**: no configuration is written. The sentence says why.

Two tests in `crates/rosm-workspace/tests/from_launch.rs` make the two tables below. Each test compares its table with this page. `ROSM_BLESS=1` writes the table again.

- `the_corpus_coverage_table_is_the_published_one` runs in each `cargo test`. It reads the fixtures under `tests/fixtures/from_launch/prefix` with the stub launch library. The stub library has only the launch names that the fixtures need, so 12 rows that need `--evaluate` stop with a sentence that names the missing Python module or launch name.
- `the_corpus_coverage_table_in_a_real_environment` is ignored by default. Set `ROSM_COVERAGE_PREFIX` to a RoboStack Jazzy environment that has the packages that the rows include. The run on this page used `ros2launch`, `xacro`, `ros_gz_sim`, `ros_gz_bridge`, `ros_gz_sim_demos`, `turtlebot3_gazebo`, `turtlebot4_gz_bringup`, `irobot_create_common_bringup`, `nav2_common`, `nav2_bringup`, `nav2_minimal_tb3_sim`, `nav2_minimal_tb4_sim`, `gz_ros2_control_demos`, `robot_state_publisher` and `clearpath_config` from `https://prefix.dev/robostack-jazzy` (osx-arm64, installed 2026-11-05).

## Sources of the rows

- 32 rows use the upstream file at the commit that the corpus pins (`tests/fixtures/from_launch/MANIFEST`). Licences: Apache-2.0 and BSD-3-Clause.
- 8 rows use an own fixture with the same shape, because the licence keeps the upstream text out of the repository (Q19): C31 (W1), C32, C33, C34, C36, C37, C38 and C40 (E3). The real C40 file, `end2end_control/launch/f1_lab.launch.py`, is converted and run in the lab check of #327.
- In the real environment, the installed files come first. The installed launch files of C06, C15–C18, C20, C21, C25–C27 are the same bytes as the pinned files. C23 (`nav2_minimal_tb4_sim/launch/simulation.launch.py`, release 1.0.1) is different from the pinned file in 26 lines. C30 (`clearpath_gz`) is not in RoboStack: the pinned file and a stub world are in the fixtures.
- C30 gets `setup_path:=/nonexistent/clearpath/`. Its default is `$HOME/clearpath/`, and the evaluation context has no `HOME`. Without the argument, the row stops with `SubstitutionFailure: environment variable 'HOME' does not exist`.
- C31 is out of scope (Q20). Its fixture W1 shows the refusal.

## Result

| Run | In-scope rows (39) that convert | Of these, with a refused part | Refused | Crash |
| --- | --- | --- | --- | --- |
| Fixtures, stub launch library (each `cargo test`) | 27 | 8 | 12 (named module or name missing from the stub library) | 0 |
| RoboStack Jazzy environment | 39 | 15 | 0 | 0 |

C31 is refused in both runs, as Q20 says.

The refused parts in the real environment are these. Each line is in the report of the row.

- No world, because the file only spawns or only bridges: C16, C17, C20, C21, C22, C24, C33, C38.
- No bridged topic for `scope_topics`: C09, C10, C17, C36, C38.
- A world include from Gazebo Fuel (`Ground Plane`) that no resource path holds, so `initial_state` is not written: C15, C18.
- A model that reads a description topic that no `robot_state_publisher` of the file gives: C20 (`standard_dock`), C24 (`turtlebot4`).
- A model without a name: C23. The release file passes `-entity`, which `create` does not read.
- A world path that does not exist: C32 (an absolute path outside every package, as in the GPL row).

## Fixtures, stub launch library

<!-- fixtures:start -->
| Row | Read | Result | Fixture |
| --- | --- | --- | --- |
| C01 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/camera.launch.py`: upstream file at the pinned commit |
| C02 | text | converted with warnings (8 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/diff_drive.launch.py`: upstream file at the pinned commit |
| C03 | text | converted with warnings (4 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/gpu_lidar_bridge.launch.py`: upstream file at the pinned commit |
| C04 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/image_bridge.launch.py`: upstream file at the pinned commit |
| C05 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/tf_bridge.launch.py`: upstream file at the pinned commit |
| C06 | --evaluate | refused: launch file not readable: ModuleNotFoundError: No module named 'xacro': tests/fixtures/from_launch/prefix/share/ros_gz_sim_demos/launch/joint_states.launch.py | `ros_gz_sim_demos/joint_states.launch.py`: upstream file at the pinned commit |
| C07 | text | converted with warnings (8 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/rgbd_camera_bridge.launch.py`: upstream file at the pinned commit |
| C08 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/imu.launch.py`: upstream file at the pinned commit |
| C09 | text | converted with warnings (3 dropped, 1 skipped, 1 refused) | `ros_gz_sim_demos/navsat_gpsfix.launch.py`: upstream file at the pinned commit |
| C10 | text | converted with warnings (2 dropped, 0 skipped, 1 refused) | `ros_gz_sim_demos/robot_description_publisher.launch.py`: upstream file at the pinned commit |
| C11 | text | converted with warnings (12 dropped, 1 skipped, 0 refused) | `ros_gz_sim_demos/diff_drive.launch.xml`: upstream file at the pinned commit |
| C12 | text | converted with warnings (7 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/camera.launch.xml`: upstream file at the pinned commit |
| C13 | text | converted with warnings (6 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/tf_bridge.launch.xml`: upstream file at the pinned commit |
| C14 | text | converted with warnings (11 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/rgbd_camera_bridge.launch.xml`: upstream file at the pinned commit |
| C15 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'AppendEnvironmentVariable' from 'launch.actions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/actions.py): tests/fixtures/from_launch/prefix/share/turtlebot3_gazebo/launch/turtlebot3_world.launch.py | `turtlebot3_gazebo/turtlebot3_world.launch.py`: upstream file at the pinned commit |
| C16 | --evaluate | refused: launch file not readable: AttributeError: 'LaunchDescription' object has no attribute 'add_action': tests/fixtures/from_launch/prefix/share/turtlebot3_gazebo/launch/spawn_turtlebot3.launch.py | `turtlebot3_gazebo/spawn_turtlebot3.launch.py`: upstream file at the pinned commit |
| C17 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'PythonExpression' from 'launch.substitutions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/substitutions.py): tests/fixtures/from_launch/prefix/share/turtlebot3_gazebo/launch/robot_state_publisher.launch.py | `turtlebot3_gazebo/robot_state_publisher.launch.py`: upstream file at the pinned commit |
| C18 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'AppendEnvironmentVariable' from 'launch.actions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/actions.py): tests/fixtures/from_launch/prefix/share/turtlebot3_gazebo/launch/turtlebot3_dqn_stage1.launch.py | `turtlebot3_gazebo/turtlebot3_dqn_stage1.launch.py`: upstream file at the pinned commit |
| C19 | text | converted with warnings (4 dropped, 0 skipped, 0 refused) | `turtlebot4_gz_bringup/sim.launch.py`: upstream file at the pinned commit |
| C20 | --evaluate | refused: launch file not readable: ModuleNotFoundError: No module named 'irobot_create_common_bringup': tests/fixtures/from_launch/prefix/share/turtlebot4_gz_bringup/launch/turtlebot4_spawn.launch.py | `turtlebot4_gz_bringup/turtlebot4_spawn.launch.py`: upstream file at the pinned commit |
| C21 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'EqualsSubstitution' from 'launch.substitutions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/substitutions.py): tests/fixtures/from_launch/prefix/share/turtlebot4_gz_bringup/launch/ros_gz_bridge.launch.py | `turtlebot4_gz_bringup/ros_gz_bridge.launch.py`: upstream file at the pinned commit |
| C22 | text | converted with warnings (0 dropped, 0 skipped, 1 refused) | `nav2_minimal_tb3_sim/spawn_tb3.launch.py`: upstream file at the pinned commit |
| C23 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'AppendEnvironmentVariable' from 'launch.actions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/actions.py): tests/fixtures/from_launch/prefix/share/nav2_minimal_tb4_sim/launch/simulation.launch.py | `nav2_minimal_tb4_sim/simulation.launch.py`: upstream file at the pinned commit |
| C24 | text | converted with warnings (0 dropped, 0 skipped, 2 refused) | `nav2_minimal_tb4_sim/spawn_tb4.launch.py`: upstream file at the pinned commit |
| C25 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'OnShutdown' from 'launch.event_handlers' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/event_handlers.py): tests/fixtures/from_launch/prefix/share/nav2_bringup/launch/tb3_simulation_launch.py | `nav2_bringup/tb3_simulation_launch.py`: upstream file at the pinned commit |
| C26 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'AppendEnvironmentVariable' from 'launch.actions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/actions.py): tests/fixtures/from_launch/prefix/share/nav2_bringup/launch/unique_multi_tb3_simulation_launch.py | `nav2_bringup/unique_multi_tb3_simulation_launch.py`: upstream file at the pinned commit |
| C27 | --evaluate | refused: launch file not readable: ImportError: cannot import name 'Command' from 'launch.substitutions' (tests/fixtures/launch/stub-prefix/lib/python3.12/site-packages/launch/substitutions.py): tests/fixtures/from_launch/prefix/share/gz_ros2_control_demos/launch/diff_drive_example.launch.py | `gz_ros2_control_demos/diff_drive_example.launch.py`: upstream file at the pinned commit |
| C28 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `gz_ros2_control_demos/cart_example_position.launch.py`: upstream file at the pinned commit |
| C29 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `gz_ros2_control_demos/gripper_mimic_joint_example_position.launch.xml`: upstream file at the pinned commit |
| C30 | --evaluate | refused: launch file not readable: ModuleNotFoundError: No module named 'clearpath_config': tests/fixtures/from_launch/prefix/share/clearpath_gz/launch/gz_sim.launch.py | `clearpath_gz/gz_sim.launch.py`: upstream file at the pinned commit |
| C31 | out of scope | refused: the launch file writes the launch file generated.launch.py before it includes it, and ROSM-2 does not convert such a file: tests/fixtures/from_launch/prefix/share/rosm_fixture_python/launch/writes.launch.py | `rosm_fixture_python/writes.launch.py`: own fixture W1 (shape of C31, BSD-3; out of scope by Q20) |
| C32 | text | converted with warnings (4 dropped, 0 skipped, 1 refused) | `rosm_fixture_circuit/circuit.launch.py`: own fixture (shape of C32, GPL-3.0) |
| C33 | --evaluate | converted with warnings (0 dropped, 0 skipped, 1 refused) | `rosm_fixture_python/car.launch.py`: own fixture (shape of C33, GPL-3.0) |
| C34 | text | converted with warnings (5 dropped, 0 skipped, 0 refused) | `rosm_fixture_bot/sim.launch.py`: own fixture (shape of C34, no licence) |
| C35 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_example_bringup/diff_drive.launch.py`: upstream file at the pinned commit |
| C36 | text | converted with warnings (0 dropped, 0 skipped, 1 refused) | `rosm_fixture_docs/server.launch.xml`: own fixture (shape of C36, CC-BY-4.0) |
| C37 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `rosm_fixture_docs/imu.launch.py`: own fixture (shape of C37, CC-BY-4.0) |
| C38 | text | converted with warnings (1 dropped, 0 skipped, 2 refused) | `rosm_fixture_docs/spawn.launch.xml`: own fixture (shape of C38, CC-BY-4.0) |
| C39 | --evaluate | converted with warnings (4 dropped, 0 skipped, 0 refused) | `fsm_demo/sim.launch.py`: upstream file at the pinned commit |
| C40 | --evaluate | converted with warnings (4 dropped, 0 skipped, 0 refused) | `rosm_fixture_python/lab.launch.py`: own fixture E3 (shape of C40, GPL-3.0); the real file runs in the lab check |
<!-- fixtures:end -->

## RoboStack Jazzy environment

<!-- environment:start -->
| Row | Read | Result | Fixture |
| --- | --- | --- | --- |
| C01 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/camera.launch.py`: upstream file at the pinned commit |
| C02 | text | converted with warnings (8 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/diff_drive.launch.py`: upstream file at the pinned commit |
| C03 | text | converted with warnings (4 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/gpu_lidar_bridge.launch.py`: upstream file at the pinned commit |
| C04 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/image_bridge.launch.py`: upstream file at the pinned commit |
| C05 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/tf_bridge.launch.py`: upstream file at the pinned commit |
| C06 | --evaluate | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/joint_states.launch.py`: upstream file at the pinned commit |
| C07 | text | converted with warnings (8 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/rgbd_camera_bridge.launch.py`: upstream file at the pinned commit |
| C08 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/imu.launch.py`: upstream file at the pinned commit |
| C09 | text | converted with warnings (3 dropped, 1 skipped, 1 refused) | `ros_gz_sim_demos/navsat_gpsfix.launch.py`: upstream file at the pinned commit |
| C10 | text | converted with warnings (2 dropped, 0 skipped, 1 refused) | `ros_gz_sim_demos/robot_description_publisher.launch.py`: upstream file at the pinned commit |
| C11 | text | converted with warnings (12 dropped, 1 skipped, 0 refused) | `ros_gz_sim_demos/diff_drive.launch.xml`: upstream file at the pinned commit |
| C12 | text | converted with warnings (7 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/camera.launch.xml`: upstream file at the pinned commit |
| C13 | text | converted with warnings (6 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/tf_bridge.launch.xml`: upstream file at the pinned commit |
| C14 | text | converted with warnings (11 dropped, 0 skipped, 0 refused) | `ros_gz_sim_demos/rgbd_camera_bridge.launch.xml`: upstream file at the pinned commit |
| C15 | --evaluate | converted with warnings (6 dropped, 0 skipped, 1 refused) | `turtlebot3_gazebo/turtlebot3_world.launch.py`: upstream file at the pinned commit |
| C16 | --evaluate | converted with warnings (0 dropped, 0 skipped, 1 refused) | `turtlebot3_gazebo/spawn_turtlebot3.launch.py`: upstream file at the pinned commit |
| C17 | --evaluate | converted with warnings (0 dropped, 0 skipped, 2 refused) | `turtlebot3_gazebo/robot_state_publisher.launch.py`: upstream file at the pinned commit |
| C18 | --evaluate | converted with warnings (4 dropped, 0 skipped, 1 refused) | `turtlebot3_gazebo/turtlebot3_dqn_stage1.launch.py`: upstream file at the pinned commit |
| C19 | text | converted with warnings (4 dropped, 0 skipped, 0 refused) | `turtlebot4_gz_bringup/sim.launch.py`: upstream file at the pinned commit |
| C20 | --evaluate | converted with warnings (28 dropped, 17 skipped, 2 refused) | `turtlebot4_gz_bringup/turtlebot4_spawn.launch.py`: upstream file at the pinned commit |
| C21 | --evaluate | converted with warnings (11 dropped, 17 skipped, 1 refused) | `turtlebot4_gz_bringup/ros_gz_bridge.launch.py`: upstream file at the pinned commit |
| C22 | text | converted with warnings (0 dropped, 0 skipped, 1 refused) | `nav2_minimal_tb3_sim/spawn_tb3.launch.py`: upstream file at the pinned commit |
| C23 | --evaluate | converted with warnings (9 dropped, 0 skipped, 1 refused) | `nav2_minimal_tb4_sim/simulation.launch.py`: upstream file at the pinned commit |
| C24 | text | converted with warnings (0 dropped, 0 skipped, 2 refused) | `nav2_minimal_tb4_sim/spawn_tb4.launch.py`: upstream file at the pinned commit |
| C25 | --evaluate | converted with warnings (14 dropped, 0 skipped, 0 refused) | `nav2_bringup/tb3_simulation_launch.py`: upstream file at the pinned commit |
| C26 | --evaluate | converted with warnings (41 dropped, 1 skipped, 0 refused) | `nav2_bringup/unique_multi_tb3_simulation_launch.py`: upstream file at the pinned commit |
| C27 | --evaluate | converted with warnings (3 dropped, 0 skipped, 0 refused) | `gz_ros2_control_demos/diff_drive_example.launch.py`: upstream file at the pinned commit |
| C28 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `gz_ros2_control_demos/cart_example_position.launch.py`: upstream file at the pinned commit |
| C29 | text | converted with warnings (3 dropped, 0 skipped, 0 refused) | `gz_ros2_control_demos/gripper_mimic_joint_example_position.launch.xml`: upstream file at the pinned commit |
| C30 | --evaluate | converted with warnings (3 dropped, 0 skipped, 0 refused) | `clearpath_gz/gz_sim.launch.py`: upstream file at the pinned commit |
| C31 | out of scope | refused: the launch file writes the launch file generated.launch.py before it includes it, and ROSM-2 does not convert such a file: tests/fixtures/from_launch/prefix/share/rosm_fixture_python/launch/writes.launch.py | `rosm_fixture_python/writes.launch.py`: own fixture W1 (shape of C31, BSD-3; out of scope by Q20) |
| C32 | text | converted with warnings (4 dropped, 0 skipped, 1 refused) | `rosm_fixture_circuit/circuit.launch.py`: own fixture (shape of C32, GPL-3.0) |
| C33 | --evaluate | converted with warnings (0 dropped, 0 skipped, 1 refused) | `rosm_fixture_python/car.launch.py`: own fixture (shape of C33, GPL-3.0) |
| C34 | text | converted with warnings (5 dropped, 0 skipped, 0 refused) | `rosm_fixture_bot/sim.launch.py`: own fixture (shape of C34, no licence) |
| C35 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `ros_gz_example_bringup/diff_drive.launch.py`: upstream file at the pinned commit |
| C36 | text | converted with warnings (0 dropped, 0 skipped, 1 refused) | `rosm_fixture_docs/server.launch.xml`: own fixture (shape of C36, CC-BY-4.0) |
| C37 | text | converted with warnings (2 dropped, 0 skipped, 0 refused) | `rosm_fixture_docs/imu.launch.py`: own fixture (shape of C37, CC-BY-4.0) |
| C38 | text | converted with warnings (1 dropped, 0 skipped, 2 refused) | `rosm_fixture_docs/spawn.launch.xml`: own fixture (shape of C38, CC-BY-4.0) |
| C39 | --evaluate | converted with warnings (4 dropped, 0 skipped, 0 refused) | `fsm_demo/sim.launch.py`: upstream file at the pinned commit |
| C40 | --evaluate | converted with warnings (4 dropped, 0 skipped, 0 refused) | `rosm_fixture_python/lab.launch.py`: own fixture E3 (shape of C40, GPL-3.0); the real file runs in the lab check |
<!-- environment:end -->
