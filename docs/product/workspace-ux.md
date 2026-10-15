# General ROS workspace experience

Status: product scope for a forthcoming prototype; no screen layout or implementation is accepted here.

Owner: [Prototype the general ROS workspace experience](https://github.com/yoelfme/rosm-2/issues/9). The [product charter](../../PRODUCT.md) supersedes the earlier course-first framing.

## Organizing principle

Users bring ordinary ROS projects. The experience should help them work with packages and launch configurations, manage the processes they own, inspect the connected ROS graph, and understand data and failures using familiar ROS concepts. A lesson, robot model, or simulator must not be required to make a project meaningful.

Python is the initial language priority. The UI should represent programs and ROS capabilities without making a single Python script, robot, sensor, or topic list its universal model. Services, actions, parameters, custom interfaces, namespaces, time, and communication policies belong alongside topics in the accepted foundation. The [first-release scope](first-release-scope.md) also includes recording/replay, managed-node lifecycle, and three simulation profile families; the prototype must make those workflows reviewable without assuming an accepted layout.

When simulation or spatial data is involved, ROSM-2 owns the interactive 3D experience inside GPUI. The scene is connected to the project's state and observations. Native controls and inspection remain useful for projects without a simulated scene.

## Prototype scope to review

The prototype should make generic project setup, execution, inspection, and troubleshooting concrete. Representative review cases should include a program without simulation, packages exchanging custom messages, an existing launch configuration, and a simulated robot. The TurtleBot3 package can supply the last example; it cannot stand in for the others.

Distinguish application-owned processes from externally discovered nodes. Stopping or resetting an owned simulation run must not imply control over unrelated systems. Preserve source code, project structure, original diagnostic details, and identifiable run history.

Use actual ROS names and types. Discover supported graph entities rather than hardcoding the TurtleBot3 topic inventory. When a capability or message definition is unavailable, keep that limitation explicit instead of presenting fabricated data.

## Decisions still open

Package/build and environment setup, launch editing, external editor integration, graph navigation, specialized viewers, process ownership controls, screen composition, and shortcuts need a reviewable prototype and user feedback. Capability priorities come from [generic compatibility coverage](https://github.com/yoelfme/rosm-2/issues/13).

The [TurtleBot3 fixture UX study](first-lab-ux.md) remains a scoped example. Its course-specific flow and candidate screen are not the product's primary navigation. A visual prototype must use labelled simulated data and cannot establish ROS compatibility, native integration, or performance.
