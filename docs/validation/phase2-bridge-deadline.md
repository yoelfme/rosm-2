# Native bridge completion deadline diagnosis

This work addresses [#59](https://github.com/yoelfme/rosm-2/issues/59). Original
failures remain failures. The evidence distinguishes an acknowledged publication
stall from native initialization that exhausted the first-request budget.

## Captured publication stall

At code `8d2f303357441acf8e07568205bc0ef74cfb757a`, the real GUI's request 81
acknowledged promptly but completed 2.661 seconds later, after its unchanged
2-second deadline. Native publication counters advanced; the late success was
correctly rejected. Harmonic heartbeats continued, excluding a whole-host pause.

Three instrumented GUI windows, three sequential headless startup windows, and
one/three paused native reader probes did not reproduce that stall. Those are
negative diagnostic observations, not fixes. A bounded paired Controller campaign
with **unmodified** workers reproduced it on the second pair: domain 93 request
51 took 3.293 seconds after ACK; domain 92 request 72 took 2.590 seconds. Both
sessions faulted visibly and all 14 owned cleanup receipts completed.

An external monitor read each owned guardian's request journal and automatically
sampled the exact native PID during slow requests. Both main threads spent the
entire one-second native sample in:

```
rcl_publish -> rmw_fastrtps -> DataWriterImpl -> StatelessWriter
  -> FlowControllerPureSyncPublishMode -> RTPSParticipantImpl::sendSync
  -> std::timed_mutex::lock -> condition_variable wait
```

The Python heartbeat threads were waiting for the GIL. The send-mutex holder in
one process was reader discovery opening a shared-memory port (zombie/robust-lock
handling); in the other it was a DDS event thread blocked in UDP `sendto`.
This locates the stalled native path rather than attributing it to GUI rendering,
protocol stdout, journal flushes, or unspecified host load.

The selected native source versions are Fast DDS 2.14.6, rmw_fastrtps 8.4.4 and
rclpy 7.1.11. Their pinned source explains the captured path:
[rclpy publication](https://github.com/ros2/rclpy/blob/7.1.11/rclpy/src/rclpy/publisher.cpp),
[Fast DDS flow control](https://github.com/eProsima/Fast-DDS/blob/v2.14.6/src/cpp/rtps/flowcontrol/FlowControllerImpl.hpp),
and [selected participant configuration](https://github.com/ros2/rmw_fastrtps/blob/8.4.4/rmw_fastrtps_shared_cpp/src/participant.cpp).

## Single-variable comparison and policy

The next campaign changed only the ROS adapter's publication-mode environment to
`ASYNCHRONOUS`, with the same mappings, QoS, native prefixes, domains, controller
path, deadlines, monitor and cleanup checks. Eight sessions reached live native
publication and completed 30-second windows: 1,116 acknowledged exchanges and no
post-ACK deadline. The final two sessions exhausted the existing 10-second first
request budget before any ACK. All 70 cleanup receipts completed. Thus the result
is **eight observed live windows without the reproduced stall**, not ten passed
end-to-end sessions.

The production policy is bridge-local and explicit in the retained adapter policy,
launch environment, Hello dependencies and status. Ordinary resolved ROS contexts
are unchanged. Native `published` counters mean API acceptance, not delivery ACK.
The existing finite mapping queues and QoS depths remain in force. XML/profile
and publication-mode mismatches are rejected before Hello.

Asynchronous flow control can flush small scalar batches after releasing the
writer mutex, avoiding the captured synchronous caller path. Other writer/history
locks or transport contention remain possible; the existing bounded timeout,
unknown-outcome fault and owned cleanup behavior still apply. This is not a hard
native latency guarantee or generic bulk-sensor transport qualification.

## Separate startup boundary

Concurrent sessions also reproduced a first-request timeout before ACK, while
native samples showed Python imports, dynamic-library loading and file mapping.
That is not the post-ACK publication defect and this change does not increase its
budget. [#60](https://github.com/yoelfme/rosm-2/issues/60) tracks simultaneous native
startup/readiness qualification separately. Separate Harmonic initialization failures before Hello are also retained;
retrying them does not convert the original attempts into passes. Final complete single-session workflows must be checked independently.

## Evidence and reproduction

Original artifacts are under the implementation worktree's
`target/bridge-deadline-diagnosis/`: immutable diagnostic fixtures, source and
binary hashes, GUI diagnostic summaries, `startup-repeat-01`, reader probes,
`concurrent-*-01/02`, `campaign03` (unmodified red), `campaign03-monitor` (native
stacks), and `campaign04` (single-variable comparison). The prototype Controller
example and external monitor/campaign scripts are preserved there; they are not
production commands. A parser failure in the first external monitor is retained;
the corrected monitor captured both actual publication failures.

`policy-red` failed on a mismatched runtime-prefix/lock selection;
`policy-red-02` failed the cold Harmonic handshake. Neither demonstrates the new
policy assertion. `policy-red-03` reached the real native BridgeSession and failed
`adapter_policy == expected_policy` with `AssertionError: None`, before the fix.
Its raw invocation, source hashes and cleanup receipts are retained.

The permanent native regression is
`cargo test --locked -p rosm-bridge --test native -- --ignored --nocapture` with the
explicit native inputs documented in [the bridge guide](../development/bridge.md).
It checks real Clock/Pose/IMU/Twist exchange, capacity metadata, policy provenance,
external-peer survival, producer death, reliable saturation, stale/malformed
packets, and rejected publication-mode/XML overrides. Native skips are not passes.
Focused Rust tests, bridge all-target Clippy, workspace formatting, Python parsing
and whitespace checks passed. The six native cases each passed with the final
source: the final suite's exchange, producer-death, saturation, stale-generation
and malformed cases, plus the separate `policy-green-02` publication-policy case
(including all five confirmed cleanup receipts). This is not an aggregate suite
pass. The first aggregate run exposed a test variable shadowing the physics log
handle; its failure is retained and the harness was corrected to report success
only after confirmed cleanup. The final aggregate run then failed before bridge
startup in `publication-policy-1792391188663483000/physics`: the guardian expired
its initial Hello deadline at 3.120 seconds, while the worker's two-second native
readiness wait raised `queue.Empty`. No native Ready was observed. Owned cleanup
completed with TERM escalation and no KILL. This single-session foundation startup
failure remains unresolved by the publication policy and must be addressed before
final qualification (the separate [#61 startup repair](phase2-harmonic-startup.md)
records that follow-up); it is not attributed solely to concurrent startup.

Raw results are `native-policy-suite.{stdout,stderr}`, `policy-green-02/`, and
`native-policy-final.{stdout,stderr}`. `production-candidate-provenance.json`
retains the actual base revision (`8d2f303`), dirty source hashes and binary hashes;
these runs are not relabeled as tests of a later clean commit. The bridge binary
SHA-256 is `c14b5f179267957e856bed530a26d58a5e591106e7968144bc609b5b14922d15`.
Final root workflow receipts, their tested revision and the durable archive
manifest will be added after independent validation and before worktree removal.
