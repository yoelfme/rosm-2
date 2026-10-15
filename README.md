# ROSM-2

Planning a native macOS robotics learning environment written in Rust with a GPUI interface. Python ROS 2 Jazzy tutorials are the first compatibility target; the architecture should accommodate additional languages.

The [product direction](PRODUCT.md) calls for our own ROS-familiar interface with an integrated 3D learning workspace. The [first-lab UX brief](docs/product/first-lab-ux.md) proposes the interaction flow for review.

Start with the [wayfinding map on GitHub](https://github.com/yoelfme/rosm-2/issues/1). It leads toward an implementation-ready specification and phased roadmap. This repository currently contains planning material, not a runnable ROS implementation.

The first course scenario is the [TurtleBot3 FSM lab](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo). Its student Python node, simulator, launch tooling, and world assets have separate compatibility requirements.

To continue planning, invoke wayfinder with the [GitHub map](https://github.com/yoelfme/rosm-2/issues/1). [Tracker conventions](docs/agents/issue-tracker.md) define native sub-issues, dependencies, claims, and research evidence. GitHub Issues is the source of truth for decisions and status; supporting documents remain in this repository.

The [first-lab validation proposal](docs/product/first-lab-validation.md) separates accepted targets and policies from remaining numerical budgets. The [Linux reference](docs/validation/reference-2026-10-15/README.md) and [corrected sensor-frame profile](docs/validation/sensor-frames-2026-10-15/README.md) provide measured evidence; native runtime and performance remain unverified.
