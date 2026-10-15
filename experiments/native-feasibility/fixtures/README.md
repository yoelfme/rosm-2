# Frozen custom-interface probe, version 1

This is disposable feasibility source, not a ROSM-2 runtime or a claim of tutorial compatibility. No installed or handwritten message stand-ins satisfy this probe: build these two packages with `colcon` in the selected native Jazzy environment.

## Fixed observations

- `rosm_probe_interfaces` is an ordinary `ament_cmake` ROSIDL package. `rosm_probe_py` is a separate `ament_python` consumer package with installed console entry points and a Python launch file.
- `Packet` includes a nested `Sample`, an array of two `Sample` values, a fixed-size float array, a variable-size integer array, string arrays, and booleans. Send sequence numbers **1 through 20** after both directions and service/action endpoints are discovered. Server compares every declared field before echoing; client compares every field in all 20 responses and rejects duplicates.
- For sample index `i`: frame is `frame_i`, point is `[float(i), -float(i), i + 0.5]`, integer samples are `[i, -i, 2*i]`, and valid is `i % 2 == 0`. Packet `n` contains samples with indices `n`, `n+100`, and `n+200`; labels are `native-jazzy`, `packet-n`, and `robotica-ñ`.
- Five concurrent correlated service requests have IDs **101 through 105** and integer arrays `[id, -7, 3]`. Check the matching ID, echoed complete array, and total `id-4` for each future.
- One action has request ID **701** and **4** steps. Require accepted goal, four feedback messages with completed steps `[1,2,3,4]` and subtotals `[1,3,6,10]`, matching request IDs, succeeded status, and final total **10**.
- The server runs through the installed ordinary launch file; the client is a distinct process invoked with `ros2 run`. All topic/service/action names are relative to the declared namespace. Default reliable depth-50 topic QoS holds the fixed 20-message payload; this does not exercise the broader QoS compatibility matrix.
- Each interface CLI command has a 10-second watchdog. Each runtime attempt has an outer **30-second** observation window beginning before launch/client spawn, plus bounded cleanup. The client also enforces a 30-second ceiling and 8-second per-stage watchdogs. Timeout, early exit, missing feedback, incorrect fields, or missing evidence is failure.

## Invocation after environment provisioning

Run build from `experiments/native-feasibility/fixtures` with the selected native environment active (the root experiment records the exact provisioning command):

```sh
colcon build --base-paths src --event-handlers console_direct+
```

For each run, activate the declared environment and source the generated `install/local_setup.bash` in a fresh Bash process. Set explicit `ROS_DOMAIN_ID` and `RMW_IMPLEMENTATION=rmw_fastrtps_cpp`; the runner intentionally does not choose these for the caller. Then:

```sh
python /absolute/path/experiments/native-feasibility/scripts/custom_probe.py \
  --namespace native_probe_1 \
  --output /absolute/path/evidence/custom-1
```

Repeat once with namespace `native_probe_2` and a new output directory, from a working directory outside the build workspace. The output directory must not already exist. The runner never installs or builds; it verifies interface CLI discovery, starts only its own launch/client sessions, records exact argv and source hashes, and writes raw process logs plus `summary.json`. It sends shutdown signals only to those process groups. Treat raw exit codes separately from the explicit runtime observation result; user-requested shutdown of the server happens after the observations.

The root experiment must separately capture the build log, environment lock, native interpreter/extensions/library architectures, actual loaded RMW identifier, ordinary upstream demo evidence, and the two run summaries. This probe alone does not establish those observations or a separate-host LAN result.

## Primary API sources consulted

Context7 resolved `/ros2/ros2_documentation` but returned rolling examples. The implementation was additionally checked against these Jazzy branch sources before execution:

- [Custom interfaces](https://github.com/ros2/ros2_documentation/blob/jazzy/source/Tutorials/Beginner-Client-Libraries/Custom-ROS2-Interfaces.rst)
- [Custom action generation](https://github.com/ros2/ros2_documentation/blob/jazzy/source/Tutorials/Intermediate/Creating-an-Action.rst)
- [Python action server](https://github.com/ros2/ros2_documentation/blob/jazzy/source/Tutorials/Intermediate/Writing-an-Action-Server-Client/scripts/server_3.py)
- [Python action client](https://github.com/ros2/ros2_documentation/blob/jazzy/source/Tutorials/Intermediate/Writing-an-Action-Server-Client/scripts/client_2.py)
