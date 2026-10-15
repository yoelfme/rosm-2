# Native macOS robotics learning with Python-first ROS 2 compatibility

Labels: wayfinder:map
Status: open

## Destination

An implementation-ready specification and phased roadmap for a native macOS robotics learning environment using Rust and GPUI, starting with the Python TurtleBot3 FSM course lab and defining a measurable path toward broad ROS 2 Jazzy tutorial coverage. The map is complete when implementation can proceed without unresolved scope, architecture, acceptance, or delivery decisions.

## Notes

- Confirmed by the user on 2026-10-14: specification and phased roadmap; Python examples first; architecture adaptable to other languages; the first scenario is [the TurtleBot3 FSM lab](https://github.com/Invimann/robotica-PIA/tree/main/fsm_demo).
- Rust and GPUI are the requested implementation technologies. Whether existing non-Rust native dependencies are acceptable is still open.
- Existing Python examples are the first target. Permitted changes to student code, launch files, CLI commands, and simulator assets must be stated separately. Additional language implementations are deferred, while their architectural seams belong in this specification.
- Planning only: resolving the map does not implement or ship the product. Do not treat proposed designs or documentary feasibility as verified runtime support.
- Use wayfinder for the map; grilling and domain-modeling for human decisions; research for evidence tickets; prototype for concrete workflow discussion; find-docs/Context7 for library-specific facts. Use the [tracker conventions](../../docs/agents/issue-tracker.md) and [glossary](../../GLOSSARY.md).
- The first lab source snapshot is `Invimann/robotica-PIA@2f01664321ba9a90516ee93c12f6a9afd1acead8`. Its Python exercise has deliberate TODOs; platform acceptance must distinguish the supplied scaffold from a completed reference solution and student implementations.
- Observed local host: Apple M4 Max, arm64, macOS 27.0.1, 36 GiB RAM. Rust/Cargo/Xcode commands are present; builds and simulator performance are unverified. Supported platform range, course deadline, and current performance baseline remain to be agreed.
- Local Markdown tracker; no Git remote at charting. Research evidence stays on separate local branches until publication is available.

## Decisions so far

<!-- Closed decision tickets only. Initial user constraints above are the charter. -->

## Not yet specified

- The sequence of additional course scenarios and tutorial families after the first lab, informed by coverage findings and the user's curriculum.
- Concrete feasibility experiments needed to retire the largest risks after runtime and simulator research; their exact artifacts and stop criteria depend on those findings.
- Detailed module boundaries and messages beyond the chosen compatibility and process model; graduate these after the architecture choice exposes them.
- Educational affordances beyond the first lab, such as guided explanations and additional debugging views, once the initial workflow has been evaluated.
- Extension paths toward additional languages, robot models, physical hardware, and richer simulation once the first supported environment is bounded.

## Out of scope

- Production implementation, shipping the application, and completing the student's FSM assignment during this planning effort.
- Implementing C++ or other language support in the first Python-focused milestone; retaining a viable extension boundary is in scope.
- Claims of complete ROS 2 compliance or improved performance without explicit acceptance tests and measured evidence.
