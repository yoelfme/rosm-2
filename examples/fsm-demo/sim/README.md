# The three simulation configurations

One file per lab world: `empty.json`, `obstacles.json`, `corridor.json`. Each
opens its world from `worlds/` (licence: `worlds/NOTICE.md`), spawns the
TurtleBot3 Burger at the origin, runs `robot_state_publisher` as a helper and
bridges the seven topics the lab uses. Paths are relative to this folder, so the
folder works as cloned.

- `turtlebot3_burger.urdf` is the Burger description of the pinned
  `turtlebot3_description` package, expanded once with the environment's xacro
  from `examples/fsm-demo` after `pixi install`:
  `.pixi/envs/default/bin/xacro .pixi/envs/default/share/turtlebot3_description/urdf/turtlebot3_burger.urdf -o sim/turtlebot3_burger.urdf`.
  A helper reads its file as written, and the package's own file is a xacro
  whose link names carry a literal `${namespace}`.
- The `imu` mapping is declared and publishes nothing: the lab worlds load no
  Imu system, so the Burger's `tb3_imu` sensor stays silent.
- `record_topics` records `/scan` and `/cmd_vel`, which needs the package
  `ros-jazzy-rosbag2` in the environment; without it the window refuses to open
  the configuration.
- With one of these open, Start program runs the selected `tb3_avoidance_node`
  beside the world with the pre-filled argument `--ros-args -p use_sim_time:=true`,
  so the node's timers follow the bridged `/clock`.
