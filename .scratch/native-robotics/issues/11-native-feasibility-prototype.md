# Prove the first native Python, simulation, and GPUI path

ID: 11
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: prototype
Labels: wayfinder:prototype
Status: open
Assignee: none
Blocked by: 02, 03, 04, 05, 07

## Prerequisites

[Investigate native Python ROS compatibility around a Rust core](02-python-runtime-and-language-boundary.md); [Investigate native TurtleBot3 simulation and GPUI integration](03-native-simulation-and-gpui.md); [Define the Python compatibility and tutorial coverage contract](04-compatibility-contract.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md); [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md).

## Question

Which candidate should receive the first bounded feasibility experiment, and can it actually support the first lab's required Python behavior, simulation sensors/time, and GPUI display on the agreed Mac target?

Use the runtime and simulation research to choose a single narrow candidate with the user. Agree effort limits and pass/fail evidence before building the disposable prototype. Keep the experiment to the smallest loop that exposes the risky boundaries: Python ROS imports and message objects; LaserScan input and Twist output; simulated-time timers and shutdown; one representative obstacle/sensor scene; and a responsive GPUI view while the simulation runs. Use an independent minimal fixture rather than completing the student's assignment.

For native Gazebo, test the required sensor backend and any viewport transfer on the actual target; headless startup alone does not prove GPU lidar. For a bounded Rust simulator, state the accepted sensor/physics simplifications and test the required Python compatibility surface; matching one script does not prove general rclpy support. A simple GPUI visualization and an embedded 3D viewport are separate candidate scopes, chosen against the contract.

Record pinned dependencies, environment, actual commands, observed traces, limitations, and measured costs. Review the evidence with the user. If the candidate fails, return the failure to the architecture discussion and choose a bounded next experiment; do not quietly expand into production implementation. Resolution establishes a viable path or an explicit stop decision, not a completed product.
