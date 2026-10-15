# Investigate native TurtleBot3 simulation and GPUI integration

ID: 03
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: claimed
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

