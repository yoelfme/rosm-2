# Reset before the recorder is ready, and two copies on one domain

Issues [#301](https://github.com/yoelfme/rosm-2/issues/301) and
[#303](https://github.com/yoelfme/rosm-2/issues/303). Local development evidence
on one Mac (Apple M4 Max, macOS 27.0.1). It adds to the #60 evidence in
[simultaneous-startup-2026-11-04](../simultaneous-startup-2026-11-04/README.md)
and does not change it. It passes no release gate.

## Causes, from the #60 archive

The 11 Reset failures of #60 are two different failures:

| Kind | Sessions | What happened | Owner |
| --- | --- | --- | --- |
| Recorder stopped before it opened its bag | 8 (all first load) | `recorder-g1.exit.json` has exit -2: the stop interrupted the recorder's Python imports. No bag existed, so the coordinator failed the Reset truthfully and stopped the run. | Coordinator |
| Bag finalized with 0 `/clock` records | 3 (c2 4, c4 pair 2 b, c4 pair 8 a) | The recorder opened the bag and subscribed, but stored no record before the stop. The coordinator completed the Reset: reset.md says a finalized empty bag is valid. `check-simulation` then panicked on its own `/clock` count. | Harness |

Recorder start to its `Recording...` line, from the same archive: 0.5 to 2.8 s
on loaded environments (55 recorders), 5.8 s on one first load that lived long
enough to record.

## Fixes

- Coordinator (#301): before it stops anything, `reset` waits up to 30 s for a
  `*.db3` file in the generation's bag folder. If the bag does not come, the
  completion is a non-fatal failure "Reset refused: the recorder did not open
  its bag in 30 s. Nothing changed; try Reset again." The run stays live. The
  wait does not require the first record, because an empty bag stays valid.
- Harness (#301): `check-simulation` waits, bounded to 30 s, for a `/clock`
  record in a byte copy of the live bag before it sends Reset. It never opens
  the live file. Its `> 0` assertion stays.
- Coordinator (#303): a simulation holds `rosm-domain-{domain}.lock` in the
  user's temporary folder for its life. A second simulation on the same domain
  is refused as "ROS domain {domain} is in use by another open simulation; set
  another domain in the runtime selection {file}". The run ID is the
  configuration name and the coordinator's process ID.
- Window (#303): when the coordinator ends before Ready, the banner and the
  Workbench log show its last stderr line. Before, every such refusal read
  only "Simulation context stopped".

## Runs

Binaries built from `787d644` (the fix commit; the window change came after it
and is not in these binaries). Script: `scripts/qualify-simultaneous-startup.py`,
unchanged. Copies: two new installs of `examples/fsm-demo`.

| Campaign | Domains | Sessions | Pass | Notes |
| --- | --- | --- | --- | --- |
| warm-up (first load) | 112, 113 | 2 | 1 | a: pre-Ready, a worker exited on first load (the #60 first-load class). Not a Reset. |
| used-copy pairs | 112, 113 | 10 (5 pairs) | 10 | Every Reset completed. `/clock` records in bag g1: 68 to 6995. |
| same domain | 173, 173 | 2 | 1 | b refused before Ready with the domain message (coordinator stderr). a passed. |

All cleanup receipts complete, no process left, the unrelated publisher
advanced after every attempt. Per-session rows are in `sessions.json`.

`scripts/check-reset.py --case reset_at_start` (new; Reset with no wait for the
recorder, on the repository's recorder and Harmonic prefixes): run 1 failed
before any Reset (external peers did not start in 15 s on a first load); runs 2
and 3 passed, Reset success with a finalized empty bag. `--case reset` passed.

## Limits

The used-copy campaign does not exercise the coordinator wait: the harness now
waits for a `/clock` record before Reset. The wait is covered by a unit test
and the `reset_at_start` case. First-load simultaneous startup is still not
qualified (#60 correction is an owner decision).
