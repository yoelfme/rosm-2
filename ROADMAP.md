# Implementation roadmap

Status: **accepted on 2026-10-15 (workspace date)** with the final specification and handoff. Its underlying scope, architecture, release gates, workspace UX and distribution contracts are accepted. The owning decision is [Agree the implementation specification and phased roadmap](https://github.com/yoelfme/rosm-2/issues/11). This document sequences implementation outcomes; it records neither implementation progress nor release passes.

Build a general-purpose ROS-compatible macOS platform: a Rust application with its own GPUI workbench, native Python/Jazzy execution, and integrated interactive 3D using native Harmonic dependencies. An ordinary project without simulation is an equally valid workflow. Tutorials, coursework and named robots supply evidence, not the product's organizing structure.

**2026-10-18 development amendment:** use source builds and local checks for the
current stage. Developer ID signing and hosted CI are deferred rather than Phase 1
blockers. See the [local validation policy](docs/development/local-validation.md).
The independent LAN and future binary-release qualification requirements remain.

## Contract and dependency rules

Read this roadmap with [SPEC.md](SPEC.md). Detailed requirements remain in the accepted [first-release scope](docs/product/first-release-scope.md), [runtime architecture](docs/product/runtime-architecture.md), [workspace experience](docs/product/workspace-ux.md), [release gates](docs/product/release-gates.md), [distribution policy](docs/product/distribution.md) and [coverage accounting](docs/product/compatibility-coverage.md). Their case definitions and thresholds apply without being duplicated here.

The phase numbers express dependency and claim boundaries, not dates or staffing estimates. Begin independent work in parallel when its inputs are available. In particular, reference construction/calibration and packaging qualification start early; the Python and simulation capability streams run alongside each other after the common core is usable. No course deadline, delivery date or team capacity is assumed.

The existing [native experiments](docs/validation/README.md) establish bounded feasibility on one host. Their code and locks are inputs to engineering, not production components accepted without review. Separate-host LAN interoperability, signed relocation, exceptional worker cleanup, general asset loading and release performance remain unpassed implementation gates.

| Phase | Required inputs | Outcome that permits the next claim |
| --- | --- | --- |
| 1. Foundation and early risks | Accepted contracts and preserved experiment evidence | Reproducible foundation plus explicit results for the highest-risk native integration assumptions; reference fixtures ready for calibration. |
| 2. Native workbench integration | Phase 1 runtime/protocol and ownership foundation | Useful no-simulation and simulation workflows share the real native core and owned GPUI experience. |
| 3. Python and ROS foundation | Phase 2 common core; native environment and LAN qualification path | Complete accepted Python/package/CLI/inspection breadth and independent interoperability evidence. |
| 4. Generic simulation and fidelity | Phase 2 common core; reference fixtures and frozen calibration registration | All declared descriptions, simulation configurations, sensor/command mappings and fidelity cases pass. |
| 5. First usable release qualification | Phases 1–4 and final immutable release artifacts | All G1–G7 pass together for the published support scope. |
| 6. Broader measured compatibility | Qualified foundation and each cohort's prerequisites | Separately named language, package, network and hardware support backed by evidence. |

An engineering build from Phases 1–4 may be useful and may be described by its exact tested subset. It is not the first usable general ROS release. That milestone includes all accepted foundation capabilities and all three simulation families.

<a id="phase-1"></a>

## Phase 1 — Establish the foundation and test the early risks

Create the production Rust workspace, pinned toolchain and dependency inputs, versioned worker protocol, shared run/observation identity model and evidence schema. Preserve separate native ROS and Harmonic closures. Implement enough supervision to launch real workers, correlate requests, retain original diagnostics, reject incompatible handshakes and clean up owned descendants. Begin the manifest and evaluator implementation with missing, corrupt and incomplete evidence treated as blocked rather than passed.

Run four concrete tracks from this foundation:

| Track | Required result and retained evidence |
| --- | --- |
| Native packaging | Assemble the development app/runtime and both native payloads in the intended layout. Prove unsigned development relocation, resource/plugin discovery and generated custom-interface loading. Exercise different user paths, spaces and non-ASCII paths. Retain source/artifact digests, loader checks, commands and logs. Developer ID, signed-host custom-interface qualification and entitlements are deferred to binary distribution; this development evidence does not pass G1. |
| Independent LAN | Establish the separate Ubuntu 24.04/Jazzy/Fast DDS peer with independently generated custom interfaces. Run a bidirectional standard/custom topic, service and action subset and the same-domain positive/different-domain negative controls. Record network/discovery configuration, host identities and raw results. Then grow this harness to the complete I01–I06 matrix. Docker Desktop NAT does not substitute for this host. |
| Exceptional cleanup | Kill the UI and supervisor during startup, operation and reset. Verify owner-loss detection, owned descendant termination, pending-request failure, stale-data invalidation and preservation of external peers. Keep process inventories and deadlines. Ordinary window close alone does not resolve the prototype's surviving-helper risk. |
| Independent reference | Construct W1/W2/J1/J2/P1/P2 from the accepted profile requirements, including complete assets, effective native rates, solver/controller configuration and independent analytic oracles. Freeze construction inputs before reference calibration. Implement the required provenance, registration and analysis path; retain unsuccessful trials too. |

Exit this phase with a reproducible foundation and a reviewed result for each early risk. The scoped development packaging and independent LAN proofs must pass before broadening their dependent integration claims. Retain passing local checks for the reviewed revision; hosted CI is optional at this stage. An unavailable peer remains a visible implementation dependency. Signing and qualified release OS prerequisites belong to the deferred binary-distribution work. Record these boundaries on GitHub and continue independent work rather than substitute weaker evidence. A technical failure calls for a bounded repair/rebuild experiment. If the accepted architecture or platform floor cannot satisfy its contract, return with the failing evidence for an explicit decision before changing that contract.

Reference calibration can continue during Phases 2–3. It must finish, with the required owner and independent reviewer approvals, before Phase 4's held-out candidate fidelity validation.

## Phase 2 — Deliver the native workbench end to end

Implement the accepted workbench composition in GPUI: workspace/package navigation, peer Graph and optional Scene views, contextual inspection, runs, recordings, capabilities and original output. Use the user's external editor. Connect the same environment resolution, build, supervisor and diagnostics to the application and included CLI.

Complete two connected paths through real components:

- Open an ordinary multi-package workspace without a simulator, prepare and build its supported dependencies, launch Python programs with custom interfaces, inspect their actual graph/messages and stop only the owned run. Observe separately started nodes without creating a fictitious owned run.
- Open a declared simulation project, show the simulator's authoritative scene and live entity transforms in the owned viewport, interact through the application camera, inspect entities and sensor data, and exercise confirmed pause/resume/reset. Preserve the distinction between sensor cameras and the user's camera.

Replace the experiment's disk-polled frames and disposable bridge with the accepted bounded transport/lease and typed bridge boundaries. Add presentation measurement hooks now. Exercise resize, hidden/zero-sized views, stale generations, picking, backpressure, child failure and reset failure before expanding workloads. Complete the independent supervisor/worker owner-loss path, not only UI-driven teardown.

Exit with repeatable evidence for both paths, real diagnostics, bounded queues/memory and correctly separated process, simulation, lifecycle and observation states. Validate the workbench's keyboard/focus, resizing and accessibility behavior as native features. A mockup or a hardcoded robot scene cannot satisfy this increment. If copied frame transport cannot meet the accepted workload, investigate the already allowed shared-surface optimization behind the same ownership contract; lowering fidelity or presentation gates is not an automatic fallback.

## Phase 3 — Complete the Python and ROS foundation

In parallel with Phase 4, implement and validate the full C01–C16 and I01–I06 contracts. Cover supported workspace/overlay builds, standard and generated interfaces, node/executor behavior, graph/names, QoS, services/actions, parameters, launch, time/TF, lifecycle, recording/replay in both formats, native inspection, failure recovery and exact declared CLI variants. The required native dependencies of these Python workflows remain included.

Keep the no-simulation project independently useful. Test ordinary upstream package workflows and the negative/boundary cases, not only application-authored examples. GPUI and the activated terminal must agree on environment, domain and observations. Source, build and launch adaptations remain separately reported.

Exit with all required cases for this stream passing on the candidate, including the full separate-host LAN matrix and independently launched local peers. Preserve immutable case manifests, raw traces, command/exit records and a capability report. Review the selected tutorial tasks and variants against the pinned ledger; neither the 24-page review set nor the 113-exercise catalog is automatically a pass requirement or an earned pass count.

Unresolved native dependencies, unknown custom types and unsupported behavior remain visible. No silent package exclusion, substituted message schema or narrowed command set can make the foundation complete.

## Phase 4 — Complete generic simulation, sensors and fidelity

In parallel with Phase 3, complete the accepted URDF/Xacro/SDFormat feature and asset subset, named systems and materially different W1/W2/J1/J2/P1/P2 configurations. Derive visualization entities and resources from simulator truth. Complete typed, stamped, frame-aware sensor and command mappings across the separate native closures, with bulk data and recording independent of the viewport's lossy preview path.

Follow the release-gate calibration sequence: construct and freeze profiles; register engineering limits; run reference-only pilots; select justified margins and sample sizes; obtain the stated owner/reviewer approvals; publish the immutable registration; then evaluate fresh held-out native/reference trials. Candidate results cannot determine their own acceptable margins. A missing margin, failed assumption or inconclusive comparison blocks that claim.

Exit with G4's deterministic and statistical requirements passed for every required configuration, plus owned interaction and diagnostics across the same scenes. Exercise the accepted presentation/RTF/feedback/resource workloads while all required sensors, bridges, noise and recording are active. Keep individual configurations separate from the combined soak. A smooth viewport cannot establish correct sensors, and a successful low-resolution probe cannot stand in for the declared workload.

If a required system or setting is unsupported, repair its implementation or present the exact incompatibility for a reviewed contract change. Do not replace physical dynamics, reduce sensor resolution or remove the failing configuration without such a decision.

## Phase 5 — Qualify the first usable general ROS release

Freeze the candidate application, protocol, native payloads, source/dependency/toolchain inputs, assets, SBOM and evidence index. Derive the exact supported stable macOS majors and builds through the accepted freeze/qualification policy; test them rather than infer support from solver metadata. Performance claims initially cover the accepted M4 Max/36 GiB profile and its declared workloads.

Run all **G1–G7** against the release artifacts: clean native installation and builds; complete Python/package/CLI semantics; independent interoperability; every simulation/fidelity configuration; the native experience; performance/stability; and recovery/evidence integrity. Complete the signed/notarized distribution checks, quarantine/offline first launch, cached projects, interrupted staging, repair, rollback, active-run version retention, coexistence and removal. Complete redistribution obligations and protected signing/release records before publication.

The aggregate evaluator must reject a release pass if any required case is not tested, partial, blocked, inconclusive or failed. Retain failed attempts and their relationship to subsequent candidate revisions. Publish capability/package claims, adaptations, qualified host/peer profiles and tutorial accounting separately. No Rust speedup claim follows from merely meeting these gates.

Exit with an auditable, reviewable release candidate satisfying the entire accepted first usable scope. Production publication remains a separate authorized release action. A reduced experimental build does not acquire the first usable claim by being downloadable.

## Phase 6 — Expand compatibility through named cohorts

The accepted order after the foundation is:

1. **Local C++ and mixed-language package workflows.** Qualify a native compiler/runtime and generated type support against the same package, run and graph models. Expand the mixed-language tutorial variants and selected native package closure; external C++ interoperability from the first release is not evidence that local builds work.
2. **Additional clients and ecosystem packages.** Qualify an upstream Rust ROS client through its own language/provider conformance cases. In a separate stream, qualify named Nav2, `ros2_control` and MoveIt cohorts with their actual dependencies, plugins and robot configurations. Order each cohort by its package prerequisites; build its advanced UI affordances around demonstrated workflows. Do not claim an entire stack from one successful executable.
3. **Broader distributed and hardware use.** Add independently qualified middleware peers, discovery/network/security profiles, direct hardware drivers, additional sensors/plugins/simulators and platforms. Each extension declares its new inputs and gates and preserves existing qualified behavior.

This ordering defines the route without promising that all future ROS facilities will be implemented in one release. Every cohort needs a bounded scope and evidence before its support claim. Additional clients retain upstream programming interfaces; the private application protocol does not become a mandatory user API. A stable public plugin ABI, arbitrary plugin support and an all-Rust dependency tree are not prerequisites inherited from this roadmap.

The broader tutorial goal remains 57 unchanged full-page passes of the pinned 113-exercise catalog under its declared task/variant policy. Report adapted, partial, blocked and untested results separately. Advancing that ledger never replaces capability-specific evidence.

## Next implementation session and GitHub handoff

The specification and roadmap are accepted. Begin implementation with Phase 1. The handoff is concrete:

1. Read [SPEC.md](SPEC.md), the accepted contracts and the [GitHub map](https://github.com/yoelfme/rosm-2/issues/1). Check the current branch/worktrees and evidence revisions before reusing experiment files. Preserve research/prototype provenance and global toolchain settings.
2. Open the implementation work on GitHub and create bounded issues for the shared native foundation, development relocation proof (with signed qualification deferred), independent LAN harness and reference fixture/registration pipeline. Use verified issue URLs and native dependency relationships. Each issue names its accepted contract, gate/case IDs, required evidence and precise exit condition. The cleanup proof belongs to the shared supervisor foundation, not a deferred polish ticket.
3. Implement the shared runtime/protocol/supervisor foundation first. Run a real minimal worker with a version handshake, request correlation, process inventory and injected owner loss. Attach reproducible commands and observed outcomes to its GitHub issue before claiming it complete.
4. Start the independent packaging, peer and reference tracks as their inputs become available. Establish access to the actual LAN host when required. Obtain signing prerequisites and OS qualification machines when the deferred binary-distribution stage is pursued. Record missing access as an issue dependency; do not claim its check passed or block unrelated implementation work.
5. Carry the proven foundation into the two Phase 2 workflows, then progress the parallel Python and simulation streams. Create later issues from the accepted phase contracts as their prerequisites become concrete; preserve the gate dependencies through final qualification.

GitHub Issues remains the canonical source for assignments, work status, blockers, review and evidence links. Keep planning decisions separate from implementation issues. This roadmap and the specification are versioned contracts, not local task/status trackers; do not maintain duplicate checklists of live issue states here. When a change affects accepted scope, architecture, UX, distribution or acceptance thresholds, record the decision and update the relevant contract explicitly. Ordinary implementation details that preserve those contracts do not require another product planning round.
