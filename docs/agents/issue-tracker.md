# Issue tracker: GitHub Issues

Repository: [yoelfme/rosm-2](https://github.com/yoelfme/rosm-2).
Canonical map: [Native macOS robotics learning with Python-first ROS 2 compatibility](https://github.com/yoelfme/rosm-2/issues/1).

GitHub Issues is the source of truth for the map, questions, conversation, decisions, status, claims and dependencies. Do not maintain a parallel local Markdown tracker. Supporting product documents, glossary entries and eventual ADRs remain versioned in this repository and are linked from their owning issues.

## Wayfinding operations

- The map carries only `wayfinder:map`; decision issues carry their `wayfinder:research`, `wayfinder:prototype`, `wayfinder:grilling`, or `wayfinder:task` label. Do not apply implementation/triage labels to planning decisions.
- Children are native GitHub sub-issues of the map. Create issues before wiring relationships; never use placeholder issue numbers.
- Blocking uses native GitHub `blocked by` relationships. Related discussion links are useful context, but are not the dependency source of truth.
- The frontier consists of open, unassigned child issues whose blocking issues are all closed. Read the map first, query its native sub-issues and each candidate's dependencies, and choose the lowest issue number unless the user specifies a decision. Do not infer the frontier from a cached local list or merely from the presence of a blocker relationship: closed blockers are satisfied.
- Claim before work by assigning the open issue to `yoelfme`, the developer driving this map. A claim is an assignment, not a new label or a local file status. Retain existing claims when resuming their work; release them explicitly if work is handed back.
- Human decisions remain open until the user has actually participated in the decision. Work-through sessions resolve at most one non-research ticket. Restoring previously resolved decisions during tracker migration does not constitute new decision-making.
- Resolution: post an answer as an issue comment, close the issue as completed, and append one title-linked gist to the map's Decisions so far. Keep answers out of the question body. Preserve prior discussion as comments.
- The map is an index: destination, standing notes, resolved-decision links, unresolved fog and out-of-scope boundaries. Query open children instead of copying their status into the map.
- Refer to issues by linked title in user-facing text. Numeric IDs are for tool calls and dependency relationships.
- After writes, reload the affected issues/comments and native relationships. Verify persisted state rather than treating a successful command as a complete migration or resolution audit.

## API and CLI access

Use the repository explicitly in GitHub CLI operations. Native relationships are available through the [sub-issues API](https://docs.github.com/en/rest/issues/sub-issues) and [issue-dependencies API](https://docs.github.com/en/rest/issues/issue-dependencies). Relationship payloads use the issue's database `id`; URL paths use its repository issue `number`. They are different identifiers.

Prefer structured JSON inputs or body files for multiline text. Check current tool documentation before introducing new command/API usage. Create related issues sequentially and verify their URLs before adding cross-references.

## Research evidence

Each research decision owns a `research/<name>` branch and a report under `docs/research/` on that branch. Publish the branch without opening a PR or merging it. The resolution comment records the branch, exact commit, report path and a GitHub permalink to that commit. An ignored `.worktrees/<name>/` checkout may support local work, but it is not the evidence link used on GitHub.

Reports describe evidence as of their recorded snapshots; later human decisions can reject alternatives from those reports. Read the linked decision and subsequent discussion before treating an old research recommendation as current scope.

## Domain documents

Read `GLOSSARY.md` when settling terminology. Update terms when agreement crystallizes. Add ADRs under `docs/adr/` only for agreed, consequential trade-offs. The final specification is not written until its prerequisite decisions are resolved.

## Migration provenance

On 2026-10-14, the user requested migration from `.scratch/native-robotics/` to GitHub Issues. The map and thirteen child decisions were transferred with six existing resolutions, discussion history, assignees, labels, native parent relationships and native blockers. The superseded local tracker is preserved in Git history, not maintained as a second live source.
