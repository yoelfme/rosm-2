# Issue tracker: local Markdown

Use this document when charting or working the ROSM-2 wayfinding map. No hosted tracker or Git remote is configured at initial charting.

## Wayfinding operations

- Map: `.scratch/native-robotics/map.md`, labelled `wayfinder:map`.
- Children: `.scratch/native-robotics/issues/NN-<name>.md`. Each has `Parent`, `Type`, `Labels`, `Status`, `Assignee`, and `Blocked by` fields. Labels are exclusively `wayfinder:*`.
- Status: `open`, `claimed`, or `resolved`. Claim by setting `Status: claimed` and `Assignee: <developer/agent>` before work begins.
- Blocking: `Blocked by: NN, NN`; `none` means no prerequisites. This tracker has no native dependency system. Every listed prerequisite must be resolved before a ticket is unblocked.
- Frontier: open, unassigned, unblocked child tickets, ordered by filename number. Read the map first; read individual ticket bodies only as needed.
- Resolution: append an `## Answer` section as the resolution comment, set `Status: resolved`, retain the assignee, and add one title-linked gist to the map's Decisions so far. Earlier conversation belongs under `## Comments`.
- References use linked titles. Numeric IDs are storage identities and dependency metadata, not human-facing names.
- Charting creates questions and dependencies; human decisions stay open. Research may resolve in parallel. Work-through sessions resolve at most one non-research ticket.

## Research evidence

Each research ticket owns a `research/<name>` branch and one report under `docs/research/` in that branch. Use an ignored `.worktrees/<name>/` worktree so agents do not change the main checkout's branch. Commit only that report on the research branch. Findings are retained as evidence, not merged as implementation.

Record the branch, commit, report path, and local worktree link in the ticket's answer. A report remains retrievable using `git show <commit>:<report-path>` even if its worktree is later removed. The map links to the ticket, which owns the evidence pointer.

Push research branches when a remote is configured. With no remote, retain them locally and explicitly report that publication is unavailable; repository creation and remote selection remain user choices. Agents return findings to the coordinating session, which updates shared tickets and the map serially.

## Domain documents

Read `GLOSSARY.md` when settling terminology. Add ADRs under `docs/adr/` only for agreed, consequential trade-offs. The final specification is not written until its prerequisite decisions are resolved.
