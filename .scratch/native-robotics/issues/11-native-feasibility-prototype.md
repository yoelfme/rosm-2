# Prove the first native Python, simulation, and GPUI path

ID: 11
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: prototype
Labels: wayfinder:prototype
Status: open
Assignee: none
Blocked by: 02, 03, 04, 05, 07, 13

## Prerequisites

[Investigate native Python ROS compatibility around a Rust core](02-python-runtime-and-language-boundary.md); [Investigate native TurtleBot3 simulation and GPUI integration](03-native-simulation-and-gpui.md); [Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md); [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md).

[Define the native workspace and ROS-familiar experience](13-native-ros-workspace.md) establishes that GPUI owns the interface and contains the interactive 3D scene.

## Question

Can a native Gazebo-based candidate support the first lab's unchanged Python node, real Jazzy interoperability, Gazebo-equivalent physics/sensors, and an application-owned interactive 3D experience inside GPUI on the agreed Mac target?

Investigate native Gazebo reuse first under the accepted dependency policy; a replacement engine would need evidence of the same required fidelity. Agree effort limits and pass/fail evidence before building the disposable prototype. Keep the experiment to the smallest loop that exposes the risky boundaries: Python ROS imports and message objects; LaserScan input and Twist output with ordinary Jazzy nodes; simulated-time timers and shutdown; the actual Burger physics/sensor configuration in a representative course scene; and an interactive 3D view with a responsive GPUI interface. Use an independent minimal fixture rather than completing the student's assignment.

Test the required native sensor backend and actual 3D rendering on the target; headless startup alone does not prove GPU lidar or the 3D requirement. The 3D scene must be inside GPUI with our own UI. Exercise application controls against real simulation state, camera/scene interaction, selection with meaningful object or ROS information, and pause/reset feedback. Merely showing a captured Gazebo desktop or putting its existing GUI inside a container does not satisfy the requirement.

For a rendered-frame integration, test frame transfer, supported pixel format, buffer ownership/synchronization, resizing, input-to-scene behavior, resource cleanup, and display cost. For independently rendered scene state, test model/transform consistency and interaction against the physics/sensor reference. The rendering mechanism remains an experiment; neither route may silently alter the accepted simulation fidelity. A separate simulator window, placeholder imagery, 2D-only view, or simplified physics engine cannot satisfy this proof.

Record pinned dependencies, environment, actual commands, observed traces, limitations, and measured costs against the validation gate. Review the evidence with the user. If the candidate fails, return the concrete blocker and bounded alternatives that preserve the accepted requirements; any reduction in fidelity or 3D scope requires a new user decision. Resolution establishes a viable path or an explicit stop decision, not a completed product.
