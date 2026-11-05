# Worked examples

A worked example is one folder under `examples/` per ROS project, documentation
only (decided in [#115](https://github.com/yoelfme/rosm-2/issues/115)). Each
folder holds a README that reads top to bottom, with the ROSM-2 commit, the date
and the report page link in its head; the `pixi.toml` the workspace environment
is solved from; the `runtime.json` with paths relative to its own folder (#188);
and at most six JPEG screenshots under 200 KB each. The `pixi.toml` and
`runtime.json` are exactly the files the window reads: copy the folder, and the
example is the manual. Drift tests in `crates/rosm-workbench/tests/workbench_state.rs` read the
READMEs: every example's first install runs from the window, and the fsm-demo
steps quote the window's strings. No runner script exists. Each example runs
from the window, so a person or an agent follows the README on the screen and
publishes the result on a review page. Validation runs write nothing into the
repository. A program an example ships is complete and runs as
written, even when it solves a course lab; no partly completed coursework file
enters the folder (GLOSSARY "Worked example").

| Example | What it shows |
| --- | --- |
| [turtlesim](turtlesim/README.md) | The Jazzy turtlesim tutorial driven from a ROSM-2 owned run, with the `turtle_workbench` package. |
| [fsm-demo](fsm-demo/README.md) | The TurtleBot3 obstacle-avoidance lab (robotica-PIA `fsm_demo` at 9d5f4d9) on ROSM-2's own simulation: three world configurations, the complete `tb3_avoidance` node started beside the open world, and the lab's own launch run with the macOS launch patch as a second path. |
| [e2e-pilot](e2e-pilot/README.md) | A camera-driven, learned controller: the JdeRobot F1 car laps four Gazebo Harmonic circuits on ROSM-2's own simulation, driven by `pilot_node` and a committed PilotNet ONNX model, after the robotica-PIA `end2end_control` lab at 9d5f4d9. An optional terminal step retrains the model. |
| [robotica-pia-labs](robotica-pia-labs/README.md) | A setup kit, not a worked program: the `rosm/` folder a student copies into a worktree of robotica-PIA to run the unedited `fsm_demo` and `end2end_control` labs on ROSM-2's own simulation, and to record the lab bags with `rosm2 bag record`. It holds no lab solution. |
