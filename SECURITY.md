# Security policy

## Supported versions

ROSM-2 has no release yet. Security fixes go to the `main` branch only.

## Report a vulnerability

Do not open a public issue for a vulnerability.

Report it privately through [GitHub private vulnerability reporting](https://github.com/yoelfme/rosm-2/security/advisories/new). Give the following:

- The commit that you tested.
- The steps that show the problem.
- The effect that you expect an attacker to get.

The maintainer aims to reply within 7 days. The maintainer tells you when a fix is ready and credits you in the advisory, unless you ask not to be named.

## Scope

ROSM-2 starts and supervises processes from the ROS workspaces that you open. A workspace runs its own code with your user's permissions, as `colcon build` and `ros2 run` do. Code that a workspace you trust runs is not a vulnerability in ROSM-2. These are in scope:

- ROSM-2 runs code from a workspace before you click **Build workspace**, **Start program** or another control that runs code.
- A process that ROSM-2 owns stays alive after ROSM-2 reports that it stopped.
- A run record, a startup file or a runtime selection makes ROSM-2 read or write outside the paths that it names.
