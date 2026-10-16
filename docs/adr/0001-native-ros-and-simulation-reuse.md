---
status: accepted
---

# Reuse native ROS and simulation behind a Rust-owned application

ROSM-2 owns the Rust application, supervisor and GPUI experience while initially reusing native Jazzy/Python 3.12/Fast DDS and Harmonic physics/sensors in separate worker environments. The user accepted this architecture after the bounded native experiments: it preserves upstream behavior and prioritizes general ROS workflows, accepting native dependency and packaging costs instead of first rebuilding `rclpy`, DDS and physics in Rust.

The [runtime contract](../product/runtime-architecture.md) defines ownership, typed bridge boundaries, per-workspace type support and future language providers. The [decision](https://github.com/yoelfme/rosm-2/issues/7) records acceptance; replacing a backend later requires the same compatibility and fidelity gates. This decision establishes a path to implement, not a broad compatibility or performance claim.
