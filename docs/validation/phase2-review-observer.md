# Observer integrity review correction

Owner-supplied review finding 7 is tracked by [the observer integrity issue](https://github.com/yoelfme/rosm-2/issues/69).
The original worker hashes the complete overlay manifest inside its executor on
each command, before sample setup and again inside the raw sample callback.
This can starve live heartbeat emission independently of actual ROS graph work.

`scripts/check-observer-integrity.py` executes the actual pinned native rclpy
observer protocol with 64 inert overlay files and explicitly injected 60 ms
latency per content open. It retains the original worker/helper copies, hashes,
context, native command, events, original stderr and observed results per attempt.
This is a controlled I/O regression, not a natural filesystem benchmark or G6
startup/performance qualification.
An acquisition checkout revision is distinct from a deliberately replayed baseline
worker; each executed worker/helper is retained by exact content hash.

Root evidence under `target/observer-integrity-review/`:

| Attempt | Actual observation |
| --- | --- |
| `red-01` | 4.133 s maximum heartbeat gap; two unchanged graph calls took 8.222 s; 256 content opens including initialization/mutation. Mutation remained rejected. |
| `green-01` | 0.206 s gap; unchanged calls 0.090 s; 65 opens including initialization/mutation. Same mutation rejected. |
| `red-02` | Expanded fixture forces a metadata-only recheck of all unchanged contents. 4.201 s gap, 8.207 s unchanged calls, 320 opens. The forced check took 4.203 s; mutation rejected. |
| `green-02` | Same expanded fixture: 0.220 s gap, 0.098 s unchanged calls, 129 opens. Heartbeats continue throughout the actual 4.185 s forced recheck; same-size content mutation with restored mtime is rejected. |

The correction verifies on one bounded background gate, reuses hashes only under
unchanged kernel file/link metadata, and compares full membership on every scan.
A graph or captured raw preview is completed/decoded only after its verification
succeeds. Original type-hash, native support, publisher and identity checks remain.
The executor still emits live heartbeats and handles owner input while I/O waits;
there is no live-deadline extension or blind acceptance of changed content.

`scripts/test_overlay_integrity.py` passes nine contract cases: no unchanged
content read, mtime-preserving mutation, atomic replacement, added/removed files,
same-content metadata change, bytecode exclusion, directory symlink rejection and
retargeted file link. The default Cargo suite invokes this portable contract.
Full integrated native graph/sample and lifecycle validation is recorded separately
at the final merged review-correction revision; focused evidence is not a release
or complete-integration claim.
