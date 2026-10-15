# Define the Python compatibility and tutorial coverage contract

ID: 04
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: claimed
Assignee: yoel / coordinating agent
Blocked by: 01

## Prerequisites

[Establish the Python tutorial and TurtleBot3 lab requirements](01-tutorial-and-course-requirements.md).

## Question

What exactly counts as a supported Python tutorial, starting with the TurtleBot3 FSM lab?

Agree permitted adaptations independently for the student Python source/imports, package/build commands, ROS CLI, launch descriptions, worlds/models, and simulator plugins. Define whether interchange with a genuine Jazzy node is required for the first milestone or a subsequent gate. Set a numerical and reproducible meaning for the eventual "majority of tutorials" goal, including the denominator, exclusions, partial support, and reference versions.

Use the requirements research to choose the first lab's mandatory behavior, debugging features, and completion evidence. A completed reference solution must be distinguished from the upstream TODO scaffold; agree how to obtain or maintain that reference without pre-solving the student's exercise.

Choose the first lab's minimum visual and simulator fidelity before the native feasibility prototype: is a top view acceptable, or is a 3D robot/world view mandatory? Which sensor geometry/noise, acceleration, collisions, and transforms must match the reference, and is a bounded planar fallback acceptable if native Gazebo cannot meet the agreed gate?

Resolution requires the user's choices, not an inferred acceptance contract.

## Comments

2026-10-14 charting prompt: may the first milestone use a macOS-specific simulator launcher while keeping the completed Python node's imports and ROS API calls unchanged, or must the original launch file work too? Initially unanswered; subsequently accepted below.

Accepted by the user's “yes to all three”: the first milestone preserves the completed student Python node's imports and ROS API calls while allowing a macOS-specific simulator launcher. Reproducing the original Gazebo launch file is deferred. This does not yet decide the simulator's fidelity, the exact ROS CLI/package subset, external ROS interoperability, or the tutorial-coverage denominator.

Next discussion, prompts sent and awaiting answers:

1. Is a 2D top-down view of TurtleBot3, obstacles, and lidar acceptable first, with 3D later? Recommendation: yes.
2. Should the first milestone exchange real ROS 2 messages with ordinary Jazzy nodes, using Linux only as a permitted testing reference? Recommendation: yes.
3. May the first milestone simplify physics while preserving the course's world geometry, lidar behavior, movement commands, collisions, and simulation timing, with explicitly documented approximations and exact slip/friction/noise matching deferred? Recommendation: yes.

These recommendations remain unaccepted. Answers will constrain the feasibility prototype and validation gates; they do not by themselves settle every remaining CLI, packaging, reference-fixture, or coverage-counting detail.

