# Workspace interaction prototype

This throwaway, dependency-free browser artifact asks: **which workspace structure makes setup, execution, graph inspection and optional simulation understandable?** It uses simulated in-memory data. Nothing invokes ROS, modifies a project, installs dependencies or controls a real process. The eventual product is native Rust/GPUI; this HTML is a review aid, not its implementation or a webview proposal.

Run from the repository root:

```sh
python3 -m http.server 8767 --directory experiments/workspace-ux-prototype
```

Open <http://localhost:8767/?variant=A>. No network resources or dependencies are required. State resets on reload. The bottom switcher and left/right arrow keys change variants; arrow keys remain available to form fields and the scene.

## Three directions to review

- **A — Workbench (recommended):** persistent package tree, central graph/scene/task tabs, inspector and bottom run output. Familiar to ROS developers who use terminals and visualizers together. Risk: higher initial density.
- **B — Run ledger:** an execution table leads the screen; setup, outputs and selected-run evidence follow beneath. Strong for comparing runs and diagnosing failures. Risk: graph and spatial work get less persistent room.
- **C — Graph studio:** connected entities lead, with a narrow navigation rail and contextual inspection. Strong for live systems and externally started nodes. Risk: project setup can feel secondary.

These are three structural alternatives, not accepted designs. Their shared controls deliberately keep the comparison about hierarchy. The recommended direction does not imply user approval. Visual references are ordinary desktop development tools, run/event ledgers and node-graph inspectors. The prototype skill's three-variant comparison takes priority over building a finished product design system. No production design tokens or DESIGN.md are introduced.

## Review walkthrough

1. Start with **No simulation**. Open **Packages**, inspect the missing dependency, choose **Resolve environment**, then **Build workspace**. Open **Edit launch in editor**; the simulated handoff preserves the original file path and arguments. Start the selected launch. No robot or lesson is needed.
2. Open **Graph**. Select `/samples` (custom type available), `/vendor/events` (producer present but type unavailable) and `/battery_state` (known type but no producer). The recovery guidance must differ. Switch topic, service and action inspection; inspect QoS and the external node owner.
3. Open **Runs** and stop the owned run. The external `/lab_gateway` node remains connected. Run history retains the launch, outcome and logs. Start a new run to compare identities.
4. Choose **3D simulation**, build if needed and start. Open **Scene**. Drag to orbit, Shift-drag to pan, wheel to zoom, click the robot or a block to select. Use the camera buttons as keyboard-accessible alternatives. This canvas is a geometric visual mock, not physics or native rendering.
5. Pause simulation: the simulated clock freezes while processes remain running. Resume, then reset. Review the confirmation explaining clock reset, owned user programs stopping, recording finalization and unaffected external nodes; cancel once, then confirm. Reset is intentionally different from process stop.
6. Open **Recordings**. Choose MCAP or SQLite3, start/stop a recording, then replay it. Replay uses a separate mock domain to avoid mixing with live publishers. Stop replay. This is a proposed conflict-avoidance default, not validated bag behavior.
7. Inspect `/managed_sensor`; configure, activate, deactivate and clean up. Its lifecycle state changes independently of its process. Inspect a parameter, apply it, and try the rejected negative-rate example.
8. Open **Capabilities** to see supported-scope, missing type and unsupported feature distinctions. Expand **Prototype state** after actions and after changing layouts. Nothing shown is a native compatibility result.

## Decisions for the user

- Choose A, B, C or a concrete combination. Recommended: A's workspace and inspection layout, retaining B's run history view.
- Keep an external editor for initial source/launch editing, with package path and launch arguments visible in ROSM-2. Recommended: yes; defer a built-in code editor.
- Accept the proposed safety behavior: own only explicitly started processes; pause affects world time; reset stops owned user programs and leaves the world paused, advances the run generation to reject stale previews, finalizes recording and leaves external nodes alone; replay defaults to an isolated domain.

## Limits

Graph entities, package discovery, process states, logs, clocks, messages, lifecycle transitions, parameters, bags, capabilities and environment resolution are invented example data. The scene has no collision, dynamics, sensor generation, general asset importer or performance measurements. Paths and commands are illustrative and never executed. The build delay illustrates progress only. No persistence, real editor launch, file picker, backend, authentication or telemetry exists. The experiment proves only that the proposed interactions are reviewable.

The native feasibility experiments provide separate, narrowly scoped implementation evidence. This artifact cannot establish ROS interoperability, Gazebo-equivalent fidelity, supported packages, installation reproducibility, native GPUI rendering or release performance.

## Captured review views

The [Workbench](screenshots/A-workbench.png), [Run ledger](screenshots/B-run-ledger.png), [Graph studio](screenshots/C-graph-studio.png), and [scene inspector](screenshots/A-scene-inspector.png) captures are 1440 × 900 CSS pixels. They show initial simulated states, not successful native runs. JavaScript syntax was checked; the four captures were visually inspected. Detailed interaction review is recorded separately in the owning issue.
