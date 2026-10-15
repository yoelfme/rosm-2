# Robotics learning environment

Terms used to distinguish the learning activity from the platform that runs it.

## Language

**Course lab**:
A supplied robotics exercise comprising student code, instructions, robot and world assets, and expected learning outcomes. The first course lab is the TurtleBot3 FSM exercise.

**Infrastructure probe**:
A diagnostic program that checks the lesson environment's communication, motion, sensing and timing independently of the student's exercise. Passing the probe establishes platform evidence, not completion of the course lab.

**Learning workspace**:
The application's environment for running and inspecting a robotics lesson, bringing together the 3D scene, program execution, and relevant ROS information. It is distinct from a ROS workspace directory containing packages and build outputs.

**Python tutorial compatibility**:
The ability to run a tutorial's Python program with its expected ROS behavior. Any required source, command, or launcher adaptations are part of the compatibility claim.
_Avoid_: ROS compliant, when the specific behavior and permitted adaptations are unstated.

**Tutorial coverage**:
The set of identified tutorials that pass their agreed acceptance criteria within a declared tutorial inventory.

**Simulator**:
The system that models the robot, its environment, and sensor observations over simulated time.

**Simulation time**:
The time within a simulated world, which can progress differently from wall-clock time.

**Simulation pause**:
A temporary stop in simulated progress that keeps the lesson's program alive and can be resumed.

**Lesson reset**:
A return to the world's initial state and simulation time, with the lesson's program stopped and simulation paused. It starts a new run while preserving source code and prior run logs.

**Native lesson execution**:
Running a lesson's Python program, robot communication, simulation, and interface directly on the Mac, without a Linux virtual machine or container as a runtime prerequisite.

**Reference environment**:
An independently established ROS 2 setup used to compare expected lesson behavior with the candidate environment.

**Reference profile**:
A versioned definition of the reference environment's robot, world, sensor and frame conventions. A comparison identifies its profile so an intentional adaptation cannot be confused with unchanged upstream behavior.

**Measurement frame**:
The coordinate frame at the physical location and orientation where a simulated sensor measures. Its published identity and transforms must describe that location, rather than merely match a name in a robot description.

**Gazebo-equivalent simulation**:
A simulation whose physics and sensor behavior match the chosen Gazebo reference for the course scenario, according to explicit validation criteria and tolerances.

**Interoperability**:
The ability of independently running systems to exchange ROS messages with the required communication semantics.
_Avoid_: Tutorial compatibility, when only message exchange has been demonstrated.
