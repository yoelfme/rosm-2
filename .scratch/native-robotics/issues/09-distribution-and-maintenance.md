# Choose reproducible installation and dependency maintenance

ID: 09
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: open
Assignee: none
Blocked by: 02, 03, 05, 06

## Prerequisites

[Investigate native Python ROS compatibility around a Rust core](02-python-runtime-and-language-boundary.md); [Investigate native TurtleBot3 simulation and GPUI integration](03-native-simulation-and-gpui.md); [Bound the first native environment and Rust rewrite scope](05-first-environment-and-rust-scope.md); [Choose the runtime, language, simulator, and UI boundaries](06-architecture.md).

## Question

How will the chosen native stack be installed, updated, and reproduced by a student without recreating the current setup burden?

Decide supported macOS and Python versions within the agreed Apple Silicon target, dependency pinning, asset availability and redistribution licenses, app/CLI integration, installation packaging, offline behavior, and repair/uninstall expectations. Determine which signing/notarization work is required for the intended initial distribution. Define how upstream Jazzy, GPUI, simulator, and Python changes will be monitored and compatibility claims revalidated.

Use the selected architecture and research; resolve actual distribution choices rather than provisioning services or publishing software.

