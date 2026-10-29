# ROSM-2

Terms for the general ROS-compatible platform and the evidence used to evaluate it.

## Language

**ROS compatibility**:
The ability to use existing ROS programs, packages, interfaces, and workflows with their expected behavior within a declared support scope. Source/API, package/tooling, and communication compatibility are distinct aspects.
_Avoid_: ROS compliant, when supported behavior and permitted adaptations are unstated.

**ROS workspace**:
A directory containing ROS packages and their associated build and installation outputs. It remains distinct from the application's presentation of those projects and their running systems.

**ROSM-2 workspace**:
The application's context for working with ROS projects, running systems, and relevant observations. It can include an interactive 3D scene when the project uses one.
_Avoid_: Learning workspace, when referring to the general product.

**Run**:
An identified execution of selected ROS programs and any associated simulation, with its own state, observations, and history. A run does not inherently require a simulator or a lesson.

**Observation context**:
The selected workspace environment and connected ROS domain whose activity the application observes. It can exist without an application-owned run.

**Wiring**:
The publisher, subscriber, service and action endpoints that discovery reports between nodes and topics. Wiring says who could exchange data, not whether any moves.
_Avoid_: Data flow, when only discovery has been read.

**Data flow**:
What is measured to move over the wiring: the rate per topic and the QoS compatibility of each publisher and subscriber pair. It comes from observation, never from the wiring alone.

**Owned process**:
A process explicitly started and managed by ROSM-2 for an identified operation or run. A node's presence in the connected ROS graph does not establish process ownership.

**External node**:
A discovered ROS node whose process is not owned by ROSM-2. Explicit ROS operations on that node are distinct from authority to terminate its process.

**Run generation**:
An identified period of a run whose live observations belong to the same world/time state. Reset starts a new generation while preserving earlier history. A run or generation earlier than the current one is historical: its logs are kept and its live samples are not.
_Avoid_: Stale, expired, or a struck-through run, for a historical one.

**Managed-node lifecycle**:
A ROS node's explicit states and transitions for configuration, activation, deactivation, cleanup, and shutdown. These states are distinct from whether its operating-system process is running.

**ROS bag**:
A recorded collection of ROS messages and associated metadata for inspection and replay. Format compatibility and playback behavior are separate parts of its support claim.

**Compatibility fixture**:
A versioned program, package, or configured scenario used to test specified ROS behavior. A course exercise or tutorial can be a fixture without defining the product's scope.

**Course lab**:
A supplied robotics exercise comprising student code, instructions, assets, and learning outcomes. The TurtleBot3 FSM exercise is one candidate compatibility fixture.

**Infrastructure probe**:
A diagnostic program that checks platform behavior independently of a particular application. Passing a probe establishes evidence for the behavior it checks, not compatibility with every package or completion of an exercise.

**Python ROS compatibility**:
The ability to run Python ROS programs with their expected interfaces and behavior within a declared support scope. Required source, build, command, or launcher adaptations are part of the claim.

**Compatibility coverage**:
The set of declared ROS capabilities and representative programs that pass their agreed checks. Tutorial coverage is one part of this evidence, not its complete definition.

**Unchanged compatibility**:
A compatibility result in which the assessed source, package, or workflow needs no changes within the declared environment and variant. An unchanged source result does not imply that its build or launch workflow is also unchanged.

**Adapted compatibility**:
A compatibility result that requires disclosed changes to the assessed source, package, or workflow. It remains distinct from an unchanged result even when both satisfy the same behavioral checks.

**Tutorial coverage**:
The identified tutorials that pass their agreed criteria within a declared tutorial inventory and platform/language variant policy. A selected subset has its own explicit membership and denominator.

**Simulator**:
The system that models a robot, its environment, and sensor observations over simulated time.

**Simulation time**:
The time within a simulated world, which can progress differently from wall-clock time.

**Simulation pause**:
A temporary stop in simulated progress, distinct from stopping ROS programs.

**Simulation reset**:
A return to a declared initial world state and simulation time. Its process and data lifecycle belongs to the affected run, not automatically to every connected ROS node.

**Simulation configuration**:
The explicit file a simulation starts from, opened by the user. It is distinct from a package's launch file, which starts a launch run instead.
_Avoid_: Launch file, adapted launcher, when the opened configuration is meant.

**Helper**:
A process the simulation lease owns beside the simulator, declared in the simulation configuration, such as robot_state_publisher; it is an owned process and not a program.
_Avoid_: Program, for a helper.

