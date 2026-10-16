# ROSM-2

Planning a general-purpose ROS-compatible robotics platform for macOS, written in Rust with a native GPUI interface. The goal is a better experience for setting up, running, inspecting, and developing ROS projects. Python compatibility comes first, with an architectural path for other language clients.

The [product direction](PRODUCT.md) calls for an application-owned, ROS-familiar interface and integrated interactive 3D. ROS projects without simulation must also fit the experience. The [workspace UX proposal](docs/product/workspace-ux.md) links a reviewable comparison of three layouts.

Start with the [wayfinding map on GitHub](https://github.com/yoelfme/rosm-2/issues/1). It leads toward an implementation-ready specification and phased roadmap. This repository currently contains planning material and disposable reference experiments, not a runnable ROS implementation.

The Jazzy tutorials and the user's [TurtleBot3 FSM package](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo) are compatibility test cases. They do not define the product's audience or first milestone. The [compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13) organizes milestones around general ROS capabilities and representative packages. The [accepted coverage direction](docs/product/compatibility-coverage.md) and [first-release scope](docs/product/first-release-scope.md) establish the foundation capabilities, command workflows, recording/replay, managed lifecycle, three simulation profile families, initial Jazzy interoperability guarantee, and separate capability/tutorial reporting. Bounded native feasibility experiments have passed; production implementation remains ahead.

[Tracker conventions](docs/agents/issue-tracker.md) define native sub-issues, dependencies, claims, and research evidence. GitHub Issues is the source of truth for decisions and status; supporting documents remain in this repository.

The [validation evidence index](docs/validation/README.md) links Linux reference measurements and bounded native Python, simulation and GPUI experiments. These results establish a viable candidate, not broad compatibility or release performance.

The remaining decision proposals are [runtime boundaries](docs/product/runtime-architecture.md), [release gates](docs/product/release-gates.md), [workspace UX](docs/product/workspace-ux.md), and [installation and maintenance](docs/product/distribution.md). They remain proposals until the user's choices are recorded on their owning GitHub issues. The final implementation specification and roadmap follow those decisions; publishing a proposal is not acceptance or completion of Wayfinder.
