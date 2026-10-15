# TurtleBot3 fixture UX study

Status: a proposed interaction study for the TurtleBot3 test fixture; no UI or simulator implementation. The [current product charter](../../PRODUCT.md) defines a general-purpose native ROS environment. This study does not define product navigation, onboarding, or the first milestone.

Decision context: [the workspace workflow prototype](https://github.com/yoelfme/rosm-2/issues/9) and [the native workspace experience](https://github.com/yoelfme/rosm-2/issues/14). The fixture is one review scenario for that broader work.

## Fixture scenario and audience

In this scenario, a robotics learner opens the TurtleBot3 FSM package, runs their Python node, observes its effect in the 3D world, and diagnoses why the robot behaves as it does. This is an example of opening and inspecting an ordinary ROS project. A user who already knows ROS should recognize the concepts and locate their package, node, topics, message types, and simulation time without learning replacement terminology.

## Proposed fixture workflow

1. Open the existing course package and select a supplied world.
2. Start the simulation and see readiness, including sensor/clock availability.
3. Run or stop the student's Python node as a separate action from simulation playback.
4. Observe the robot in the integrated 3D scene; inspect the relevant messages and logs.
5. Pause or reset the simulation, adjust code using the agreed editor workflow, and run again.

For this fixture, the app should distinguish a stopped Python process, a paused simulator, an unavailable sensor, and a controller waiting for its first scan. It must expose unfinished exercise code honestly rather than supply the student's solution or mislabel it as a platform failure. Ordinary ROS workflows need not involve a lesson, simulator, or this robot.

Accepted for this fixture in [the validation decision](https://github.com/yoelfme/rosm-2/issues/8): Pause keeps its owned Python process alive. Reset stops that process, restores its world state and simulation time, clears stale live data for that run, and leaves the simulation paused until explicitly started. Preserve source code and earlier logs, labelled by run. Reset does not stop unrelated ROS nodes or externally owned processes. Button layout and broader workspace lifecycle controls remain part of the workflow review.

The [fixture's twelve-topic inventory and extensible topic inspection](first-lab-channels.md) supply concrete review cases. Users must be able to find those topics when their producers are present, see endpoint/type/QoS information, and inspect supported messages. Other discovered types remain visible when type support is unavailable. These cases should help distinguish periodic sensor data, retained model/transforms, events/logs and application diagnostics without fixing the final panel layout or limiting the product to those topics.

## Candidate fixture view

| Area | Purpose | Familiarity anchor |
| --- | --- | --- |
| Session toolbar | World selection, simulation playback/reset, and a separate Python-node lifecycle control. | Preserve the distinction between a running node and advancing simulation time. |
| Navigation | The opened ROS package and supported live nodes/topics; the course package is this scenario's example. Keep advanced details progressively available. | Use actual ROS names, namespaces, message types, and supported capabilities. |
| Main scene | Interactive 3D robot/world view, camera control, and selected-object context. | Robot and frame names agree with the simulation/ROS data. |
| Inspector | Relevant state and message information for the current selection, with clear units and timestamps. | `/scan`, `/cmd_vel`, and `/clock` retain their meanings; QoS and frame details appear where useful. |
| Diagnostics | Source-attributed Python, runtime, and simulator logs with actionable state/error context. | Preserve original diagnostic text and allow users to reach deeper technical detail. |

This is a candidate view for a simulation fixture, not a product-wide screen layout. A prototype can use it to compare how easily users run and inspect this package. General workspace, build, launch, graph and other ROS workflows need their own review cases under [the compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13). This study does not decide their priority or exclude editor and command-console workflows.

## ROS familiarity without recreating the old interface

- Retain real ROS vocabulary for implemented capabilities. A node is a node and a topic is a topic; avoid teaching a parallel naming system.
- Keep native application actions understandable in ROS terms. Show an equivalent CLI command only when it is accurate and actually supported; an adapted launcher must be labelled as such.
- Make the opened project's workflow clear and disclose advanced metadata on demand. The course task is one example, not an onboarding requirement.
- Connect the selected robot or sensor to the relevant ROS data. Selection, camera interaction, and diagnostics belong to the application experience.
- Preserve user projects and code. The UI should help run and inspect them; the exact package/build and editor workflow remains a decision.

## Required ownership boundary

The GPUI application owns its controls, navigation, interaction state, error presentation, and the integrated 3D user experience. A reused simulator supplies physics, sensor behavior, world state, and potentially rendering primitives or rendered scene output through an integration boundary.

Reusing a renderer is compatible with this direction when ROSM-2 owns the meaningful scene interactions and controls. Placing an existing Gazebo desktop/window, remote desktop, or screenshot inside the app does not satisfy the product goal. Rendering technology and process boundaries remain feasibility and architecture decisions.

## Fixture review scenarios

- Run the empty world and distinguish simulation readiness from Python readiness.
- In the obstacles world, connect a lidar observation, a velocity command, and visible robot motion without switching to a separate simulator UI.
- Pause, inspect the robot and message timestamps, then resume without confusing wall-clock time with simulation time.
- Diagnose a Python TODO/runtime error, a missing scan, and a backend startup failure as distinct conditions.
- Let an experienced ROS user locate the node, topic type, and relevant diagnostics using familiar names.

These are proposed usability tasks for this package, not claims that the interactions have been implemented or tested. They do not constitute complete product acceptance. Numerical fixture fidelity/performance criteria belong to the validation discussion.

## Use in a broader prototype

A disposable, explicitly labelled workspace prototype may include this fixture alongside ordinary ROS package and workflow cases. Its state distinctions can be reviewed with simulated data before the final backend architecture, then checked against actual runtime capabilities. This fixture does not determine the prototype's primary navigation or first milestone. A visual prototype cannot prove ROS interoperability, Gazebo equivalence, or native rendering feasibility.
