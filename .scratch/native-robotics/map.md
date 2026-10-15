# Native macOS robotics learning with Python-first ROS 2 compatibility

Labels: wayfinder:map
Status: open

## Destination

An implementation-ready specification and phased roadmap for a native macOS robotics learning environment using Rust and GPUI, starting with the Python TurtleBot3 FSM course lab and defining a measurable path toward broad ROS 2 Jazzy tutorial coverage. The map is complete when implementation can proceed without unresolved scope, architecture, acceptance, or delivery decisions.

## Notes

- Confirmed by the user on 2026-10-14: specification and phased roadmap; Python examples first; architecture adaptable to other languages; the first scenario is [the TurtleBot3 FSM lab](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo).
- Rust and GPUI are the requested implementation technologies. The native environment and dependency-reuse boundary is recorded in its resolved decision ticket below.
- Existing Python examples are the first target. Permitted changes to student code, launch files, CLI commands, and simulator assets must be stated separately. Additional language implementations are deferred, while their architectural seams belong in this specification.
- Planning only: resolving the map does not implement or ship the product. Do not treat proposed designs or documentary feasibility as verified runtime support.
- Use wayfinder for the map; grilling and domain-modeling for human decisions; research for evidence tickets; prototype for concrete workflow discussion; find-docs/Context7 for library-specific facts. Use the [tracker conventions](../../docs/agents/issue-tracker.md) and [glossary](../../GLOSSARY.md).
- For UX work, read the [product context](../../PRODUCT.md). The [first-lab UX brief](../../docs/product/first-lab-ux.md) contains proposals to review, not a completed interface or accepted visual design.
- The first lab source snapshot is `Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`. Its Python exercise has deliberate TODOs; platform acceptance must distinguish the supplied scaffold from a completed reference solution and student implementations.
- Observed local host: Apple M4 Max, arm64, macOS 27.0.1, 36 GiB RAM. Rust/Cargo/Xcode commands are present; builds and simulator performance are unverified. Supported macOS versions, course deadline, and current performance baseline remain to be agreed.
- Local Markdown tracker; no Git remote at charting. Research evidence stays on separate local branches until publication is available.

## Decisions so far

<!-- Closed decision tickets only. Initial user constraints above are the charter. -->

- [Establish the Python tutorial and TurtleBot3 lab requirements](issues/01-tutorial-and-course-requirements.md): The lab needs a completed reference/probe and separate Python/launch/simulator contracts; a pinned 114-leaf Jazzy inventory supports a still-undecided coverage denominator.
- [Investigate native Python ROS compatibility around a Rust core](issues/02-python-runtime-and-language-boundary.md): Native reuse and a Rust-backed Python layer remain candidates; source, CLI, and wire compatibility need separate evidence.
- [Investigate native TurtleBot3 simulation and GPUI integration](issues/03-native-simulation-and-gpui.md): The report identifies native sensor-rendering and GPUI viewport risks; its alternatives are constrained by the subsequently accepted first-lab contract.
- [Define the first Python TurtleBot3 compatibility contract](issues/04-compatibility-contract.md): Preserve completed Python with an adapted launcher; require 3D, real Jazzy interoperability, and Gazebo-equivalent physics and sensors from the first milestone.
- [Bound the first native environment and Rust rewrite scope](issues/05-first-environment-and-rust-scope.md): Apple Silicon simulation runs natively; existing native dependencies are allowed, Linux can be a testing reference, and Intel/physical robot support is deferred.
- [Define the native workspace and ROS-familiar experience](issues/13-native-ros-workspace.md): Own the native UI and learning interactions, place interactive 3D inside GPUI, and preserve familiar ROS concepts; reusing backend libraries remains allowed.

## Not yet specified

- Detailed module boundaries and messages beyond the chosen compatibility and process model; graduate these after the architecture choice exposes them.
- Educational affordances beyond the first lab, such as guided explanations and additional debugging views, once the initial workflow has been evaluated.
- Detailed requirements of additional robot models, physical hardware, and further simulation scenarios after the expansion priorities are chosen.

## Out of scope

- Production implementation, shipping the application, and completing the student's FSM assignment during this planning effort.
- Implementing C++ or other language support in the first Python-focused milestone; retaining a viable extension boundary is in scope.
- A 2D-only or deliberately reduced-physics first milestone; the accepted first-lab contract requires 3D and Gazebo-equivalent physics and sensors.
- A product that merely contains the existing simulator interface or a remote desktop; ROSM-2 must own the learner-facing experience.
- Claims of complete ROS 2 compliance or improved performance without explicit acceptance tests and measured evidence.
