---
status: accepted
---

# Third-party robot and world assets are fetched at build time, never vendored

A worked example that needs a robot or a track from another project does not copy those files into this repository. A package of the example's own, built by the workspace build, downloads each file from a pinned upstream commit, checks it against a SHA-256 digest recorded in the package, applies the example's patch and installs the result under `share/<package>/models`, where `model://` resolves. A missing file, a digest mismatch or a patch that does not apply stops the build with a message that names the file. The repository holds only the file list, the digests, the patch and the build rules.

The first case is the JdeRobot F1 car and its four circuits for the `end2end_control` lab, from RoboticsInfrastructure `CustomRobots/f1`. The files are GPL-3.0 and about 20 MB; this repository is `MIT OR Apache-2.0`. Vendoring them would put GPL files and their size in the repository; building the whole `custom_robots` package from source fails on Jazzy, because its manifest names dependencies that do not exist there. The owner chose the fetch in the grilling of 2026-10-28. The cost accepted is that the first build needs the network, and that the example breaks if the upstream commit disappears; the pinned commit and the digests make either failure explicit and never silent. The fetch package declares `GPL-3.0-only`, because its patch is derived from the upstream files, and the example's own program keeps the repository's licence.