**Declared model**:
A model the simulation configuration names and ROSM-2 spawns into the observed world, distinct from a model the world file itself declares.

**Bulk ring**:
A bridge mapping's ring of leased shared-memory buffers that carries samples too large for the JSON exchange, such as a laser scan or an image; only each sample's descriptor rides the exchange, and the producer never overwrites a buffer while the consumer holds its lease.
_Avoid_: Bulk buffer, for the ring; bulk message, when the descriptor packet is meant.

**Native execution**:
Running supported ROS programs, communication, simulation when used, and the interface directly on the Mac without a Linux VM or container as a runtime prerequisite.

**Reference environment**:
An independently established ROS setup used to compare expected behavior with a candidate environment.

**Reference profile**:
A versioned definition of a reference environment's workload, assets, and conventions. A comparison identifies its profile so an adaptation is distinguishable from unchanged upstream behavior.

**Measurement frame**:
The coordinate frame at the physical location and orientation where a sensor measures. Its published identity and transforms describe that location.

**Gazebo-equivalent simulation**:
Simulation whose physics and sensor behavior match a declared Gazebo reference profile according to explicit criteria and tolerances. The claim applies to the validated scope.

**Interoperability**:
The ability of independently running systems to exchange ROS messages with the required communication semantics.
_Avoid_: Package compatibility, when only message exchange has been demonstrated.

**Program**:
The user-selected entry point that an owned run starts. A program can be a script file, a `console_scripts` entry, or a launch file.
_Avoid_: Node, when the process has not started.

**Entry point**:
A declared way to start a program, found in a package's `setup.py`, its launch directory, or its install space.
_Avoid_: Executable, when the declaration is a launch file.

**Run record**:
The retained evidence of one run under its workspace, with its generations, logs and bag references. It is never deleted automatically.

**Output source**:
The origin of a line in a run's output: Program (the owned processes' stdout and stderr), `/rosout` (the ROS log topic), Simulation (the simulator backend's log), or Workbench (ROSM-2's own lines).
_Avoid_: Runtime, for ROSM-2's own lines; Runtime names the pinned ROS runtime.

**rosm2-app**:
The ROSM-2 window binary, a windowed macOS application built from the `rosm-workbench` crate. It takes one optional startup JSON path and is opened by `rosm2 open`. It has no verbs of its own.
_Avoid_: rosm2, when the window is meant; ros2, when the workbench is meant.

**ros2**:
The open-source ROS 2 command line, such as `ros2 run` or `ros2 topic list`. It runs in a terminal, including the Terminal tab of the workbench, and `rosm2` hands its passthrough verbs to it.
_Avoid_: rosm2, when the ROS 2 command line is meant.

**Console session**:
A recorded shell that the workbench opens in its Terminal tab, with the selected runtime context exported on top of the user's login shell. It is a view of the window with its own run record. It is not an owned program.
_Avoid_: Owned run, when the shell was opened from the Terminal tab.

**Command line**:
The `rosm2` executable that runs ROS 2 commands under the selected runtime context and opens the window binary `rosm2-app` with `rosm2 open`.
_Avoid_: CLI, in user-facing text.

**Passthrough verb**:
A `rosm2` verb that the command line does not know and hands to the `ros2` command line unchanged, under the selected context.
_Avoid_: Alias, which suggests a renamed command.

**Workspace environment**:
The ROS package set a ROSM-2 workspace declares in its own `pixi.toml`, solved into a prefix and a lock that the workspace's runtime selection names. It replaces the repository's pinned runtime for that workspace and gives it a distinct context ID.
_Avoid_: Pinned runtime, when the workspace declares its own packages; sandbox.

**Launch run**:
An owned run started from a launch file, in which ROSM-2 itself starts, orders, stops and records every process the launch description declares. One launch run has one run record.
_Avoid_: ros2 launch, which names the external command the run does not wrap.

**Launch description**:
The tree of actions, declared arguments, substitutions and event handlers that a launch file declares. ROSM-2 reads it from a Python file through a worker and from an XML or YAML file natively, and the supervisor executes it.
_Avoid_: Launch file, when the parsed tree is meant.

**Worked example**:
A folder under `examples/` that documents, top to bottom, how one ROS project runs in ROSM-2, with the manifest, the runtime selection and screenshots a reader needs. It is documentation only and it is not tested. A program it ships is complete and runs as written, even when it solves a course lab; the folder never holds a partly completed coursework file.
_Avoid_: Fixture, which is evidence; tutorial, which is the external guide.
