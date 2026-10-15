# Python tutorial and TurtleBot3 lab requirements

Research date: 2026-10-14. Decision ticket: **Establish the Python tutorial and TurtleBot3 lab requirements**. Scope: documentary investigation; no ROS installation, builds, student solution, simulator execution, or performance measurements.

## Recommendation

Use the supplied FSM package as the first **course scenario**, with three separately reported compatibility layers: student Python code, command/package/launch workflow, and simulator/model/assets. The student-node contract is small; the supplied launch contract is substantially larger. Passing a Rust simulation with the Python node would not establish that the original launch file, Gazebo plugins, package tooling, or broader ROS 2 tutorials work.

Adopt the inventory below as a **proposed baseline**, not a claim of compatibility: the pinned Jazzy tutorial table of contents reaches 114 leaf pages, including an introductory learning-path page. After excluding only that duplicate orientation page, the proposed all-tutorial denominator is **113 pages**. A majority would require at least **57 full-page passes**. Python-priority coverage needs its own explicitly enumerated denominator; it must not be substituted for this all-tutorial figure. All 114 pages remain **unmapped and untested** against ROSM-2 today.

## Evidence and provenance

| Evidence | Pinned source / result |
|---|---|
| Course snapshot | [`Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`](https://github.com/Invimann/robotica-PIA/tree/2f01664321ba9a90516ee93c12f6a9afd1acead8). Inspected the full recursive Git tree, node, README, launch, setup files, manifest, and all three SDF worlds. |
| Jazzy documentation snapshot | [`ros2/ros2_documentation@0ea463a2b27865c93acc928eccd2276e47c9f71c`](https://github.com/ros2/ros2_documentation/tree/0ea463a2b27865c93acc928eccd2276e47c9f71c), branch `jazzy`, commit dated 2026-10-09. Fetched all tutorial `.rst` files and `First-Steps.rst`; traversed explicit `toctree` entries. |
| Documentation access | The rendered ROS site returned an Anubis access-denied page. Official GitHub source was accessible. Context7 resolution selected `/ros2/ros2_documentation` (high source reputation); its documentation answer cited **rolling**, so it was used for orientation only, not as Jazzy-specific proof. |
| Verified here | Repository contents, source declarations, asset geometry, and the enumerated source documentation graph. |
| Inferred / proposed | Minimal compatibility surface, acceptance checks, category tags, and coverage denominator. These are research recommendations, pending scope decisions. |
| Not verified | Whether the instructor's current container runs; installed TB3 model revision; real topics/QoS/frame names; native macOS feasibility; actual robot trajectories; simulator speed; ROSM-2 compatibility. |

The pinned course repository contains **only `fsm_demo/`**. Its README instructs students to follow a root README and a Docker Compose environment, but neither root README nor Compose/Dockerfile is present in that snapshot. Thus the exact base image, ROS package versions, GPU configuration, and installed dependencies cannot be reconstructed from this repository alone. [Repository tree](https://api.github.com/repos/Invimann/robotica-PIA/git/trees/2f01664321ba9a90516ee93c12f6a9afd1acead8?recursive=1), [course README](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/README.md)

## What the course actually supplies

The exercise is an **incomplete scaffold**. Students must create the publisher and subscription, calculate the forward-sector minimum, and implement all three FSM states. As supplied, `self._cmd_pub` and `self._scan_sub` are `...`; the state branches contain `pass`. Source inspection therefore cannot support “the unchanged node autonomously controls the robot.” A correct platform must preserve the student's work, distinguish unfinished code from infrastructure errors, and use a separately authorized instructor reference or a purpose-built infrastructure probe for platform acceptance. No student TODO was completed during this research. [Node source](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/fsm_demo/fsm_demo_node.py)

The stated behavior is `FORWARD → BACK → LEFT → FORWARD`, triggered by an obstacle in a forward lidar sector, then two-second state durations. Constants are forward `0.15 m/s`, reverse magnitude `0.10 m/s`, turn `0.50 rad/s`, and threshold `0.50 m`; these are intentionally adjustable. The timer period is `0.1 s`. The scaffold uses node time for durations and waits for a first scan before acting. These are course requirements, not verified physical results. [Node source](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/fsm_demo/fsm_demo_node.py)

## Required surfaces and optional behaviors

“Core” below means necessary for the student's stated learning exercise. “Workflow” means necessary if **the supplied commands and launch file** must work unchanged. Optional features can still be mandatory for that stronger workflow claim.

| Surface | Required contract / source observation | Scope |
|---|---|---|
| Python lifecycle | `rclpy.init(args=...)`, `Node`, `rclpy.spin`, `destroy_node`, `shutdown`; logger `.info`; callbacks, `KeyboardInterrupt`, final cleanup. Python source uses `LaserScan | None` annotations. | Core |
| Publisher/subscription API | `create_publisher`, `create_subscription`, publisher `.publish`, subscription callback delivery. Signatures and QoS are left for students to choose in TODOs. | Core |
| Messages | `geometry_msgs.msg.Twist` construction with `linear.x` and `angular.z`; `sensor_msgs.msg.LaserScan`, including `ranges`, `range_min`, `range_max`. Preserve full standard message types for a ROS-compatible claim, not just fields touched by this node. | Core; full-type requirement is a compatibility recommendation |
| Scan semantics | Exercise assumes 360 rays, index 0 forward, indices 0–30 and 330–359 covering the forward sector, finite distances in metres, `inf`/`nan` possible, approximate bounds 0.12–3.50 m. These are **course assumptions**, not independently verified TB3 model facts. | Core |
| Timer and clock | `create_timer(0.1, callback)`, `get_clock().now()`, time subtraction and `.nanoseconds`; CLI parameter `use_sim_time:=true`; coherent `/clock`. Two seconds must mean simulation time. | Core |
| Topics | `/scan` incoming; `/cmd_vel` outgoing; `/clock` for the requested simulated time. Twist positive x is forward; positive z rotation is counterclockwise as the lab describes. | Core |
| QoS | No explicit bridge QoS configuration and no finished subscriber QoS exist in the course source. Determine actual offered/requested QoS before treating missing callbacks as an executor defect. | Core acceptance prerequisite |
| Packaging | `ament_python`, ament resource marker, package share data, `setup.py`, `setup.cfg`, console entry point `fsm_demo_node = fsm_demo.fsm_demo_node:main`; package resources under `share/fsm_demo/{launch,worlds}` and executable under `lib/fsm_demo`. | Workflow |
| CLI / environment | `colcon build --packages-select fsm_demo`, workspace setup sourcing, `ros2 run fsm_demo fsm_demo_node --ros-args -p use_sim_time:=true`, `ros2 launch fsm_demo sim.launch.py [world:=...]`. | Workflow |
| Python launch API | `LaunchDescription`; `DeclareLaunchArgument`, `IncludeLaunchDescription`, `OpaqueFunction`, `SetEnvironmentVariable`, `TimerAction`; `PythonLaunchDescriptionSource`; `LaunchConfiguration.perform`; `launch_ros.actions.Node`; ament package lookup. | Workflow |
| Gazebo launch / spawn | Include `ros_gz_sim/launch/gz_sim.launch.py`; `gz_args=-r <world>`; `on_exit_shutdown=true`; run `ros_gz_sim create` after 3 seconds using TB3 SDF at `(0,0,0.01)` and yaw 0. | Workflow |
| Model assets | `turtlebot3_gazebo/models/turtlebot3_burger/model.sdf`, `turtlebot3_description/urdf/turtlebot3_burger.urdf`; `TURTLEBOT3_MODEL=burger`; `GZ_SIM_RESOURCE_PATH` set to the model directory. Exact installed model version is unpinned. | Core geometry/sensing; exact paths and formats are workflow |
| World plugins | All worlds request Gazebo Physics, UserCommands, SceneBroadcaster, and Sensors systems, with `ogre2` rendering. Native execution of the original SDF involves these plugins; a replacement simulator needs an explicitly scoped adapter and fidelity decision. | Workflow; behavioral equivalents needed for core |
| Bridge | `ros_gz_bridge parameter_bridge`: ROS→Gazebo `/cmd_vel`; Gazebo→ROS `/scan`, `/clock`, `/odom`, `/tf`, with the exact message mappings below. | Workflow; first three are core |
| Odometry and transforms | `/odom` and `/tf` are called debugging extras in launch comments; `robot_state_publisher` still starts unconditionally with the URDF and `use_sim_time=True`. | Optional to FSM; required to reproduce supplied launch |
| Debugging | `ros2 pkg list`, `topic list`, `topic echo /cmd_vel`, `/scan --once`, `/rosout`, `/odom --once`; visible node logs. | Course workflow/debug support |
| RViz, navigation and hardware | Launch does not start RViz; node imports no Nav2, SLAM, action/service client, TF library, or hardware driver. | Not prerequisites for this lab; later tutorials can require them |

These surfaces come from the [node](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/fsm_demo/fsm_demo_node.py), [launch](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py), [setup.py](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/setup.py), [setup.cfg](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/setup.cfg), and [manifest](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/package.xml). Official Jazzy documentation confirms that differing QoS policies can prevent message delivery and distinguishes sensor-data best-effort settings from ordinary reliable defaults; it does not establish what this unpinned bridge will offer. [Jazzy QoS source](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst)

| ROS topic | ROS type | Gazebo type | Direction in launch |
|---|---|---|---|
| `/clock` | `rosgraph_msgs/msg/Clock` | `gz.msgs.Clock` | Gazebo → ROS |
| `/cmd_vel` | `geometry_msgs/msg/Twist` | `gz.msgs.Twist` | ROS → Gazebo |
| `/scan` | `sensor_msgs/msg/LaserScan` | `gz.msgs.LaserScan` | Gazebo → ROS |
| `/odom` | `nav_msgs/msg/Odometry` | `gz.msgs.Odometry` | Gazebo → ROS |
| `/tf` | `tf2_msgs/msg/TFMessage` | `gz.msgs.Pose_V` | Gazebo → ROS |

The manifest declares `rclpy`, `geometry_msgs`, `sensor_msgs`, `ros_gz_sim`, `ros_gz_bridge`, `turtlebot3_gazebo`, and `robot_state_publisher`. It omits several directly used dependencies, including `turtlebot3_description`, `ament_index_python`, `launch`, and `launch_ros`. Installation may currently rely on transitive dependencies or the missing base image. `setup.py` declares version `0.0.1` while `package.xml` declares `0.0.0`; neither is evidence of a validated release. Included tests are copyright/lint/docstring checks, not simulator integration tests. [Manifest](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/package.xml), [setup](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/setup.py), [test directory](https://github.com/Invimann/robotica-PIA/tree/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/test)

## World and simulator assumptions

All worlds use SDF 1.9, the same 100×100 m ground plane, directional light, scene colors/shadows, and four Gazebo systems. All obstacles are static with matching collision and visual box geometry. No explicit physics timestep, solver settings, sensor rate, random seed, or lidar sensor definition appears in these worlds; the latter comes from the external TB3 model. [Empty world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/empty.sdf), [obstacle world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/obstacles.sdf), [corridor world](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/worlds/corridor.sdf)

| World | Authoritative geometry | Intended observation |
|---|---|---|
| `empty` | Ground only, no added obstacles. | Spawn, scan production, forward motion. |
| `obstacles` (default) | Five 0.5 m cubes at XY `(1.5,0)`, `(-1.5,1.2)`, `(1,2)`, `(2.5,-1.5)`, `(0.5,-2)`; centers z=0.25. | First forward obstacle and repeated FSM reactions. |
| `corridor` | Inner bounds x=-1 to 5, y=-1.5 to 1.5; walls 0.1 m thick and 0.5 m high; east/west centers x=5.05/-1.05, north/south centers y=1.55/-1.55. | Repeated reactions inside an enclosed 6×3 m arena. |

Do not promote comments to exact trajectory requirements. In particular, `TURN_SPEED × TURN_DURATION = 1 rad` (about 57°), so the corridor comment's east→north→west→south wall sequence is not a guaranteed 90° turn sequence. The launch comment suggesting a full `map→odom→base_footprint` chain also needs verification against the actual URDF and publishers; no localization node is launched. The README's `grep -i ranges | head -1` command is not a numerical assertion that a scan has 360 samples. [Node](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/fsm_demo/fsm_demo_node.py), [launch](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/launch/sim.launch.py), [README](https://github.com/Invimann/robotica-PIA/blob/2f01664321ba9a90516ee93c12f6a9afd1acead8/fsm_demo/README.md)

## Proposed lab acceptance checklist

These are future validation gates, not completed tests. Keep evidence for each gate and record whether student code, launch, assets, or commands were adapted.

- **Baseline provenance:** obtain the instructor's actual Docker/environment configuration and installed TB3/Gazebo/bridge revisions; capture working topic names/types/QoS, frames, scan metadata, and runtime logs in that reference environment.
- **Scaffold handling:** importing and starting the unfinished exercise reports its real state without inventing motion or concealing TODO failures. Do not count a missing implementation as a platform defect. Source inspection predicts cleanup can fail at `.publish` while `_cmd_pub` remains `...`; verify rather than silently fixing the exercise.
- **Python contract:** a separately authorized reference or infrastructure probe can create/destroy the required entities, exchange typed messages across processes, log, receive callbacks, and shut down. Do not put the solution into the student package.
- **Sensing:** each world produces the agreed scan layout, angle/range metadata, finite distances, and no-hit values; compare geometry-derived expectations and the reference rather than only counting samples.
- **Motion and timing:** forward/reverse/left signs and units match; the timer and time arithmetic use simulation time; two-second durations remain two simulated seconds when real-time factor changes. Pause/resume and reset behavior need explicit policy and tests, especially backwards clock jumps.
- **World fidelity:** same spawn pose and obstacle/collision geometry in all three worlds; choose and document acceptable differences in physics, rendering, mesh detail, lidar noise, and contact behavior before comparing trajectories.
- **Workflow fidelity:** if selected, build/overlay discovery, all original launch imports/actions, resource paths, bridge mappings, CLI commands, separate terminals, spawn readiness, and shutdown behavior work from a clean environment. Replacing the 3-second startup assumption requires an explicit adaptation record.
- **Course observability:** inspect live `/scan`, `/cmd_vel`, `/clock` and node logs; optionally `/odom` and `/tf`. Confirm termination behavior with a completed publisher; a final zero command is intended by the source but delivery is untested.
- **Performance:** compare the same pinned scenario, machine, sensor rates, and fidelity settings against the user's present setup. Measure startup-to-first-scan, real-time factor, frame time, command-to-motion latency, CPU and memory. Rust/GPUI alone provides no measured improvement.

## Proposed tutorial denominator and status model

The pinned [`Tutorials.rst`](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials.rst) points at six tutorial families plus [`First-Steps.rst`](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/First-Steps.rst). Recursively following only explicit local `toctree` entries yields **131 unique pages: 17 containers and 114 leaves**. The learning-path leaf repeats links to other tutorials; exclude it from an exercise denominator, but retain it in the inventory and disclose the exclusion.

| Family | Leaf pages | Proposed exercise-denominator pages |
|---|---:|---:|
| First steps learning path | 1 | 0 |
| Beginner CLI tools | 10 | 10 |
| Beginner client libraries | 13 | 13 |
| Intermediate | 46 | 46 |
| Advanced | 30 | 30 |
| Demos | 10 | 10 |
| Miscellaneous | 4 | 4 |
| **Total** | **114** | **113** |

Counting a page is a reproducible bookkeeping unit, not equal implementation effort. Pages may contain Python/C++ or OS tabs, several examples, external prerequisites, or mostly conceptual material. A page-level **full pass** should require all selected in-page tasks and explicitly state which language/OS variants the policy includes. Before making an unqualified “majority of tutorials” claim, agree whether all variants must pass; otherwise report **variant-qualified coverage**. A Python-only pass on a mixed Python/C++ page is a partial result under an all-variants policy. Non-macOS tutorials remain visible as non-applicable/unsupported in the all-tutorial ledger; removing them creates a separately named filtered denominator.

Recommended fields per page: pinned source path; category tags; variants; dependencies; proposed milestone; acceptance cases; fidelity (`unchanged`, `adapted`, `educational equivalent`); status; evidence link/date/host/version. Statuses: `unmapped`, `specified`, `not tested`, `pass unchanged`, `pass adapted`, `partial`, `blocked`, `unsupported`, `excluded from named subset`. An exclusion requires a reason; it never becomes a pass or silently changes the baseline. **This report assigns categories only; every inventory row is unmapped/untested.**

The table below uses overlapping planning tags: **PY** Python-authored exercise/variant; **CLI** command-oriented workflow (often runs native dependencies); **CPP** C++-specific exercise/variant; **BUILD** packaging, dependencies or test tooling; **VIS** visualization/UI; **SIM** simulator integration; **SYS** middleware, deployment, OS or other system concerns; **ORIENT** orientation. Tags are prioritization aids from page paths/content, not claims that a PY page has no C++ dependencies. In particular, Python-authored launch files can start C++ nodes, and the Python `rqt_bag` plugin tutorial still requires its GUI/plugin ecosystem.

External links under the Demos section (MoveIt, ROS 1 bridge, TurtleBot3 community tutorials) and the root examples repository are **not recursively counted**. Neither are How-To Guides, Concepts, API reference, tutorial inline links, redirects, or full external simulator manuals. The Gazebo leaf itself primarily checks installation and points to Gazebo's own tutorials; passing it does not mean all Gazebo tutorials pass. The first FSM course lab is an additional scenario outside this official 113-page denominator. [Demos index](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials/Demos.rst), [Gazebo leaf](https://github.com/ros2/ros2_documentation/blob/0ea463a2b27865c93acc928eccd2276e47c9f71c/source/Tutorials/Advanced/Simulators/Gazebo/Gazebo.rst)

## Questions now precise enough for decision tickets

1. Must the first milestone run **the original `sim.launch.py`, `ros2`/`colcon` commands and SDF/plugin assets**, or may it use a ROSM launcher/simulator adapter while preserving student Python? State allowed changes separately for each layer.
2. Who supplies a known-working reference environment and completed instructor reference (or authorizes a non-solution probe), given the missing root environment files and deliberate TODOs?
3. What simulation fidelity is required: equivalent planar obstacle avoidance, preserved geometry/scans, or Gazebo/TB3 physics and asset fidelity? Which differences may be visible to students?
4. Does the first acceptance require ROS wire interoperability with ordinary Jazzy processes, or only the Python API contract inside the application? This affects the meaning of CLI, QoS, generated message and process compatibility.
5. For the long-term coverage claim, approve the 113-page baseline and the rule for mixed-language/OS variants; then enumerate the Python-priority subset without describing it as a majority of the whole catalog.

## Reproducing the inventory

Use the official repository at the pinned revision below. No ROS packages are needed. The script follows table-of-contents structure rather than guessing from all `.rst` filenames. On this snapshot there are no external `toctree` entries, no glob entries in the traversed graph, and no missing targets. Ordinary cross-links and `redirect-from` aliases are intentionally ignored.

```bash
git clone --branch jazzy https://github.com/ros2/ros2_documentation.git ros2-docs-inventory
git -C ros2-docs-inventory checkout --detach 0ea463a2b27865c93acc928eccd2276e47c9f71c
cd ros2-docs-inventory
python3 - <<'PY'
from pathlib import Path
import re
from collections import Counter
root = Path('source').resolve()
seen, leaves, indexes = set(), [], []
def children(path):
    lines, out, i = path.read_text().splitlines(), [], 0
    while i < len(lines):
        if lines[i].startswith('.. toctree::'):
            i += 1
            while i < len(lines) and (not lines[i].strip() or lines[i].startswith(' ')):
                item = lines[i].strip()
                i += 1
                if not item or item.startswith(':'):
                    continue
                item = re.sub(r'^.*<([^>]+)>$', r'\1', item)
                if '://' in item:
                    continue
                out.append(((root if item.startswith('/') else path.parent)
                            / item.lstrip('/')).with_suffix('.rst').resolve())
            continue
        i += 1
    return out
def visit(path):
    if path in seen:
        return
    seen.add(path)
    targets = children(path)
    (indexes if targets else leaves).append(path)
    for target in targets:
        visit(target)
visit(root / 'Tutorials.rst')
for path in leaves:
    rel = path.relative_to(root)
    print(f'https://docs.ros.org/en/jazzy/{rel.with_suffix(".html")}')
print('pages', len(seen), 'containers', len(indexes), 'leaves', len(leaves))
print(Counter(p.relative_to(root).parts[1] if len(p.relative_to(root).parts) > 1
              else 'First Steps' for p in leaves))
PY
```

## Complete leaf inventory

Every link is the canonical Jazzy leaf URL; the reproducible source revision above fixes its contents for this report. Labels are source page titles; all rows are unmapped/untested. The first row alone is proposed for exclusion from the 113-page exercise denominator.


### First steps

| Leaf | Planning tags |
|---|---|
| [First steps with ROS - learning path](https://docs.ros.org/en/jazzy/First-Steps.html) | ORIENT |

### Beginner-CLI-Tools

| Leaf | Planning tags |
|---|---|
| [Configuring environment](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Configuring-ROS2-Environment.html) | CLI |
| [Using ``turtlesim``, ``ros2``, and ``rqt``](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Introducing-Turtlesim/Introducing-Turtlesim.html) | CLI, VIS |
| [Understanding nodes](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Understanding-ROS2-Nodes/Understanding-ROS2-Nodes.html) | CLI |
| [Understanding topics](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Understanding-ROS2-Topics/Understanding-ROS2-Topics.html) | CLI |
| [Understanding services](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Understanding-ROS2-Services/Understanding-ROS2-Services.html) | CLI |
| [Understanding parameters](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Understanding-ROS2-Parameters/Understanding-ROS2-Parameters.html) | CLI |
| [Understanding actions](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Understanding-ROS2-Actions/Understanding-ROS2-Actions.html) | CLI |
| [Using ``rqt_console`` to view logs](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Using-Rqt-Console/Using-Rqt-Console.html) | CLI, VIS |
| [Launching nodes](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Launching-Multiple-Nodes/Launching-Multiple-Nodes.html) | CLI |
| [Recording and playing back data](https://docs.ros.org/en/jazzy/Tutorials/Beginner-CLI-Tools/Recording-And-Playing-Back-Data/Recording-And-Playing-Back-Data.html) | CLI |

### Beginner-Client-Libraries

| Leaf | Planning tags |
|---|---|
| [Using ``colcon`` to build packages](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Colcon-Tutorial.html) | CLI, BUILD |
| [Creating a workspace](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Creating-A-Workspace/Creating-A-Workspace.html) | CLI, BUILD |
| [Creating a package](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Creating-Your-First-ROS2-Package.html) | CLI, BUILD |
| [Writing a simple publisher and subscriber (C++)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Writing-A-Simple-Cpp-Publisher-And-Subscriber.html) | CLI, BUILD, CPP |
| [Writing a simple publisher and subscriber (Python)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Writing-A-Simple-Py-Publisher-And-Subscriber.html) | CLI, BUILD, PY |
| [Writing a simple service and client (C++)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Writing-A-Simple-Cpp-Service-And-Client.html) | CLI, BUILD, CPP |
| [Writing a simple service and client (Python)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Writing-A-Simple-Py-Service-And-Client.html) | CLI, BUILD, PY |
| [Creating custom msg and srv files](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Custom-ROS2-Interfaces.html) | CLI, BUILD |
| [Implementing custom interfaces](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Single-Package-Define-And-Use-Interface.html) | CLI, BUILD, CPP |
| [Using parameters in a class (C++)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Using-Parameters-In-A-Class-CPP.html) | CLI, BUILD, CPP |
| [Using parameters in a class (Python)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Using-Parameters-In-A-Class-Python.html) | CLI, BUILD, PY |
| [Using ``ros2doctor`` to identify issues](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Getting-Started-With-Ros2doctor.html) | CLI, BUILD |
| [Creating and using plugins (C++)](https://docs.ros.org/en/jazzy/Tutorials/Beginner-Client-Libraries/Pluginlib.html) | CLI, BUILD, CPP |

### Intermediate

| Leaf | Planning tags |
|---|---|
| [Managing Dependencies with rosdep](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Rosdep.html) | BUILD |
| [Creating an action](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Creating-an-Action.html) | CLI |
| [Writing an action server and client (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Writing-an-Action-Server-Client/Cpp.html) | CPP |
| [Writing an action server and client (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Writing-an-Action-Server-Client/Py.html) | PY |
| [Writing a Composable Node (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Writing-a-Composable-Node.html) | CPP |
| [Composing multiple nodes in a single process](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Composition.html) | CPP |
| [Using the Node Interfaces Template Class (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Using-Node-Interfaces-Template-Class.html) | CPP |
| [Monitoring for parameter changes (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Monitoring-For-Parameter-Changes-CPP.html) | CPP |
| [Monitoring for parameter changes (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Monitoring-For-Parameter-Changes-Python.html) | PY |
| [Creating a launch file](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Launch/Creating-Launch-Files.html) | PY, CLI, BUILD |
| [Integrating launch files into ROS 2 packages](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Launch/Launch-system.html) | PY, CLI, BUILD |
| [Using substitutions](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Launch/Using-Substitutions.html) | PY, CLI, BUILD |
| [Using event handlers](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Launch/Using-Event-Handlers.html) | PY, CLI, BUILD |
| [Managing large projects](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Launch/Using-ROS2-Launch-For-Large-Projects.html) | PY, CLI, BUILD |
| [Introducing ``tf2``](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Introduction-To-Tf2.html) | CLI |
| [Writing a static broadcaster (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Static-Broadcaster-Py.html) | PY |
| [Writing a static broadcaster (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Static-Broadcaster-Cpp.html) | CPP |
| [Writing a broadcaster (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Broadcaster-Py.html) | PY |
| [Writing a broadcaster (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Broadcaster-Cpp.html) | CPP |
| [Writing a listener (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Listener-Py.html) | PY |
| [Writing a listener (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Writing-A-Tf2-Listener-Cpp.html) | CPP |
| [Adding a frame (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Adding-A-Frame-Py.html) | PY |
| [Adding a frame (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Adding-A-Frame-Cpp.html) | CPP |
| [Using time (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Learning-About-Tf2-And-Time-Cpp.html) | CPP |
| [Traveling in time (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Time-Travel-With-Tf2-Cpp.html) | CPP |
| [Debugging](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Debugging-Tf2-Problems.html) | CLI |
| [Quaternion fundamentals](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Quaternion-Fundamentals.html) | CLI |
| [Using stamped datatypes with ``tf2_ros::MessageFilter``](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Tf2/Using-Stamped-Datatypes-With-Tf2-Ros-MessageFilter.html) | CPP |
| [Running Tests in ROS 2 from the Command Line](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Testing/CLI.html) | BUILD |
| [Writing Basic Tests with C++ with GTest](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Testing/Cpp.html) | BUILD, CPP |
| [Writing Basic Tests with Python](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Testing/Python.html) | BUILD, PY |
| [Writing Basic Integration Tests with launch_testing](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Testing/Integration.html) | BUILD, PY |
| [Testing Your Code with the ROS Build Farm](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/Testing/BuildFarmTesting.html) | BUILD |
| [Building a visual robot model from scratch](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Building-a-Visual-Robot-Model-with-URDF-from-Scratch.html) | VIS |
| [Building a movable robot model](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Building-a-Movable-Robot-Model-with-URDF.html) | VIS |
| [Adding physical and collision properties](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Adding-Physical-and-Collision-Properties-to-a-URDF-Model.html) | VIS |
| [Using Xacro to clean up your code](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Using-Xacro-to-Clean-Up-a-URDF-File.html) | VIS |
| [Using URDF with ``robot_state_publisher`` (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Using-URDF-with-Robot-State-Publisher-cpp.html) | VIS, CPP |
| [Using URDF with ``robot_state_publisher`` (Python)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Using-URDF-with-Robot-State-Publisher-py.html) | VIS, PY |
| [Generating an URDF File](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/URDF/Exporting-an-URDF-File.html) | VIS |
| [RViz User Guide](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/RViz-User-Guide/RViz-User-Guide.html) | VIS |
| [Marker: Sending Basic Shapes (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/Marker-Sending-Basic-Shapes/Marker-Sending-Basic-Shapes.html) | VIS, CPP |
| [Marker: Points and Lines (C++)](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/Marker-Points-and-Lines/Marker-Points-and-Lines.html) | VIS, CPP |
| [Marker: Display types](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/Marker-Display-types/Marker-Display-types.html) | VIS |
| [Building a Custom RViz Display](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/RViz-Custom-Display/RViz-Custom-Display.html) | VIS, CPP |
| [Building a Custom RViz Panel](https://docs.ros.org/en/jazzy/Tutorials/Intermediate/RViz/RViz-Custom-Panel/RViz-Custom-Panel.html) | VIS, CPP |

### Advanced

| Leaf | Planning tags |
|---|---|
| [Supplementing custom rosdep keys](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Supplementing-Custom-Rosdep-Keys.html) | BUILD |
| [Enabling topic statistics (C++)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Topic-Statistics-Tutorial/Topic-Statistics-Tutorial.html) | CPP |
| [Using Fast DDS Discovery Server as discovery protocol [community-contributed]](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Discovery-Server/Discovery-Server.html) | SYS |
| [Implementing a custom memory allocator](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Allocator-Template-Tutorial.html) | CPP |
| [Ament Lint CLI Utilities](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Ament-Lint-For-Clean-Code.html) | BUILD |
| [Unlocking the potential of Fast DDS middleware [community-contributed]](https://docs.ros.org/en/jazzy/Tutorials/Advanced/FastDDS-Configuration.html) | SYS |
| [Improved Dynamic Discovery](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Improved-Dynamic-Discovery.html) | SYS |
| [Recording a bag from a node (C++)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Recording-A-Bag-From-Your-Own-Node-CPP.html) | CPP |
| [Recording a bag from a node (Python)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Recording-A-Bag-From-Your-Own-Node-Py.html) | PY |
| [Reading from a bag file (C++)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Reading-From-A-Bag-File-CPP.html) | CPP |
| [Create an rqt_bag Plugin](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Create-An-Rqtbag-Plugin.html) | VIS, PY |
| [How to use ros2_tracing to trace and analyze an application](https://docs.ros.org/en/jazzy/Tutorials/Advanced/ROS2-Tracing-Trace-and-Analyze.html) | CLI |
| [Creating an ``rmw`` implementation](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Creating-An-RMW-Implementation.html) | SYS |
| [Installation (Ubuntu)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Installation-Ubuntu.html) | SIM |
| [Installation (Windows)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Installation-Windows.html) | SIM |
| [Installation (macOS)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Installation-MacOS.html) | SIM |
| [Setting up a robot simulation (Basic)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Setting-Up-Simulation-Webots-Basic.html) | SIM |
| [Setting up a robot simulation (Advanced)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Setting-Up-Simulation-Webots-Advanced.html) | SIM |
| [Setting up a Reset Handler](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Simulation-Reset-Handler.html) | SIM |
| [The Ros2Supervisor Node](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Webots/Simulation-Supervisor.html) | SIM |
| [Setting up a robot simulation (Gazebo)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/Gazebo/Gazebo.html) | SIM |
| [Installation (Ubuntu)](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/MVSim/Installation-Ubuntu.html) | SIM |
| [Getting started with MVSim](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/MVSim/Getting-Started-MVSim.html) | SIM |
| [Defining worlds, robots, and sensors](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Simulators/MVSim/Defining-Worlds-MVSim.html) | SIM |
| [Setting up security](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/Introducing-ros2-security.html) | SYS |
| [Understanding the security keystore](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/The-Keystore.html) | SYS |
| [Ensuring security across machines](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/Security-on-Two.html) | SYS |
| [Examining network traffic](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/Examine-Traffic.html) | SYS |
| [Setting access controls](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/Access-Controls.html) | SYS |
| [Deployment Guidelines](https://docs.ros.org/en/jazzy/Tutorials/Advanced/Security/Deployment-Guidelines.html) | SYS |

### Demos

| Leaf | Planning tags |
|---|---|
| [Using quality-of-service settings for lossy networks](https://docs.ros.org/en/jazzy/Tutorials/Demos/Quality-of-Service.html) | CLI |
| [Managing node lifecycles - example](https://docs.ros.org/en/jazzy/Tutorials/Demos/Managed-Nodes.html) | CLI |
| [Setting up efficient intra-process communication](https://docs.ros.org/en/jazzy/Tutorials/Demos/Intra-Process-Communication.html) | CLI, CPP |
| [Recording and playing back data with ``rosbag`` using the ROS 1 bridge](https://docs.ros.org/en/jazzy/Tutorials/Demos/Rosbag-with-ROS1-Bridge.html) | CLI |
| [Understanding real-time programming](https://docs.ros.org/en/jazzy/Tutorials/Demos/Real-Time-Programming.html) | CLI, CPP |
| [Experimenting with a dummy robot](https://docs.ros.org/en/jazzy/Tutorials/Demos/dummy-robot-demo.html) | CLI, VIS |
| [Logging](https://docs.ros.org/en/jazzy/Tutorials/Demos/Logging-and-logger-configuration.html) | CLI |
| [Creating a content filtering subscription](https://docs.ros.org/en/jazzy/Tutorials/Demos/Content-Filtering-Subscription.html) | CLI, CPP |
| [Configure service introspection](https://docs.ros.org/en/jazzy/Tutorials/Demos/Service-Introspection.html) | CLI |
| [Wait for acknowledgment](https://docs.ros.org/en/jazzy/Tutorials/Demos/Wait-for-Acknowledgment.html) | CLI |

### Miscellaneous

| Leaf | Planning tags |
|---|---|
| [Deploying on IBM Cloud Kubernetes [community-contributed]](https://docs.ros.org/en/jazzy/Tutorials/Miscellaneous/Deploying-ROS-2-on-IBM-Cloud.html) | BUILD, SYS |
| [Using Eclipse Oxygen with ``rviz2`` [community-contributed]](https://docs.ros.org/en/jazzy/Tutorials/Miscellaneous/Eclipse-Oxygen-with-ROS-2-and-rviz2.html) | BUILD, SYS |
| [Building a real-time Linux kernel [community-contributed]](https://docs.ros.org/en/jazzy/Tutorials/Miscellaneous/Building-Realtime-rt_preempt-kernel-for-ROS-2.html) | BUILD, SYS |
| [Building a package with Eclipse 2021-06](https://docs.ros.org/en/jazzy/Tutorials/Miscellaneous/Building-ROS2-Package-with-eclipse-2021-06.html) | BUILD, SYS |
