# Investigate native TurtleBot3 simulation and GPUI integration

ID: 03
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: resolved
Assignee: yoel / simulation-gpui research agent
Blocked by: none

## Research context

Branch: `research/simulation-gpui`
Planned report: `docs/research/simulation-gpui.md`
Working checkout: `.worktrees/simulation-gpui/`
Publication: local only; no Git remote configured.

## Question

What native macOS simulation and rendering approaches could run the TurtleBot3 FSM lab with a GPUI interface, and what fidelity or compatibility would each give up?

Inspect the lab's three SDF worlds, TurtleBot3 Burger model and sensor assumptions, Gazebo Harmonic launch/bridge dependencies, and upstream macOS support. Compare retaining a native simulator backend, a bounded Rust simulation for this lab, and a replaceable backend boundary. Distinguish original launch/plugin fidelity from equivalent observable robot behavior.

Verify what GPUI actually provides for rendering, background work, embedding or displaying a simulation viewport, and packaging on macOS. Identify any separate 2D/3D rendering, physics, sensor, asset-loading, or licensed asset dependencies. Check whether a simple planar world is enough for this first lab without presenting it as general Gazebo compatibility. Note license and redistribution constraints from primary sources.

Deliver one cited report with alternatives, minimum required observable semantics, integration risks, and small experiments needed to test feasibility. Performance and installability remain unmeasured; do not implement a prototype or claim a speedup.

## Answer

Resolved 2026-10-14 as documentary research. Native Gazebo remains a candidate, but the exact Mac/server/GPU-lidar combination is unverified; replacing its GUI does not remove the lab's sensor renderer dependency. A bounded planar Rust simulation can represent the lab's simple geometry, while accepting explicit differences in assets, plugins, physics, and sensor behavior. A backend interface does not erase those differences.

GPUI supports a direct canvas for a top view. Its inspected external surface path has specific pixel-format requirements, so an embedded 3D viewport requires a separate integration experiment. The report pins inspected sources, distinguishes upstream Burger assets from the unpinned course-installed version, and records fidelity, licensing, packaging, and maintenance questions. No build, sensor run, or performance result is claimed.

Evidence: [Native TurtleBot3 simulation and GPUI research](../../../.worktrees/simulation-gpui/docs/research/simulation-gpui.md).

- Branch: `research/simulation-gpui`
- Commit: `00581535821a3fa61aa5b7bbc64357a7f9c80790`
- Report: `docs/research/simulation-gpui.md`
- Publication: retained locally because no Git remote is configured; no PR or merge.

The follow-up decisions are captured in the compatibility, first-environment, architecture, validation, and distribution tickets. [Prove the first native Python, simulation, and GPUI path](11-native-feasibility-prototype.md) now requires actual runtime evidence before the architecture is finalized.

## Comments

Subsequent user decision: [Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md) requires 3D immediately and Gazebo-equivalent physics and sensors. The report's planar alternative remains historical research evidence; it is not an approved first-milestone fallback. Native Gazebo is the first candidate to investigate, with runtime and viewport feasibility still unverified.

