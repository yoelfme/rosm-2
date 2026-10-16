# Native isolated ROS contexts, issue #27

Implementation commits: `1453aa6` and `01d0656`. Integration `a937636` was merged
as `2985082`. The original foundation is `9b23c91`. The [development
guide](../../development/ros-contexts.md) defines the public CLI, selection format,
failure behavior and current scope.

The selected existing native closure is Python 3.12.15, rclpy 7.1.11 and
`rmw_fastrtps_cpp` 8.4.4 on macOS arm64. The runtime lock is
`0cf97732be71b0c4801bf9317b783073d28ebd4de5b6823ea6248801a026f16b`.
No dependency environment was installed or duplicated. Both competing packages
were generated with the selected colcon/CMake/ROS generators in task-owned build
directories. The worker imports upstream rclpy and uses real Fast DDS transport.

The [archive](native-evidence.tar.gz) retains original successful and failed
observations, source/build artifacts, commands, selected inputs, handshakes,
stdout/stderr, graph/type/sample responses and final process audits. The
[artifact index](artifact-index.json) records its checksum and every archived
regular file's bytes and SHA-256. It is an integrity inventory for engineering
evidence, not a passed release-gate manifest. Extract into a new directory to
inspect the original paths. Cache bytecode is excluded; observation data is not
rewritten.

Run `python3 docs/validation/ros-contexts-2026-10-15/verify.py` to verify the
archive and every indexed regular file without extracting or executing them.

The final native suite is `attempts/test-58468-1792128361516248000/` inside the
archive, recorded at implementation `01d0656`. Its seven scenario groups passed;
the complete suite took 100.60 seconds.
Each `process-audit.json` reports no remaining task-owned processes. The previous
complete suite at `attempts/test-34803-1792128105476181000/` also passed and remains
available. The final test runs all native cases explicitly: none is a skipped
native check reported as a pass.

| Acceptance behavior | Final suite evidence | Outcome |
| --- | --- | --- |
| No-simulation native handshake, external node/topic, typed `std_msgs/String` sample, no owned run | `ordinary/` | Pass |
| Actual Python/rclpy/RMW versions, loaded RMW path, native hashes, pinned installed package records | `ordinary/ordinary/evidence/context.json`, `events.jsonl` | Pass |
| Two incompatible generated `rosm_context_interfaces/msg/Sample` versions, concurrent workers | `custom/context-v1/`, `custom/context-v2/` | Pass: v1 `{text: overlay-v1, sequence: 27}`; v2 `{reading: 27.5, labels: [overlay-v2, native]}` |
| Reverse overlay order and change domain; distinct content identities and selected support | `custom/reversed-order/`, `custom/changed-domain/` | Pass |
| Runtime lock/discovery changes produce new context identities; context/run generations stay independent | `identity/` | Pass |
| Hostile inherited ROS/Python/loader/shell inputs and cwd `rclpy.py` cannot select dependencies | `ordinary/`, `identity/` | Pass |
| Known conflict, including a newly discovered conflicting publisher in a running observer | `custom/reversed-order/`, `custom/context-v1/` | Pass: typed decode refused |
| Missing local descriptor and real publisher with an invalid native type hash | `custom/unverified-schema/`, `custom/unverified-remote-schema/` | Pass: explicitly unverified, no typed sample |
| Changed overlay cannot reuse native sample or graph state | `mutation/` | Pass: failed request plus invalidation |
| Unavailable runtime/type support, incompatible capability handshake and shadowed locked rclpy | `faults/`, `ordinary/`, `core-shadow/` | Pass: visible failure |
| Prior-generation copy of an actual native response is discarded; original response completes once | `faults/stale-native-event/` | Pass: generation 0 stale, generation 1 current |
| Worker SIGKILL fails pending subscription and invalidates only its context; another context and external peers continue | `faults/` | Pass |
| Installed runtime packages cannot claim an unrelated lock | `lock/` | Pass |

The invalid-hash peer clears the version field of its real generated native C
type hash before creating its publisher. It still uses the generated native
serializer and unmodified rclpy. The stale-event relay duplicates an actual
worker frame with the previous context generation and then forwards the original
unchanged. These are explicit boundary fault injections, not replacement ROS
implementations or invented samples. External peers are siblings of the CLI,
not processes owned by the observer. Tests check their survival before the
harness performs its own PID-scoped cleanup.

Exact final native command (from this worktree):

```sh
ROSM_NATIVE_PREFIX=/Users/yoel/Code/side-projects/rosm-2/.worktrees/native-feasibility/experiments/native-feasibility/.pixi/envs/default \
  cargo test --locked --test ros_contexts -- --ignored --nocapture
```

`ros-context-final-native-suite.log` retains the output. `ros-context-rust-tests.log`
retains the ordinary locked suite, where the native test is explicitly ignored.
`cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`,
`cargo test --locked`, and `python3 scripts/check-inputs.py` passed. Invoking the
native test without its required prefix fails visibly; the failed prerequisite
invocation is retained as `attempts/native-test-missing-prefix.log`.

Original red/repair history is preserved. `red-ordinary` rejects the then-missing
CLI. The first ordinary attempts exposed missing explicit ROS log location,
an executor bound to the wrong context, Jazzy's actual MessageInfo shape and
asynchronous node discovery. `build-attempt-1` failed because the explicitly
selected build environment omitted `ROS_DISTRO`; `build-attempt-2` passed.
`red-mutation` exposed missing loader paths in the external peer fixture;
`red-mutation-2` demonstrates the actual product bug of accepting changed overlay
identity. `red-lock`, `red-core-shadow`, `red-missing-support`, and
`red-graph-mutation` retain the respective failing behavior before each repair.
`custom-1` used an insufficient fixed discovery delay; the corrected check waits
for the actual conflicting endpoint. `red-graph-endpoints` verifies missing graph
endpoint metadata before it was implemented. Historical directory names such as
`green-ordinary-1` do not determine their result; consult their `result.json`.
Early attempts retain raw observations but do not have full source snapshots;
the final suite's execution records include committed revision and source/binary
hashes. No failed attempt is reclassified as a pass.

Limits: this contributes only the scoped C03/C14/C15 path. Full package
preparation, C01–C16 operations, independent-host LAN, GPUI, QoS coverage,
distribution/relocation, performance and G1–G7 qualification were not tested.
The installed Jazzy MessageInfo has no per-sample sender GID; graph GIDs are
retained as graph provenance only. Discovery is asynchronous and advertised
hashes are not authenticated. Installed package URL/checksum identity is not an
audit of every extracted dependency byte; selected Python/rclpy/RMW artifacts
and every selected overlay file are additionally content hashed.
