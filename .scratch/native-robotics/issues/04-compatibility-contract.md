# Define the first Python TurtleBot3 compatibility contract

ID: 04
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: resolved
Assignee: yoel / coordinating agent
Blocked by: 01

## Prerequisites

[Establish the Python tutorial and TurtleBot3 lab requirements](01-tutorial-and-course-requirements.md).

## Question

What source compatibility, presentation, ROS interoperability, and simulator fidelity are mandatory for the first Python TurtleBot3 FSM milestone?

Agree permitted adaptations to student Python and the launcher, whether genuine Jazzy interoperability is required, and the minimum 3D and simulator fidelity. Exact CLI/package workflow and installation choices are owned by the learning-workflow and distribution tickets; they must honor this contract. The broader tutorial-coverage denominator and language/OS counting policy are a separate decision.

Use the requirements research to distinguish the completed student node from the upstream TODO scaffold. The validation ticket owns reference provenance, independent probes or completed reference fixtures, observable acceptance cases, and numerical tolerances.

Choose whether the first milestone requires a 3D robot/world view and Gazebo-equivalent physics and sensors, or permits a top view and simplified simulator. The subsequently resolved [native workspace requirement](13-native-ros-workspace.md) places interactive 3D inside GPUI; the validation ticket operationalizes that requirement and the architecture ticket chooses an integration using the feasibility evidence.

Resolution requires the user's choices, not an inferred acceptance contract.

## Comments

2026-10-14 charting prompt: may the first milestone use a macOS-specific simulator launcher while keeping the completed Python node's imports and ROS API calls unchanged, or must the original launch file work too? Initially unanswered; subsequently accepted below.

Accepted by the user's “yes to all three”: the first milestone preserves the completed student Python node's imports and ROS API calls while allowing a macOS-specific simulator launcher. Reproducing the original Gazebo launch file is deferred. This does not yet decide the simulator's fidelity, the exact ROS CLI/package subset, external ROS interoperability, or the tutorial-coverage denominator.

Follow-up prompts sent:

1. Is a 2D top-down view of TurtleBot3, obstacles, and lidar acceptable first, with 3D later? Recommendation: yes.
2. Should the first milestone exchange real ROS 2 messages with ordinary Jazzy nodes, using Linux only as a permitted testing reference? Recommendation: yes.
3. May the first milestone simplify physics while preserving the course's world geometry, lidar behavior, movement commands, collisions, and simulation timing, with explicitly documented approximations and exact slip/friction/noise matching deferred? Recommendation: yes.

User response: “1. 3D from the beginning; 2. Yes; 3. Require Gazebo-equivalent physics ans sensors.” The 2D-first and simplified-physics recommendations were rejected; real Jazzy interoperability was accepted.

## Answer

The first milestone has the following user-approved contract:

- Preserve the completed student Python node, including its existing imports and ROS API calls.
- A macOS-specific simulator launcher is allowed. Reproducing the original Gazebo launch file is deferred.
- Provide a 3D robot/world view from the beginning. A 2D-only view cannot satisfy this milestone.
- Exchange real ROS 2 messages with ordinary Jazzy nodes. Internal message exchange alone is insufficient evidence; the already-permitted Linux reference may be used for interoperability testing.
- Require Gazebo-equivalent physics and sensors for the course scenario. A deliberately simplified planar simulation, or deferring fidelity for noise, friction, and wheel slip, is not an accepted fallback. The chosen implementation must demonstrate equivalence to a pinned reference.

Gazebo-equivalent behavior still requires an operational test definition: model/plugin/settings provenance, required sensor outputs, contacts/dynamics, numerical or statistical tolerances, and repeatability. Those details belong to [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md); this decision does not invent them or claim bit-for-bit cross-platform identity.

Reusing native Gazebo is the first feasibility candidate to investigate under this contract and the accepted native-dependency policy. That is a planning inference, not a selected final architecture or a claim that the stack works on this Mac. If native feasibility fails, return the evidence to the user rather than substituting a 2D or reduced-fidelity milestone.

Remaining questions are explicitly owned by other tickets: reference, tolerances, and executable presentation tests in [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md); integration design in [Choose the runtime, language, simulator, and UI boundaries](06-architecture.md); exact learner commands in [Prototype the first Python robotics learning workflow](08-learning-workflow.md) and [Choose reproducible installation and dependency maintenance](09-distribution-and-maintenance.md); and long-term tutorial counting in [Define Jazzy tutorial coverage and expansion criteria](12-tutorial-coverage-and-expansion.md). Viewport placement and product ownership are now settled by [Define the native workspace and ROS-familiar experience](13-native-ros-workspace.md).

