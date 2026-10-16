# Descendant cleanup after owner loss

Implementation revision: `f69c6c0` (includes the then-current Phase 1 integration
through `a937636`). Collected on native Apple Silicon on 2026-10-15 Guatemala time
(2026-10-16 UTC). Owning ticket: [#29](https://github.com/yoelfme/rosm-2/issues/29).

The final real-process matrix passed **27 supported scenarios**. One deliberate
combination is **unsupported**: killing every cleanup authority leaves owned
processes alive. Its unresolved PIDs and negative controls are retained, and the
test performs separate forced teardown only after recording that result. This
probe does not qualify complete C15/G7, real ROS/Harmonic reset, or Linux execution.

The launcher starts a helper through an intermediate process that exits. The
helper creates a new session/process group and is independently observed with
PPID 1 before injection. It ignores INT and TERM. Every supported case verifies
no live owned processes (zombie state remains visible in inventories), a same-named external helper's survival, and another owned
run's successful post-injection protocol request. Startup means before handshake;
`reset_probe` means an acknowledged, still-pending synthetic request. After loss,
pending requests fail, the old identity is invalidated, and attempted late success
cannot update the public state.

The cases cover application-owner, supervisor, guardian and reaper SIGKILL during
startup, running and reset-shaped requests; simultaneous supervisor/guardian,
guardian/reaper and supervisor/reaper loss; simultaneous application-owner,
supervisor and guardian loss; takeover during grace and after actual TERM; and
an ordinary Stop requiring escalation. Combined victims are all stopped first,
then killed, preventing accidental cleanup by a supposedly simultaneous victim.

`summary.json` records the final counts, full implementation revision and timing
measurements. `attempts.tar.gz` retains **all** development attempts in this
worktree, both successful and failed, final foundation regressions, stdout/stderr,
launch records, ownership registries, signal handlers' observations, runtime
journals, independent whole-host before/after inventories and negative controls.
`archive-index.json` records each member's bytes and SHA-256; every archived
member was read back and verified: **6,313 files** in a **6,915,022-byte** archive. This is an integrity inventory, not a release
manifest or release-gate evaluation.

## Shutdown timing

A single graceful INT attempt is followed by five full seconds before TERM.
KILL follows two full seconds after actual TERM dispatch. The lock-protected,
persisted schedule survives cleanup-authority loss without restarting either
completed grace interval. The nominal seven-second target and the deadline based
on actual TERM are distinct fields; actual dispatch lateness remains visible.
The nine-second test watchdog is not an added release tolerance. Each final case
retains exact injection, dispatch, schedule and absence observations; see the
per-case `observed-timing.json` and the summary's timing rows. Final observed
injection-to-absence times ranged from **7.197650 to 7.383007 seconds**; the smallest
observed TERM-return to KILL-return interval was **2.008274 seconds**. These are
measurements, not newly accepted timing tolerances.

All final absolute timestamps use explicit `CLOCK_MONOTONIC`. Journal-relative
timestamps use that same origin. Python's default duration clock is separately
identified in host provenance. Final signal results distinguish actual dispatch
from a process that disappeared or changed identity. Stable birth identity plus
macOS PID generation / Linux pidfd prevents signalling a recycled numeric PID.
macOS executable changes refresh the signal generation only after confirming the
same stable process birth identity.

## Original failures retained

- `red-supervisor-running`: baseline `9b23c91` leaves the escaped helper alive.
- `green-supervisor-running`: the first intermediate fix skips graceful INT after
  macOS changes PID generation on exec; the helper is removed but timing fails.
- `red-supervisor+guardian-running`: the intermediate two-authority implementation
  cannot clean up when both die; the independent reaper closes that gap.
- `red-escalated-stop`: an escalated stop incorrectly reports success.
- `process-contract-first.log`: the first expanded matrix has 25 supported passes
  followed by a harness parser error for the hyphenated all-authorities case.
- `red-clock-domain.log`: subtracting Python's default macOS clock from Rust's
  `CLOCK_MONOTONIC` is invalid. Earlier attempts' absolute timestamps must not be
  mixed; their same-clock elapsed measurements remain original observations.
- `red-term-interval.log`: nominal fixed +5/+7-second targets can shorten the
  actual TERM interval (1.976053 seconds in the retained counterexample). The
  final implementation anchors KILL to completed TERM dispatch and tests the full
  interval, including takeover after TERM.

Pre-commit exploratory attempts do not have immutable implementation revisions.
Their original records remain untouched. The final attempt names its source
revision and executable digest in every case's `host.json`; archive provenance
also records compiler, lock, host and commands. Earlier matrices labelled pass
predate the stricter clock/TERM checks and are not substituted for the final run.

## Reproduce

From the implementation revision, with the repository's Rust 1.93.0 and Python
3.11 or newer:

```sh
python3 scripts/check-inputs.py
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

The final generic suite passes the 20 existing foundation process scenarios and
24 evidence-integrity cases. The real native Harmonic test is explicitly ignored
here because its selected native prerequisites are supplied by its separate
integration suite; an ignored check is not counted as a pass.

Focused reproduction (use a new evidence destination every time):

```sh
cargo build --locked --workspace
python3 scripts/check-descendant-cleanup.py \
  --binary target/debug/rosm-supervisor \
  --case takeover-term-reset \
  --output /tmp/rosm-owner-loss-new-attempt
```

Omit `--case` for the entire matrix. The exact original absolute commands are
retained in each `host.json`.

## Qualified boundary

This mechanism supervises ordinary same-user processes; it is not an adversarial
sandbox. A descendant that erases the inherited ownership token and reparents
before any ancestry observation is outside the qualified discovery boundary.
Loss of every cleanup authority is demonstrably unsupported. A stopped/hung
cleanup authority holding the lock, setuid/identity-query denial, exhausted
evidence storage, reboot, and actual kernel PID wrap/reuse were not exercised.
Linux uses pidfds but was not executed on this Mac. No external process is chosen
by name or ROS domain, and unrelated argv/environment contents are never retained.

The platform interfaces were checked against [XNU's process identity layouts](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info_private.h),
[Apple's audit-token signal wrapper](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.c),
and [Linux pidfd signalling documentation](https://www.man7.org/linux/man-pages/man2/pidfd_send_signal.2.html).
These API references support the implementation choice; native results above are
the execution evidence.
