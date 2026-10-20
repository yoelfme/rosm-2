# General ROS workspace experience

Status: **workflow and layout direction accepted on 2026-10-15 (workspace date)**. The user accepted workbench A with B's run-history view, the external-editor boundary, isolated replay by default and the behavior contract below. The throwaway artifact is simulated; native implementation and verification remain required.

Owner: [Prototype the general ROS workspace experience](https://github.com/yoelfme/rosm-2/issues/9). The [product charter](../../PRODUCT.md) supersedes the earlier course-first framing.

## Organizing principle

Users bring ordinary ROS projects. The experience should help them work with packages and launch configurations, manage the processes they own, inspect the connected ROS graph, and understand data and failures using familiar ROS concepts. A lesson, robot model, or simulator must not be required to make a project meaningful.

Python is the initial language priority. The UI should represent programs and ROS capabilities without making a single Python script, robot, sensor, or topic list its universal model. Services, actions, parameters, custom interfaces, namespaces, time, and communication policies belong alongside topics in the accepted foundation. The [first-release scope](first-release-scope.md) also includes recording/replay, managed-node lifecycle, and three simulation profile families; the native workbench must make those workflows available within the accepted layout direction.

When simulation or spatial data is involved, ROSM-2 owns the interactive 3D experience inside GPUI. The scene is connected to the project's state and observations. Native controls and inspection remain useful for projects without a simulated scene.

## Workflow scope

The native workbench must make generic project setup, execution, inspection, and troubleshooting concrete. Representative acceptance cases include a program without simulation, packages exchanging custom messages, an existing launch configuration, and a simulated robot. The TurtleBot3 package can supply the last example; it cannot stand in for the others.

Distinguish application-owned processes from externally discovered nodes. Stopping or resetting an owned simulation run must not imply control over unrelated systems. Preserve source code, project structure, original diagnostic details, and identifiable run history.

Use actual ROS names and types. Discover supported graph entities rather than hardcoding the TurtleBot3 topic inventory. When a capability or message definition is unavailable, keep that limitation explicit instead of presenting fabricated data.

## Accepted workbench direction

The [throwaway comparison prototype and walkthrough](https://github.com/yoelfme/rosm-2/blob/a3e2c092159f308ca96b4fa8888a931ca57fa5ee/experiments/workspace-ux-prototype/README.md) make three compositions reviewable: a workspace workbench, a run-ledger layout, and a graph-first studio. Its data, execution and geometric scene are explicitly simulated. Its source and screenshots are preserved on `prototype/workspace-ux`, outside the product branch. It is a discussion artifact for a native GPUI implementation, not an embedded browser product.

Use **A, the workbench**, retaining B's run history view: a persistent workspace/package tree, central task views, contextual inspector and run output. Graph, optional Scene, Runs and Recordings are peer views. Amendment accepted on 2026-10-19: Capabilities is no longer a peer view. It is a read-only window opened from the Help menu with the same static table and limitation phrases, because the table is fixed per build and is consulted, not worked in. The inspector and run output are collapsible with a keyboard toggle and remembered per workspace, so every region is always available rather than always mounted. A project with no simulator opens onto setup or its connected graph and remains fully useful. Setup failures link to the environment/package action; application failures link to the identified run and original diagnostics.

Keep the user's **external editor** for source and launch editing in the first release. The application opens the original file and exposes launch arguments, environment, command preview, build progress and run history. It does not rewrite a launch program into a form. A built-in code editor is deferred; it is not required to run, inspect or change supported runtime parameters.

| Workflow | Required behavior |
|---|---|
| Open and prepare | Open an existing directory in place, inspect packages, select the pinned runtime, review dependencies, build and show exact results. Merely opening a directory does not run its launch code. |
| Start and inspect | Choose launch/entrypoint and arguments, start an owned run, show pending/observed state, inspect discovered topics/services/actions, schema and QoS. Missing type support, incompatible QoS, no producer and observer disconnection have different explanations. |
| External systems | Observe an external graph without an owned run. Explicit parameter/action/lifecycle operations are available with endpoint identity visible; external processes have no Stop Run authority. |
| Simulation | Native GPUI contains the owned 3D view with orbit/pan/zoom/focus, selection and entity inspector. Sensor camera data is a separate observation; changing the user camera never changes sensor poses. Pause controls world time while user programs remain running. |
| Reset | Explain its effects, stop the selected run's owned programs and recording, confirm reset, reject stale observations, preserve history and leave the world paused with user programs stopped. Show a failed state if any step fails. External nodes remain running and their possible influence is visible. |
| Record/replay | Choose topics and MCAP or SQLite3 explicitly; show recording identity, size, duration and errors. Replay defaults to a separately identified observation domain to avoid live/replayed topic collisions. Deliberate shared-domain playback requires an explicit user selection. CLI playback keeps its normal selected environment/domain behavior. |
| Managed lifecycle | Discover state and available transitions, then show requested and observed results independently of process status. A rejected transition stays visible. |
| Run history | Preserve launch arguments, runtime/overlay identity, process outcomes, logs and bag references. Selecting a previous run shows historical evidence with a clear historical label; it does not replace live data silently. |

Initial data views include structured messages/arrays and type/QoS details, logs and diagnostic origin, parameter and lifecycle controls, an image/depth viewer with encoding/range metadata, and declared TF/point-cloud overlays in the owned scene. Retained/static data and periodic sensors use different freshness rules. Large data is sampled for preview with dropped-preview counters; recording success is measured on its separate path. No fabricated content fills a missing type, frame or producer.

All primary actions must have keyboard access, visible focus, descriptive labels and an actionable empty/error state. Respect macOS window and text-input conventions; do not hijack typing shortcuts for robot commands. Screen-reader semantics, resizing and retained panel state are acceptance work in the native implementation. Exact colors, iconography and pixel dimensions can evolve without reopening the accepted workflow.

## Implementation and evidence

The accepted behavior above supplies the native implementation contract. Pixel-level design and native accessibility/focus behavior are refined and verified during implementation without changing ownership or lifecycle semantics. Capability priorities remain those in [generic compatibility coverage](https://github.com/yoelfme/rosm-2/issues/13).

The [TurtleBot3 fixture UX study](first-lab-ux.md) remains a scoped example. Its course-specific flow and candidate screen are not the product's primary navigation. A visual prototype must use labelled simulated data and cannot establish ROS compatibility, native integration, or performance.
