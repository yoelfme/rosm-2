# ROSM-2

Current development uses **source builds and local validation**. No Apple Developer
ID account or hosted CI run is required for this stage. Clone this repository, build
it, and run the window from the build:

```sh
cargo build --locked -p rosm-runtime -p rosm-workbench -p rosm2
target/debug/rosm2-app
```

`rosm2-app` is the native workbench window; `rosm2` is the command line that opens it
and passes ros2 verbs through under the selected runtime. Open a workspace folder that
holds a runtime selection (`runtime.json`, the [native observation format](docs/development/ros-contexts.md))
and follow [the workbench guide](docs/development/workbench.md). The [worked examples](examples/README.md)
show two ROS projects set up this way, top to bottom. The checks the project
runs before a merge are in [the local build and check instructions](docs/development/local-validation.md).

ROSM-2 is a planned general-purpose ROS-compatible robotics platform for macOS, written in Rust with a native GPUI interface. The goal is a better experience for setting up, running, inspecting, and developing ROS projects. Python compatibility comes first, with an architectural path for other language clients.

The [product direction](PRODUCT.md) calls for an application-owned, ROS-familiar interface and integrated interactive 3D. ROS projects without simulation must also fit the experience. The [accepted workspace UX](docs/product/workspace-ux.md) links a reviewable comparison of three layouts.

Start with the accepted [implementation specification](SPEC.md) and [phased roadmap](ROADMAP.md). Wayfinder planning is complete. The [wayfinding map on GitHub](https://github.com/yoelfme/rosm-2/issues/1) indexes the decisions behind them. [Phase 1 implementation](https://github.com/yoelfme/rosm-2/issues/18) adds a [Rust runtime foundation](docs/development/foundation.md) with process/protocol and evidence-integrity checks. It is an engineering increment, not a runnable ROS platform or a release-gate pass.

The Jazzy tutorials and the user's [TurtleBot3 FSM package](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo) are compatibility test cases. They do not define the product's audience or first milestone. The [compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13) organizes milestones around general ROS capabilities and representative packages. The [accepted coverage direction](docs/product/compatibility-coverage.md) and [first-release scope](docs/product/first-release-scope.md) establish the foundation capabilities, command workflows, recording/replay, managed lifecycle, three simulation profile families, initial Jazzy interoperability guarantee, and separate capability/tutorial reporting. Bounded native feasibility experiments have passed; production implementation remains ahead.

[Tracker conventions](docs/agents/issue-tracker.md) define native sub-issues, dependencies, claims, and research evidence. GitHub Issues is the source of truth for decisions and status; supporting documents remain in this repository.

The [Phase 2 local integration receipt](docs/validation/phase2-local-integration.md) records the tested source-built workbench, ordinary ROS and native simulation paths. The [validation evidence index](docs/validation/README.md) also links reference measurements and earlier experiments. These results do not establish broad compatibility or release performance.

The [runtime boundaries](docs/product/runtime-architecture.md), [release gates](docs/product/release-gates.md), [workspace UX](docs/product/workspace-ux.md), and [installation and maintenance](docs/product/distribution.md) are accepted planning contracts. The final specification and roadmap are accepted, with no remaining Wayfinder decisions. Implementation begins with the roadmap's engineering foundation and early risk checks; accepted plans and bounded experiments are not production support claims.

## License

ROSM-2 is dual-licensed under the MIT license ([LICENSE-MIT](LICENSE-MIT)) or the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option. Every crate manifest declares `license = "MIT OR Apache-2.0"`. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
