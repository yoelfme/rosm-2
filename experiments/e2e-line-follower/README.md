# line_follower (lap gate evidence, #231)

Throwaway red-line follower: reads `/f1/camera/image_raw` (reliable), steers on
the red line's centroid, publishes `/f1/cmd_vel` inside the dataset's range
(v 4–5 m/s by default, parameter `v_max`; |w| ≤ 2.5 rad/s) and exits after one lap measured on `/f1/odom`.
Not part of the example. To start it from Packages, copy it into the
workspace (the window's scan skips a symlinked package):
`cp -R experiments/e2e-line-follower examples/e2e-pilot/ws/src/line_follower`
(do not commit the copy), restart the window so it prepares the workspace again,
Build, select `follower`, Start program.

Exit 0: `LAP sim=<s>`. Exit 2: `STUCK`, `ROLLED` (|roll| > 0.6 rad) or `NO LAP` within 600 s of simulation time.
