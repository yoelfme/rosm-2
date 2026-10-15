# First-lab UX brief

Status: proposed interaction direction for review; no UI or simulator implementation.

Decision context: [Prototype the first Python robotics learning workflow](https://github.com/yoelfme/rosm-2/issues/9). Confirmed product requirements live in [Define the native workspace and ROS-familiar experience](https://github.com/yoelfme/rosm-2/issues/14).

## Job and audience

A robotics learner opens the TurtleBot3 FSM lab, runs their Python node, observes its effect in the 3D world, and diagnoses why the robot behaves as it does. A user who already knows ROS should recognize the concepts and locate their package, node, topics, message types, and simulation time without learning replacement terminology.

## Proposed primary loop

1. Open the existing course package and select a supplied world.
2. Start the simulation and see readiness, including sensor/clock availability.
3. Run or stop the student's Python node as a separate action from simulation playback.
4. Observe the robot in the integrated 3D scene; inspect the relevant messages and logs.
5. Pause or reset the simulation, adjust code using the agreed editor workflow, and run again.

The app should distinguish a stopped Python process, a paused simulator, an unavailable sensor, and a controller waiting for its first scan. It must expose unfinished exercise code honestly rather than supply the student's solution or mislabel it as a platform failure.

Accepted in [the validation decision](https://github.com/yoelfme/rosm-2/issues/8): Pause keeps Python alive. Reset stops Python, restores world state and simulation time, clears stale live data, and leaves the lesson paused until explicitly started. Preserve source code and earlier logs, labelled by run. Button layout and the mechanism for starting the next run remain part of this workflow review.

The [twelve-topic baseline and extensible topic inspection](first-lab-channels.md) are also accepted. Users must be able to find those topics, see endpoint/type/QoS information, and inspect supported messages. Other discovered types remain visible when type support is unavailable. The prototype should make periodic sensor data, retained model/transforms, events/logs and application diagnostics distinguishable without fixing the final panel layout.

## Proposed first screen

| Area | Purpose | Familiarity anchor |
| --- | --- | --- |
| Session toolbar | World selection, simulation playback/reset, and a separate Python-node lifecycle control. | Preserve the distinction between a running node and advancing simulation time. |
| Navigation | Course package and supported live nodes/topics. Keep advanced details progressively available. | Use actual ROS names, namespaces, message types, and supported capabilities. |
| Main scene | Interactive 3D robot/world view, camera control, and selected-object context. | Robot and frame names agree with the simulation/ROS data. |
| Inspector | Relevant state and message information for the current selection, with clear units and timestamps. | `/scan`, `/cmd_vel`, and `/clock` retain their meanings; QoS and frame details appear where useful. |
| Diagnostics | Source-attributed Python, runtime, and simulator logs with actionable state/error context. | Preserve original diagnostic text and allow users to reach deeper technical detail. |

This is a candidate composition, not a frozen panel layout. A prototype should compare how easily learners can run the lesson and how quickly existing ROS users can find familiar information. An integrated editor, command console, all-purpose ROS graph editor, and support for every ROS concept are not implied by this brief.

## ROS familiarity without recreating the old interface

- Retain real ROS vocabulary for implemented capabilities. A node is a node and a topic is a topic; avoid teaching a parallel naming system.
- Keep native application actions understandable in ROS terms. Show an equivalent CLI command only when it is accurate and actually supported; an adapted launcher must be labelled as such.
- Start with a clear course-task path and disclose advanced metadata on demand, rather than presenting every dependency and setting up front.
- Connect the selected robot or sensor to the relevant ROS data. Selection, camera interaction, and diagnostics belong to the application experience.
- Preserve user projects and code. The UI should help run and inspect them; the exact package/build and editor workflow remains a decision.

## Required ownership boundary

The GPUI application owns its controls, navigation, interaction state, error presentation, and the integrated 3D user experience. A reused simulator supplies physics, sensor behavior, world state, and potentially rendering primitives or rendered scene output through an integration boundary.

Reusing a renderer is compatible with this direction when ROSM-2 owns the meaningful scene interactions and controls. Placing an existing Gazebo desktop/window, remote desktop, or screenshot inside the app does not satisfy the product goal. Rendering technology and process boundaries remain feasibility and architecture decisions.

## Review scenarios

- Run the empty world and distinguish simulation readiness from Python readiness.
- In the obstacles world, connect a lidar observation, a velocity command, and visible robot motion without switching to a separate simulator UI.
- Pause, inspect the robot and message timestamps, then resume without confusing wall-clock time with simulation time.
- Diagnose a Python TODO/runtime error, a missing scan, and a backend startup failure as distinct conditions.
- Let an experienced ROS user locate the node, topic type, and relevant diagnostics using familiar names.

These are proposed usability tasks, not claims that the interactions have been implemented or tested. Exact numerical fidelity/performance criteria belong to the validation ticket.

## Next artifact

A disposable, explicitly labelled interaction prototype should make the primary loop and state distinctions reviewable with simulated data. It can precede the final backend architecture; its behavior must be checked again against the eventual runtime capabilities. A visual prototype cannot prove ROS interoperability, Gazebo equivalence, or native rendering feasibility.
