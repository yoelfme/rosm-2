# Simultaneous native GPUI, physics and ordinary Python

**Passed on 2026-10-16 UTC**, using the same articulated Gazebo world for Python commands, actual GPU lidar, simulation time, live entity poses and GPUI pause/resume controls. The owned visualization camera rendered inside the native GPUI application while an independent ordinary `rclpy` exercise ran through the existing process adapter. This combines the previously successful [physics/sensor](../RESULTS.md), [Python bridge](RESULTS.md) and parent-owned viewport observations in one run.

The [frozen combined expectations](combined-expectations.json) were recorded before the first attempt; the existing Python expectations and world fixture remained unchanged. The UI produced its first owned camera frame before the bridge and initially paused simulator started. All native Gazebo processes shared the unique partition recorded in the [run manifest](evidence/combined-02/run.json); Jazzy processes remained in their separate validated environment. No dependencies or implementation libraries were changed for this run.

| Observation | Combined 02 |
| --- | ---: |
| Actual GPU scans received as ROS LaserScan | 75 |
| Joint-state / clock messages received through ROS | 376 / 373 |
| Final Python node simulation time | 7.500 s |
| Maximum joint-header vs ROS-node clock skew | 0.020 s |
| Actual joint position span | 1.49925 rad |
| Native command publish acknowledgements | 149 |
| Median velocities for +0.75 / −0.5 / stop commands | +0.749999999986 / −0.500000000014 / approximately 0 rad/s |
| Samples in each predeclared velocity window | 66 |
| GPUI controls accepted by the actual simulator | resume, pause, resume, pause |
| Final camera-observed cube height | 0.19901 m |
| Final camera-observed simulation time / pose count | 11.391 s / 3,166 |
| UI / transport helper / ROS adapter / exercise / server exits | all 0 |
| Total orchestrated wall time | 59.23 s |

The first active pause held simulation time at **0.601 s** across nine consecutive renderer state samples while pose updates continued. The ordinary Python simulated-time timer was active, but its nonzero joint command phase begins at 1 s: this is **not** evidence of pausing during a nonzero command phase. After resume, the Python exercise completed all three command phases and observed the expected real joint velocities and 2.75 m lidar geometry. A second pause held the world after the exercise finished. The camera's falling cube and pendulum poses came from that same world, rather than a separate animation or robot sensor image.

The parent operator interacted with native GPUI controls and captured visual evidence in the [retained combined-run screenshots](evidence/combined-02/). The owned camera helper exited normally after the window closed; the bridge then requested server shutdown and closed its adapter pipes. [Cleanup inspection](evidence/combined-02/cleanup.json) found no matching experiment processes still running. The [analysis](evidence/combined-02/analysis.json) passed every unchanged Python, same-world, UI-control and process-exit check.

## Retained setup failure and narrow repair

[Combined 01](evidence/combined-01/run.json) is a failed attempt, preserved with its failed analysis and watchdog exit. The harness called `Path.resolve()` on the app's symlinked executable, producing its raw target outside the `.app` bundle. Native rendering ran, but the UI automation surface could not address the application by its bundle identity. The initially paused server therefore never received UI controls, the ordinary Python exercise received no advancing simulation data, and the 180-second watchdog cleaned up the processes.

The one narrow repair uses `Path.absolute()` for the application argument, preserving the bundle path while still making it absolute. Combined 02 then became addressable, received actual native UI interaction, and passed. This was an application-launch/addressability harness failure; it was not an Ogre/Metal, physics or Python compatibility failure. No failed check was relaxed or counted as a pass.

## Artifacts and limits

- [Combined 02 commands and exits](evidence/combined-02/run.json), [analysis](evidence/combined-02/analysis.json), [Python observations](evidence/combined-02/exercise.json).
- [UI log](evidence/combined-02/viewport.log), [camera state and accepted controls](evidence/combined-02/helper-events.log), [native message trace](evidence/combined-02/native-messages.jsonl).
- [Combined 01 failed manifest](evidence/combined-01/run.json) and [failed analysis](evidence/combined-01/analysis.json).
- Command-recorder labels `bridge-build-combined-01`, `native-combined-ui-python-01` and `native-combined-ui-python-02` retain exact build/run commands and timings.

This single combined feasibility run establishes that these native components can work together on this machine. It does not establish arbitrary package or `ros_gz` compatibility, a production bridge, general scene import, a final Rust runtime architecture, performance improvement over ROS/Gazebo, or Gazebo-equivalent sensor fidelity. Camera frames currently cross a disposable CPU/file interface; simulator, sensors and transport use native Gazebo libraries, and only the owned UI is Rust/GPUI. Earlier independent sensor and bridge repetitions remain separate evidence.
