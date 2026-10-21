# Worked examples

A worked example is one folder under `examples/` per ROS project, documentation
only (decided in [#115](https://github.com/yoelfme/rosm-2/issues/115)). Each
folder holds a README that reads top to bottom, with the ROSM-2 commit, the date
and the report page link in its head; the `pixi.toml` the workspace environment
is solved from; the `runtime.json` with this machine's absolute paths and the two
lines a reader edits; and at most six JPEG screenshots under 200 KB each. The
`pixi.toml` and `runtime.json` are exactly the files the window reads: copy the
folder, edit the two lines, and the example is the manual. No drift test and no
runner script exist until a third example does; validation runs write nothing
into the repository, and no course solution enters it.

| Example | What it shows |
| --- | --- |
| [turtlesim](turtlesim/README.md) | The Jazzy turtlesim tutorial driven from a ROSM-2 owned run, with the `turtle_workbench` package. |
| [fsm-demo](fsm-demo/README.md) | The TurtleBot3 obstacle-avoidance lab (robotica-PIA `fsm_demo` at 9d5f4d9) run from the window as one launch run with the Gazebo server, the Gazebo window, the spawn, the bridge and `robot_state_publisher`, plus the macOS launch patch. |
