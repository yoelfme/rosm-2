# Reset integration and readiness observer repair

The first integration credential probe at clean runtime revision
`b29ee8e597358c111e0702094a4d5ca489b4333b` reset successfully, finalized bag-g1,
advanced to generation 2, and explicitly started another run. Its second native
recorder then aborted with exit `-6` and the original diagnostic:
`SQLite error (5): database is locked`. The coordinator reported failed/unknown
state and invalidated the run; the harness subsequently failed its bounded
readiness wait. This attempt remains a failure in the archive.

The readiness harness was opening the recorder's live SQLite file read-only to
count rows. Read-only SQLite queries can still take reader locks. The controlled
native experiment retained here holds an explicit read transaction against an
otherwise ordinary selected recorder and reproduces the same native abort.
This establishes the contention mechanism; it does not reconstruct the exact
lock interleaving of the first failure, whose query intervals were not recorded.

Commit `21257de` changes only the harness and its documentation. Readiness now
queries a disposable byte copy without opening the original file with SQLite.
Every observation is labeled **nonauthoritative** and explicitly **not a
consistent snapshot**. Concurrent-copy errors are retained and treated as not
ready. Final success still requires clean recorder completion and upstream bag
metadata, actual serialized record readback, matching counts and file hashes.
Production code, native recording settings, cache configuration and deadlines
are unchanged. No failed attempt is retried in place or relabeled.

Fresh native integration results:

| Source | Probe | Result |
| --- | --- | --- |
| `b29ee8e` | Original credential/reset/start | Failed: native SQLite lock error |
| `b29ee8e` | Clean empty recording | Passed |
| `b29ee8e` | Original delayed frames across generation handoff | Passed |
| `b29ee8e` | Guardian loss after generation handoff | Passed |
| `21257de` | Credential/reset/start with revised readiness | Passed |
| `21257de` | Positive reset/start with revised readiness | Passed |

Both revised positive cases finalized separate bag-g1 and bag-g2 recordings,
observed continuing external command influence after explicit restart, retained
the same context generation, and required confirmation before resetting a shared
scope. These remain the bounded fixture proofs described in the parent report.

The separate controlled contention experiment reproduced native exit `-6` with
an explicitly held live reader transaction. Its copied-file observation case
made 99 readiness observations, kept the native recorder alive, then stopped it
cleanly and verified 61 actual serialized records against upstream metadata.
This experiment is not a reset or release qualification.

## Retained evidence and reproduction

`attempts.tar.gz` contains all 776 original files from the failed integration
attempt, the three independent initial checks, both revised positive probes,
and the controlled experiment. Its SHA-256 is
`b69429f2e7d2895d24737287627d34713066ac356fc6854105792a99a1aebee8`;
the archive is 767,672 bytes and contains 6,309,834 uncompressed bytes.
`archive-index.json` was checked against every member with no duplicates or
omissions. `source-files.json` records the 19 final source/fixture hashes at
`21257de`; compiled run metadata preserves each probe's exact clean revision and
binary digest. The earlier parent archive and its index remain byte-identical.

Each directory retains its exact command and original logs. Reproduce the two
revised positive cases with `scripts/check-reset.py --case credential` and
`--case reset`, using the selected prefixes and native adapter from the
[development guide](../../../development/reset.md), and fresh output directories.
The command records preserve all arguments. The controlled experiment's complete
script is retained as
`revised-readiness/controlled-contention/reproduce.py` inside the archive; it uses
reserved ROS domain 86 and accepts `--root`, `--prefix`, and a fresh `--output`.
The ordinary reset probes reserve domains 84/85.

The merger also ran locked diagnostics (8 groups), evidence integrity (24 cases),
packaging CLI checks, clippy for all targets, formatting, preserved input pins,
and the installed recorder extension verifier. All passed. Independently
recomputed parent evidence included 4,976 archive members, 19 source hashes,
61 implementation identities, 23 finalized bag hashes/SQLite counts and 48
cleanup trees. The shortest observed waits in those retained cleanup trees were
5.024333 seconds before TERM and 2.018428 seconds from actual TERM to KILL;
these are observations, not a new accepted timing margin. The existing full
process matrix was not repeated because the production code matches the already
tested revision. No C15/G7 or other release gate is passed by this supplement.
