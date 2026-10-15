# Validation evidence and current scope

The [product charter](../../PRODUCT.md) defines a general-purpose native ROS environment for macOS, built with Rust and GPUI. Ordinary ROS packages and workflows determine its compatibility coverage. Tutorials, coursework and TurtleBot3 are test fixtures, not the product's organization or first milestone.

The dated reports below preserve measured Linux reference evidence. Their historical next-step recommendations and course-first planning assumptions do not supersede the current charter or [general compatibility coverage decision](https://github.com/yoelfme/rosm-2/issues/13). Their original files, raw observations and checksums remain unchanged.

| Evidence | What it establishes | What it does not establish |
| --- | --- | --- |
| [Pinned Jazzy/Harmonic reference](reference-2026-10-15/README.md) | Reproducible Linux package/assets reference, 18 TurtleBot3 trials, observed ROS topics and a process/pause/reset check. | Native macOS execution, broad ROS package compatibility, GPUI integration, performance improvement or statistical equivalence. |
| [Corrected sensor-frame profile](sensor-frames-2026-10-15/README.md) | Local measurement-frame consistency, actual TF lookups and retained readers, motion in three fixture worlds, and a separate stop/reset/resume observation. | Complete world/odometry alignment, general-purpose workspace lifecycle behavior, native simulation or a completed user FSM. |

The [fixture validation study](../product/first-lab-validation.md), [topic coverage](../product/first-lab-channels.md) and [UX study](../product/first-lab-ux.md) retain useful scenario-specific decisions. They do not restrict the product to twelve topics, impose a course-oriented UI, or defer camera, navigation, other language or hardware workflows by default. Reset decisions concern the selected run's owned processes and world; unrelated ROS processes are outside that operation.

Additional reference-calibration instrumentation and pilot analysis were exploratory work. The proposed 188-run calibration batch was not started. Completing that batch or obtaining a finished student FSM is not a prerequisite for general native workspace development. Any future fixture-equivalence claim still needs declared metrics, sufficient evidence and frozen comparison criteria; an inconclusive comparison cannot be reported as a pass.

Native package/build/launch workflows, graph and communication behavior, type support, application lifecycle, integrated 3D and performance require their own evidence. The product roadmap and compatibility decisions determine which capabilities must pass for a particular release. Success on one robot or tutorial does not establish broad ROS compatibility.
