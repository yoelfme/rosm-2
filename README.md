# ROSM-2

Planning a native macOS robotics learning environment written in Rust with a GPUI interface. Python ROS 2 Jazzy tutorials are the first compatibility target; the architecture should accommodate additional languages.

The [product direction](PRODUCT.md) calls for our own ROS-familiar interface with an integrated 3D learning workspace. The [first-lab UX brief](docs/product/first-lab-ux.md) proposes the interaction flow for review.

Start with the [wayfinding map](.scratch/native-robotics/map.md). It leads toward an implementation-ready specification and phased roadmap. This repository currently contains planning material, not a runnable ROS implementation.

The first course scenario is the [TurtleBot3 FSM lab](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo). Its student Python node, simulator, launch tooling, and world assets have separate compatibility requirements.

To continue planning, invoke wayfinder with `.scratch/native-robotics/map.md`. [Local tracker conventions](docs/agents/issue-tracker.md) define the frontier and how research evidence is retained.
