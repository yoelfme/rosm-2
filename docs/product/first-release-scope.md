# First usable release: accepted scope

Status: **scope accepted on 2026-10-15; full release support remains unverified**. The [second-round acceptance](https://github.com/yoelfme/rosm-2/issues/13#issuecomment-6203882838) completes the breadth choices under [Define generic ROS compatibility coverage and milestone criteria](https://github.com/yoelfme/rosm-2/issues/13), alongside the accepted [foundation direction](compatibility-coverage.md). Bounded native experiments are linked in the [evidence index](../validation/README.md). This is a scope contract, not a dependency lock, complete release-gate specification, or claim of implemented support.

The first usable release targets a general ROS environment with useful package workflows, substantial 3D simulation, and a reproducible external interoperability guarantee. The examples below are evidence fixtures, not an application whitelist. Required native dependencies remain part of the declared package set even while application compatibility starts with Python.

## Ordinary projects and developer tools

In addition to the accepted foundation, include **basic recording/replay and managed-node lifecycle** in the first usable release. Recording/replay makes a run inspectable and repeatable; managed lifecycle lets users configure, activate, deactivate, and clean up nodes through their declared ROS interfaces. Neither capability depends on a course or simulator.

For recording/replay, include topic recording, bag inspection, playback, and playback time for standard and custom types, with **MCAP and SQLite3 assessed separately**. Include the Python recording API used by the selected fixture and the corresponding `ros2 bag` workflows. Message schemas, serialization, timestamps, ordering, and playback clock behavior need acceptance cases; this is not a promise of every rosbag API, storage plugin, compression option, or service/action recording feature.

For managed lifecycle, include state discovery and the normal configure/activate/deactivate/cleanup/shutdown transitions, including rejected transitions and error handling. Include the corresponding `ros2 lifecycle` workflows and visible state in GPUI. Distinguish a managed node's lifecycle from starting or terminating its operating-system process.

Existing packages and source-level caveats are listed below; new diagnostic probes supplement their normal workflows rather than replacing them.

| Selected evidence fixture | Capability evidence | Source and dependency boundary |
|---|---|---|
| `demo_nodes_py` | Packaged Python publisher/subscriber, service client/server, parameter callbacks, QoS variants, and installed resources without a simulator. | [Entrypoints](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/demo_nodes_py/setup.py). Its asynchronous parameter-client example additionally expects the C++ `demo_nodes_cpp parameter_blackboard`; use the Python callback node separately when assessing Python-only application code. |
| `action_tutorials_py` and `action_tutorials_interfaces` | Existing action client/server plus generated interfaces. | [Python package](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/action_tutorials/action_tutorials_py/package.xml), [interface package](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/action_tutorials/action_tutorials_interfaces/package.xml). Interface generation uses `ament_cmake` and ROSIDL; copying Python classes alone is insufficient. |
| `examples_rclpy_minimal_action_client` and `examples_rclpy_minimal_action_server` | Existing cancel client and selected single-goal, queued, or deferred action-server behavior. | [Client entrypoints](https://github.com/ros2/examples/blob/07008852303f2a35a91c65d78046b274a35477ea/rclpy/actions/minimal_action_client/setup.py), [server entrypoints](https://github.com/ros2/examples/blob/07008852303f2a35a91c65d78046b274a35477ea/rclpy/actions/minimal_action_server/setup.py). Select and record each exercised entrypoint. |
| `examples_tf2_py` | Static/dynamic transforms, blocking/asynchronous lookup, frame inspection, and launch without a simulator. | [README](https://github.com/ros2/geometry2/blob/f702874b1c8535d6a038230ab2cda0ba5d521ebd/examples_tf2_py/README.md). `tf2_ros_py` reaches native `tf2_py`/`tf2`; this existing package does not depend on `turtlesim`. |
| Tutorial-authored custom-interface workspace | Newly generated message, service, and action definitions consumed across packages. | [Custom message/service recipe](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials/Beginner-Client-Libraries/Custom-ROS2-Interfaces.rst), [custom action recipe](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials/Intermediate/Creating-an-Action.rst). These packages are assembled from documented recipes, not an already published single fixture package. |
| `rosbag2_examples_py` and the Python recording tutorial | Python recording, generated data, and playback through the declared CLI workflow. | [Package recorder](https://github.com/ros2/rosbag2/blob/12b5e8ba4eb5665501a16f0d9e050552a1149f56/rosbag2_examples/rosbag2_examples_py/rosbag2_examples_py/simple_bag_recorder.py) uses SQLite3; [pinned tutorial](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials/Advanced/Recording-A-Bag-From-Your-Own-Node-Py.rst) uses MCAP. Report the two fixtures/formats separately and include native storage/transport dependencies. |
| `lifecycle_py lifecycle_talker` | Python managed-node transitions and lifecycle publishing. | [Python source](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/lifecycle_py/lifecycle_py/talker.py). Its [README](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/lifecycle_py/README.rst) retains C++ listener/client helpers; its [bundled launcher](https://github.com/ros2/demos/blob/37e25e0dece32f972b3cc8677b6aab3e891a9365/lifecycle_py/launch/lifecycle_demo_launch.py) actually selects the C++ talker as well. A changed launcher is an adaptation, not unchanged Python workflow evidence. |
| Generic integration probes | Namespaced multi-package launch, YAML configuration, resource lookup, overlays, custom nested types, clocks, failures, and independent peers. | New ROSM-2 test infrastructure assembled around selected upstream nodes. Its results cannot be counted as unchanged upstream tutorial passes. |

The inspected upstream commits are documentary source pins, **not a tested mutually compatible installation lock**. The selected implementation must account for the claimed Python APIs, generated type support, TF, bag storage, and required helpers. Reusing upstream `rclpy` includes its native dependency closure; a replacement must demonstrate the same claimed compatibility contracts. The accepted [runtime architecture](runtime-architecture.md) selects native reuse in isolated workers; this scope document remains the capability contract. Exact entrypoints and launcher adaptations belong in each fixture's acceptance record.

### Initial Python-priority tutorial review set

Use the pinned [113-exercise inventory](compatibility-coverage.md#accepted-tutorial-accounting). The following **24-page Python-priority review set** includes the accepted recording scope. This is a concrete selection for mapping tasks and variants, not a promise that all 24 pages pass in the first release or a replacement for the full-catalog denominator.

| Group | Selected inventory pages | Count |
|---|---|---:|
| Workspace/build/interfaces | Using colcon; Creating a workspace; Creating a package; Creating custom msg and srv files; Managing Dependencies with rosdep; Creating an action | 6 |
| Basic Python programs | Python publisher/subscriber; Python service/client; Python parameters in a class | 3 |
| Actions and parameter events | Python action server/client; Monitoring parameter changes (Python) | 2 |
| Launch | Creating a launch file; Integrating launch files into packages; Substitutions; Event handlers; Managing large projects | 5 |
| Python TF2 | Static broadcaster; Broadcaster; Listener; Adding a frame | 4 |
| Tests | Basic Python tests; Integration tests with `launch_testing` | 2 |
| Robot descriptions | Using URDF with `robot_state_publisher` (Python) | 1 |
| Recording | Recording a bag from a node (Python) | 1 |

These are Python-priority pages, not Python-only dependency trees. Selected workspace/build pages use C++ examples or `turtlesim`; launch and TF tutorials can use `turtlesim`, `rqt_graph`, or RViz; the Python URDF page uses native `robot_state_publisher` and RViz. The parameter-monitoring page uses the C++ parameter blackboard. Any replacement or omitted task is disclosed in that page's result. Passing the simulator-free `examples_tf2_py` package does not establish a full pass of a `turtlesim`-based TF tutorial.

Retain the `rqt_bag` plugin tutorial in the full catalog but outside this initial review set: a GPUI bag viewer does not demonstrate the Qt/rqt plugin API. Keep the ten Beginner CLI pages as a separate command-workflow review group; assess their original dependencies and any adaptations too. Before calculating a subset pass percentage, freeze its exact page membership and per-page task/variant policy. No native passes are established by selecting a review set.

### Subsequent coverage

Keep full Nav2, MoveIt, and `ros2_control` package-stack compatibility, arbitrary local C++ application builds, direct hardware-driver installation, and advanced profiling/tracing outside the first blanket release claim. They remain in the broader product roadmap and require their own dependency and behavior evidence. This does not exclude communication with an external C++ node or network-connected robot using the declared supported interfaces, and it does not defer native dependencies required by a selected foundation package. Simulation plugin coverage and distributed security/network scope are decided in their respective sections below.

Advanced launch features beyond the specified foundation, additional bag features, and additional language APIs receive separately named support when tested. Software for one listed advanced stack may happen to work; that is not yet a claim that the whole stack is supported.

## Three simulation profiles

Include all three profile families in the first usable release. Test materially different configurations so loading is demonstrably driven by robot/world descriptions rather than one bundled robot.

| Profile | Accepted first-release scope | Evidence that prevents a fixture-specific implementation |
|---|---|---|
| Configurable wheeled robot | Articulated wheels, gravity, mass/inertia, contact/friction, commands, odometry, joint state, planar and multi-layer lidar with declared point-cloud output, IMU, and contact observations. | Change geometry, sensor pose/rate, and collision configuration; test more than one mobile configuration. TurtleBot3 may be one case. Compare simulated rigid-body dynamics and sensor outputs against each declared reference. |
| Jointed mechanism | Fixed, revolute, and prismatic joints; limits; actuation and state feedback; declared damping/friction; gravity and contact with independent moving bodies. | A small arm or slider/pendulum assembly with independently measurable joint motion and loads. This tests articulation without implying full MoveIt or `ros2_control` compatibility. |
| RGB/depth perception scene | RGB and depth images, camera calibration metadata, optical frames, clipping/range, occlusion, update timing, declared noise, and depth-derived point clouds. | Known geometry at several distances, a moving occluder, and changed pose/resolution. Validate sensor messages independently of what the GPUI viewport displays. |

All profiles need owned interactive 3D, selection and inspection, pause/resume/reset, coherent clocks and frames, resource resolution, and clear diagnostics. Preserve the declared physical and sensor settings: disabling noise, replacing wheel dynamics with kinematic movement, or lowering sensor resolution changes the tested profile and must be disclosed.

Include **URDF robot descriptions, Xacro preprocessing, and declared SDFormat world/model support**. State supported versions/features and asset formats, and test custom configurations that use them. Loading geometry alone does not establish support for the file's dynamics, controllers, sensors, or executable plugins. Validate the named systems needed by the selected profiles; do not promise arbitrary third-party or Gazebo GUI plugin compatibility.

Gazebo distinguishes URDF robot descriptions from SDF worlds/models, describes dynamically loaded world systems, and treats sensor systems separately from physics. Its depth camera uses a rendering scene to generate sensor data; displaying a scene in GPUI is therefore separate evidence from producing correct camera output. These facts motivate the profiles, not a simulator implementation choice. [URDF loading](https://gazebosim.org/docs/harmonic/spawn_urdf/), [world systems](https://gazebosim.org/docs/harmonic/sdf_worlds/), [sensors](https://gazebosim.org/docs/harmonic/sensors/), [depth camera](https://gazebosim.org/api/sensors/8/classgz_1_1sensors_1_1DepthCameraSensor.html).

The accepted [release-gate contract](release-gates.md) defines fixture geometry, engine/configuration targets, resolutions, rates, scene complexity and simultaneous robot workload. Serialized assets, effective engine fields and numerical tolerances are frozen through its required construction/calibration process before candidate validation. Stereo or specialized lens models, force/torque sensors, deformables, fluids, arbitrary terrain, and other unlisted features require explicit later coverage rather than inheriting support from the phrase "Gazebo-equivalent." The [pinned simulator research](https://github.com/yoelfme/rosm-2/blob/00581535821a3fa61aa5b7bbc64357a7f9c80790/docs/research/simulation-gpui.md) identifies native integration risks; its older planar simulation and top-view options are superseded by the accepted integrated 3D and physics/sensor fidelity requirements.

## Initial interoperability guarantee

Require both topologies below, with reproducible positive and negative cases. Select **Ubuntu 24.04 ROS 2 Jazzy with Fast DDS (`rmw_fastrtps_cpp`)** as the initial independent upstream peer profile. Pin its package versions and host configuration before testing. This selects a reference peer, not ROSM-2's middleware implementation.

| Topology | Expected evidence | Claim boundary |
|---|---|---|
| Independent native processes on the Mac | Nodes started separately, including outside ROSM-2's process tree, discover and exchange the supported interactions. | Multiprocess compatibility; candidate-to-candidate tests do not establish upstream interoperability. |
| Native Mac processes and a separate Linux Jazzy host on one LAN | Upstream C++ peers and native Python nodes exchange topics, service calls, and action interactions, reversing client/server and publisher/subscriber roles. | Compatibility with the recorded peer, interfaces, network, and QoS. It does not prove local C++ package execution. |

The Linux peer is a testing reference, not a normal runtime requirement for ROSM-2. A Docker Desktop bridge/NAT test can be supplementary evidence but does not replace the declared separate-host LAN test.

| Case family | Required observations within the accepted guarantee |
|---|---|
| Types and communication | Standard and independently generated custom messages/services/actions; complete fields including nested values and arrays; both directions; correctly correlated responses and action outcomes. |
| Graph and process recovery | Different startup order, discovery, clean stop, abrupt exit, and restart; disappearance/reappearance and unfinished operations remain visible. |
| Actions and parameters | Goal feedback/result/cancellation and rejected/aborted goals; external parameter inspection/updates/events; rejected atomic updates leave parameters unchanged. |
| QoS | Reliable and best-effort compatible cases, expected incompatible cases, transient-local and volatile late joining, and declared keep-last/depth behavior. |
| Names and domains | Namespaces/remapping isolate two copies of a project; same-domain positive control and different-domain isolation. |
| Discovery | Same-host local discovery and LAN subnet multicast; verify localhost-restricted behavior with static peers unset. Record actual interfaces and discovery settings. |

Fast DDS is Jazzy's documented default; cross-vendor behavior is not universally guaranteed. A different candidate backend therefore needs an explicit cross-implementation result against this peer. Discovery scope and static peers interact, so a single setting is insufficient evidence of isolation. [Jazzy middleware](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Intermediate/About-Different-Middleware-Vendors.rst), [QoS](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst), [discovery controls](https://github.com/ros2/ros2_documentation/blob/94ba6a7de7b4cfefbd247cd9847b6aa18876071a/source/Tutorials/Advanced/Improved-Dynamic-Discovery.rst).

Treat additional Cyclone DDS peer coverage, static-peer and multicast-restricted networks, VPN/routed networks, IPv6/multiple interfaces, disruption and high-load stress, additional QoS policies, security-enabled setups, and other ROS distributions as separately tested expansions. Ordinary selected sensor payloads/rates still need to work in the initial guarantee; deferring stress tests cannot excuse a foundation workload failure. Support for multiple upstream peer middleware profiles does not imply that users can switch ROSM-2's own middleware; the accepted architecture initially fixes native Fast DDS and defers internal backend switching.

## Accepted contracts and remaining implementation evidence

This coverage decision selects capability breadth, representative fixture families, and the support boundaries above. The accepted [runtime contract](runtime-architecture.md) selects implementation and dependency boundaries; [release gates](release-gates.md) specify configurations and measurable acceptance procedures; the [native feasibility decision](https://github.com/yoelfme/rosm-2/issues/12) accepts the bounded local experiments for architecture selection. Independent LAN and the full release contracts remain implementation gates. They cannot silently reduce the accepted coverage if a candidate fails.

Both decision rounds are accepted; these breadth choices do not need reconfirmation. The detailed contracts now select API/command variants, workload dimensions and performance budgets. Final dependency locks, serialized fixture assets and calibrated metric registrations remain explicitly sequenced engineering acceptance work under those contracts. The [specification](../../SPEC.md) preserves this accepted scope, and the [roadmap](../../ROADMAP.md) orders implementation and subsequent coverage for final handoff review. A feasibility failure requires a reviewed alternative or scope change, not an unrecorded reduction in fidelity.
