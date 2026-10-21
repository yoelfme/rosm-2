# Reproducible installation and dependency maintenance

Status: **accepted on 2026-10-15 (workspace date); no distributable product has been qualified**. The user accepted this policy with “Yes, lets do it in that way.” Owning decision: [Choose reproducible installation and dependency maintenance](https://github.com/yoelfme/rosm-2/issues/10). This contract describes the intended first release and its implementation gates. It does not turn the native experiments into a signed installer or a compatibility guarantee.

## Distribution contract

**2026-10-18 staging amendment:** current users clone and build from source under
the [local validation policy](../development/local-validation.md). Developer ID,
notarization and hosted CI are deferred and do not block this development stage.
The following signed binary distribution contract applies when that later delivery
stage is pursued; source-build results do not satisfy its qualification checks.

Ship a native Apple Silicon GPUI application with an included `rosm` CLI and separately versioned native ROS and simulation payloads. Ordinary execution of the future prebuilt distribution requires no Linux environment, Homebrew, Conda installation, Rust toolchain, or system Python changes. Binary distribution is directly downloaded, Developer ID signed and notarized, outside the Mac App Store. Development source builds may remain explicitly unsigned; they cannot satisfy the first usable release's installation gate.

The initial online installation downloads the selected immutable payloads. The ROS payload is required for supported ROS workflows; simulation is an optional installation component, available without changing the ROS runtime. Existing cached installations and complete cached projects work offline. There is no account or cloud service requirement for local work.

| Boundary | Accepted policy |
| --- | --- |
| CPU | Native `arm64`; Intel and Rosetta are outside the initial supported platform. |
| macOS | Qualify the current stable macOS major and its immediately preceding stable major at the first release freeze. Publish the exact tested OS patch/build versions, deployment target, and hardware. A beta is experimental. A new major enters support after qualification, not on its announcement date. |
| OS floor | The older of those two qualified stable majors is the product floor. Build artifacts must target that floor and pass on it. Dependency minimum metadata cannot establish support. If a dependency cannot meet the chosen floor, replace/rebuild it or explicitly revise the support contract before release; do not silently raise the floor. |
| Python | Python **3.12** is the first supported application ABI. Each runtime pins an exact patch/build and its native extensions. The native proof used 3.12.15; a release may adopt a tested security patch without changing this minor-version contract. User/system Python is never substituted implicitly. |
| Upstream compatibility | ROS 2 Jazzy and Gazebo Harmonic are the initial compatibility families. Freeze exact artifacts rather than resolving their newest packages at installation time. |
| Build tools | Running prebuilt packages requires no compiler. Building the supported custom ROSIDL interfaces or native dependencies requires a declared Apple CLT/SDK pair plus supplied pinned build tooling. The app reports the missing prerequisite before a build. Full Xcode is a release-build/signing concern when its tooling is required, not an assumed runtime requirement for every user. |
| Hardware budget | Performance qualification initially uses the accepted M4 Max with 36 GiB RAM and the release-gate workloads. Publish the actual qualified hardware/configurations with each claim; this does not establish a universal minimum RAM/GPU specification for every Apple Silicon Mac. Lower-end machines require their own qualification before broader performance claims. |

This is a release qualification policy, not a claim that two OS majors already work. The only measured native host is an M4 Max with 36 GiB RAM running macOS 27.0.1 (26A434). Both experiment locks record `__osx=13.0`; that is solver metadata, not an end-to-end macOS 13 test. The final numeric supported-version list is a mechanical output of the release freeze and required qualification, rather than a new architecture choice.

## Immutable payloads and release identity

Keep the application, ROS runtime, and Harmonic runtime as distinct immutable artifacts. The supervisor selects compatible versions from a signed release manifest. Separate processes cross a versioned protocol boundary; they do not combine the two Python environments or load both native dependency closures into GPUI. A simulation update need not change the project's Python ABI, and a runtime update does not rewrite an active run's files.

The manifest includes the application revision, protocol version, each payload's version and digest, supported OS/architecture, exact Python and native dependency versions, build-toolchain/SDK identity, upstream source pins, package source URLs and hashes, license inventory, SBOM, required disk space, and qualification-evidence identity. The workspace records the manifest digest used by its runs. Every shipped artifact is retained for the supported release line; a channel's later changes cannot alter an existing release.

Use Pixi locks for dependency resolution and build reproduction, starting from the proven RoboStack Jazzy/conda-forge ROS closure and the separate conda-forge Harmonic closure. Treat them as inputs to packaging, not proof that the raw environments are distributable. Pin Cargo dependencies and the Rust compiler as well. The prototype's GPUI 0.2.2 artifact and Cargo lock are a reproducible starting point; a newer version needs its own toolchain and UI qualification.

The release pipeline assembles relocatable payloads, fixes native loader/resource paths, bundles notices, and then signs the final code. End-user installation must not rewrite signed Mach-O files. Verify native libraries, Python extension modules, executables, shader resources, and plugin discovery from the final layout. `pixi-pack` can supply a locked package transport mechanism; its ordinary prefix rewriting is not an accepted substitute for validating the final signed layout. If existing binary packages cannot satisfy relocation/signing, rebuild the affected native packages in the release pipeline and retain patches and source provenance. Do not require users to disable macOS security or locally repair the vendor binaries.

Store application-owned runtime versions under the user's Library application-support area, caches under Library caches, and logs under the application's log directory. A signed bundle may be installed in the user's Applications folder without administrator access. Support paths containing spaces and non-ASCII characters. Avoid global shell modifications and shared upstream log locations; the experiment's `~/.gz/rendering/ogre2.log` behavior needs an explicit packaged fix or isolated process logging implementation.

## Existing ROS workspaces and package resolution

Open an ordinary ROS workspace in place. Its `src`, `package.xml`, build conventions, and user source remain authoritative. A small ROSM-2 metadata file records runtime identity, additional dependency lock, selected overlays, assets, and launch/run settings; it does not convert the project into an application-specific package format. The manifest is explicit and reviewable, and the user chooses whether to commit it.

Resolve dependencies before a build:

1. Read package and Python dependency declarations; match available packages against a versioned ROSM-2 mapping derived from the declared upstream repositories. Show the proposed exact additions and missing dependencies.
2. Prefer packages already supplied by the selected runtime. Add supported additional native packages and wheels to a project-specific locked environment while preserving every base-runtime artifact pin and its native dependency closure, including Python/ROS ABI. Never run `pip install` into an immutable vendor runtime or shadow its tested shared libraries with a conflicting addition. An unsatisfiable addition produces a diagnostic or an explicitly new, unqualified runtime candidate requiring its own gates; it cannot mutate the existing runtime's support claim.
3. Build workspace packages through the supplied `colcon`/ament toolchain and record the resulting overlay against its runtime and toolchain identity. Preserve ordinary `build`, `install`, and `log` behavior within the declared workflow; do not reuse stale native outputs after an ABI change.
4. Select explicit underlay/overlay order for both GPUI and the CLI. Bind the ROS inspection worker to that exact runtime, overlay/type-support set and domain configuration. Separate worker contexts handle projects with competing custom interface versions. Incompatible ROS distributions, Python ABIs, native plugins or known interface-schema conflicts stop with a concrete diagnostic; they are not merged into the base runtime.

Supported source builds initially include Python packages, generated messages/services/actions and the native dependencies needed by the accepted foundation. Arbitrary C++ application stacks and arbitrary third-party simulator plugins remain separately qualified capabilities. A missing package may be added as an experimental local dependency, but its origin and unsupported state remain visible. Do not claim that every `rosdep` key has a macOS mapping. `rosdep` semantics and any ROSM-2 resolution adaptation must be reported separately in tutorial/command coverage.

Source dependencies and source distributions execute build code and require source pins, build logs, and an appropriate toolchain. They are not reproducible solely because a dependency name appears in a lock. A local workspace's generated extensions are local build products, not vendor-signed distribution artifacts. The Python/native plugin host must be qualified with the minimum entitlements needed to load them; entitlement exceptions belong in those dedicated processes rather than the GPUI application. No broad “disable library validation everywhere” policy is implied.

The shipped CLI uses the same manifests, project resolution, process supervisor, diagnostics, and logs as GPUI. An explicit activated shell or `rosm exec` context exposes the declared familiar `ros2`, `colcon`, and Python commands without replacing unrelated installations. A user-requested CLI link and copyable shell setup are available; opening the app does not edit shell startup files. Outside that context, the app must not silently intercept an existing ROS installation.

## Assets and offline operation

Built-in examples use redistributable, versioned assets with checksums, origins, license/attribution records and a complete dependency list. Downloaded models, meshes, textures, worlds and generated resources are pinned independently of runtime binaries. A model's presence on a public asset server is not permission to redistribute it.

The first installation and uncached dependency/asset acquisition require network access. Before preparing a project for offline use, verify that its selected runtime, packages, build inputs when needed, and transitive assets are cached. Show missing resources and their sizes before attempting a run. A cached model referring to an uncached texture is not offline-ready. No implicit replacement geometry or reduced sensor configuration is allowed to conceal missing assets.

Support exporting/importing a verified cache manifest and the redistributable payloads it identifies. Credentials and private package URLs with embedded secrets must not enter that export. Private or nonredistributable assets remain user-provided and explicitly incomplete in an export. Offline use covers the material already available, not arbitrary new package resolution or online remote peers.

## Installation, updates, recovery and removal

Use a signed/notarized disk image for the application, with verified versioned payload downloads from the release manifest. Check OS/architecture, permissions and free disk space before staging. Report compressed download, installed, and temporary peak-space estimates; do not use the experiment's 6.2 GiB working directory as a fixed product requirement. A failed download, checksum, extraction, signature or readiness check leaves the previous working installation selected.

Stage updates side by side and run a smoke check before atomically selecting a new compatible set. Updates are offered explicitly; active runs keep their original versions until they end. Preserve at least the previous known-good application/runtime set and every version pinned by a retained project/run until the user chooses removal. Major format or ABI migrations create a recoverable copy of application metadata and explain when project outputs must be rebuilt. User source, bags and other user data are not rewritten to make rollback possible.

Repair verifies the selected manifest, installed code/resources and signatures, then restores the exact damaged artifact. It does not resolve newer packages as a side effect. Interrupted staging directories can be discarded only after confirming no active process owns them. A version removed upstream remains recoverable from the project-managed release archive while it is supported; revocation or a serious vulnerability can block a new launch with an explanation and an upgrade path.

Uninstall distinguishes the app, CLI integration, runtime payloads, caches, preferences and run records. Removing the app alone leaves user workspaces, source, bags and exported artifacts intact. A cleanup action previews application-owned data before removal. Do not delete other tools' caches or the user's global ROS/Gazebo data.

## Redistribution and release records

Each candidate release includes an artifact-level SPDX or CycloneDX SBOM, bundled license texts/notices, source/provenance records and an asset manifest. Review every transitive native/Python/Rust package, shader, font, model, texture and plugin. Check the exact shipped binary and linked dependencies, including optional codecs, rather than assuming the top-level project's license covers its closure. Complete any applicable attribution, source distribution, modification or relinking obligations before publishing the artifact. A dependency with unresolved redistribution rights is a release blocker, not a waived runtime warning.

The GPUI 0.2.2 crate declares Apache-2.0 and Gazebo Sim's upstream license is Apache-2.0. Those facts do not complete the closure's license review or choose ROSM-2's own source license. The project can keep its current private-source posture while this architecture is implemented; any public source release and its license require a separate owner decision before publication, without blocking the planning of this binary distribution contract.

Use Developer ID signatures, hardened runtime where required, secure timestamps and notarization for distributed executable code. Scope and document entitlements. Staple supported deliverables and test first launch with Gatekeeper/quarantine preserved, including the offline case. Signing account/certificates, notarization credentials and protected release automation are implementation prerequisites; this plan does not create accounts or authorize a public release. Apple notarization is not a substitute for functionality, dependency provenance or a completed license review.

## Maintenance policy

The first maintained line remains on Jazzy, Harmonic and Python 3.12 unless a separately reviewed migration changes that contract. Monitor upstream advisories and release feeds for ROS/RoboStack, Gazebo, GPUI, Python, Pixi, Rust and transitive dependencies. Run a weekly candidate-resolution/build check without changing any published manifest. Review normal updates monthly and qualify a patch release when useful. Triage security-relevant upstream reports promptly; do not publish a candidate with an unmitigated known release-blocking vulnerability. This cadence is a project policy, not a staffed incident-response SLA.

For each change, produce an exact dependency/SBOM diff, explain removed or newly adapted capabilities, and rerun the affected behavior cases. Every release candidate runs the full first-release acceptance suite, independent Ubuntu/Jazzy LAN interoperability, the declared three simulation profiles, packaging/recovery tests and OS/hardware matrix. Performance is measured against the same versioned workloads and settings; a backend update cannot lower resolution or change noise to pass unnoticed. An ordinary application-only change still needs runtime smoke tests and the full release gate before promotion.

Retain old manifests, qualification records and downloadable supported artifacts. Announce a support-floor or ABI change before removing support. Review the next ROS/Gazebo generation at least twelve months before the earliest end of support in the selected compatibility families, and publish a migration or end-of-support plan at least six months before that date. Upstream currently lists both Jazzy and Harmonic through May 2029; that is not a promise that ROSM-2 itself is staffed or funded through then.

## Gates that remain implementation work

The planning decision is the policy above. Completion of Wayfinder must not be reported as completion of these future release checks:

| Release check | Required evidence |
| --- | --- |
| Clean machine | Install and run the accepted prebuilt no-simulation and simulation fixtures on both supported OS majors with no developer environment, global Python, Homebrew or prior cache. |
| Native code packaging | Inspect architecture, deployment targets, loader paths, resources and signatures of the final artifacts; run from a different user's path, paths with spaces/non-ASCII text, and the intended application/payload locations. |
| Custom workspace | Fresh supported Python + custom-interface workspace builds with declared CLT/SDK; generated type support loads in the signed Python host; GPUI and CLI agree on graph, environment and run identity. |
| Gatekeeper and offline | First launch after an actual quarantined download, notarization/signature validation, fully cached offline launch, and a precise missing-resource failure with network disabled. |
| Transaction and repair | Interrupted download/extraction/update, disk-full handling, corrupt artifact repair, failed smoke check rollback, app/runtime compatibility rejection and active-run version retention. |
| Removal and coexistence | Remove the app and selected owned data without altering another ROS/Python installation or user source/bags; verify shell files and global developer selection remain unchanged. |
| Governance | Complete license/asset review, published notices/SBOM, pinned build inputs, retained artifacts, protected signing process and exact supported-platform manifest. |

Failure requires correcting the candidate or explicitly revising its stated scope before release. It does not justify silently relabeling an untested configuration as supported.

## Evidence and source notes

Retrieved **2026-10-16 UTC** (2026-10-15 in the workspace's America/Guatemala timezone). External sources support facts; choices and cadences above are accepted ROSM-2 policy.

- [Native Python feasibility](https://github.com/yoelfme/rosm-2/blob/08d7999828e10db46d5f4c305de04a9326ad68ee/experiments/native-feasibility/RESULTS.md) and [native graphics feasibility](https://github.com/yoelfme/rosm-2/blob/08d7999828e10db46d5f4c305de04a9326ad68ee/experiments/native-graphics/RESULTS.md): separate successful native environments on one host, exact locks, scope limits and retained failures. Neither tested a signed distributable or older OS.
- [Pixi integrity documentation](https://github.com/prefix-dev/pixi/blob/main/docs/security.md): locked registry artifacts are checksum-checked; source dependencies require a separate trust/provenance treatment. [Environment cache documentation](https://github.com/prefix-dev/pixi/blob/main/docs/workspace/environment.md) identifies configurable caches. These facts support the locked-input/cache strategy, not a completed installer.
- [pixi-pack README](https://github.com/quantco/pixi-pack/blob/main/README.md): packs can be generated for a selected target platform and unpacked without the original development environment. The target must match, and source-distribution limitations remain. The final macOS signing/relocation design still needs the gates above.
- [Apple notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [custom workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow), and [Developer ID distribution](https://developer.apple.com/developer-id/): executable signing, hardened runtime, timestamps, notarization and the developer-account prerequisites. This plan requires qualified final artifacts, not an assumption that Conda relocation preserves signatures.
- [GPUI crate 0.2.2](https://crates.io/crates/gpui/0.2.2) and [Gazebo Sim license](https://github.com/gazebosim/gz-sim/blob/gz-sim8/LICENSE): top-level artifact/license starting points. GPUI's exact locally downloaded published manifest declares Apache-2.0; the dependency/asset audit is still outstanding.
- [REP-2000 Jazzy section](https://github.com/ros-infrastructure/rep/blob/master/rep-2000.rst#jazzy-jalisco-may-2024---may-2029) and [Gazebo release table](https://gazebosim.org/docs/harmonic/releases/): upstream compatibility/lifecycle context. macOS arm64 support must be established by ROSM-2's own package/runtime evidence; middleware support in an upstream table does not confer a platform guarantee.
