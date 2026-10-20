# Bounded Harmonic initialization (#61)

This repair separates native startup from live health. It does not alter the
publication-policy repair for [#59](https://github.com/yoelfme/rosm-2/issues/59),
raise live operation deadlines, or qualify simultaneous sessions tracked in
[#60](https://github.com/yoelfme/rosm-2/issues/60).

## Original failures and measurement

Two native bridge-check attempts failed before the physics worker's Hello:
`bridge-deadline-diagnosis/policy-red-02` and
`bridge-evidence/publication-policy-1792391188663483000`. In the latter, the guardian
invalidated at 3.120 seconds (about 3.006 seconds after worker spawn); the worker's
`native_ready.get(timeout=2)` raised `queue.Empty`. No native Ready was observed.
Owned cleanup completed with TERM and no KILL. This followed five sequential
native cases; it cannot honestly be dismissed as concurrent-load-only failure.
The earlier attempt observed native readiness at worker-relative 1.658 seconds,
but the total interpreter/payload/native initialization still missed the guardian
budget. Both original failures remain preserved.

Three standalone launches used the same selected native binary and environment,
unique partitions, and no world server: real readiness arrived at 1.308 seconds,
39.4 milliseconds and 39.8 milliseconds. An automatic native sample during the
first launch located all 478 main-thread samples in macOS `dyld` startup, including
dependency mapping and code-signature `fcntl` calls. The sample establishes loader
variance on this selected closure; it is not a stack capture of either original
failure and does not establish a universal cold-start bound. No shared caches or
external processes were changed to manufacture a cold launch.

## Policy and regression boundary

Only the `harmonic` initial Hello joins the native observer's twelve-second
initialization budget. Payload validation and actual native transport/message
headers still precede Hello; a world server starts only after real native
readiness. The worker waits at most ten seconds, polling every 50 ms for Stop,
child exit and readiness. Cancellation checks after validation, before Hello and
before server launch prevent new work after observed Stop. Post-Hello health stays
three seconds; control, observation, and cleanup deadlines are unchanged.

The bridge's Gazebo helper had the same two-second native queue wait, independently
reproduced by delaying its real executable. It now has an interruptible
eight-second initialization bound within the existing ten-second first exchange
budget. Native live responses still have 1.5 seconds. Its adapter Hello is not an
exchange success; exchange requires the actual native readiness. Stop before
native initialization sends one graceful INT, since the child cannot yet read
EOF; initialized children still receive EOF. The guardian/reaper retains exclusive
TERM/KILL escalation authority.

The public Session regression fails before the repair and proves the bounded
initialization period, no live state before Hello, unchanged three-second live
expiry, and twelve-second never-ready expiry. The native regression delays the
**real** native executable by 3.5 seconds, preserving its headers and callbacks:
Ready occurred at 4.660 seconds and the subsequent observe confirmed an advancing
world clock. Stop while the child was still initializing completed in 0.240
seconds. A never-ready delay failed and cleaned up at 10.596 seconds. The delayed case also retained payload validation at 0.263 seconds and native
readiness at 4.117 seconds relative to the worker (its clock starts after Python
imports). All three cleanup receipts completed without TERM/KILL; normal Stop reported successful.
The injected delays are regression controls, not claimed natural startup timings.

## Retained artifacts

`target/harmonic-startup-diagnosis/` contains the original measurement command,
binary hash, exact selected environments, native sample, protocol red/green,
delayed-native red, bridge-native red, and final test output. Permanent native
startup cases retain original frames, launch specs, source/binary hashes and
cleanup receipts under `target/harmonic-startup-evidence/`. The bridge regression
suite retains its cases under `target/bridge-evidence/`; the extra `native-startup`
case proves actual typed peer exchange after delayed real initialization and
successful Stop during a separate initialization. Its first post-repair attempt
introduced the reliable command producer before the deliberately delayed helper
was initialized, and correctly hit the existing reliable queue-saturation fault.
That failure remains in `native-startup-1792391858186173000`; the fixture now waits
for a real native exchange before introducing its producer. Production queue
capacity and overflow behavior were not changed.

These records preserve their actual tested base commit and dirty source hashes.
Final clean-root workflow qualification and durable archive receipts are added by
the integration handoff; a passing controlled case never relabels an original
failed attempt as passed.
