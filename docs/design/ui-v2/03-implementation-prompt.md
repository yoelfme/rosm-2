# Prompt: implement the v2 workbench UI in rosm-2

Copy everything below the line into the agent, with this package available to it and the `yoelfme/rosm-2` repository checked out on `feat/phase-2-workbench` (or its current descendant).

---

You are implementing an accepted UI design in `crates/rosm-workbench`. The design is in this package: `01-implementation-spec.md` is the specification, `02-work-breakdown.md` is the slice order with acceptance criteria, `04-tokens.json` holds the design tokens, and `artboards/` holds the artboard sources whose labels and values are literal. Read the spec and the breakdown in full before touching code. Read `DESIGN.md`, `docs/development/workbench.md`, `docs/development/workspace-ux.md`, `docs/development/runtime-architecture.md`, `docs/development/release-gates.md`, `docs/adr/0002-independent-owned-viewport.md` and `docs/agents/issue-tracker.md` before the first slice, and `crates/rosm-workbench/src/{ui,state,backend}.rs` plus `tests/workbench_state.rs` to see what exists.

## How to work

- Follow `docs/agents/issue-tracker.md`. One slice is one ticket. If a ticket for a slice does not exist, draft it as a `wayfinder:task` sub-issue of the map with the slice's acceptance criteria as the body, create it, then claim it by assignment before starting. Work on `ticket/<n>` in `.worktrees/t<n>`, as ticket 96 was done. Use the REST API for GitHub (`gh api repos/yoelfme/rosm-2/...`); GraphQL is unavailable.
- Implement the slices in the order of `02-work-breakdown.md`. Do not start slice N+1 before slice N passes its checks. Slices 1 to 4 are visual and need no backend change; finish them first and post a screenshot of the workbench at 1440×900 and at 1280×800 on their tickets.
- Write the test red first, as the ticket 96 report describes, then green. Every slice ends with `cargo test -p rosm-workbench`, `cargo build --workspace`, `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passing, with `CARGO_TARGET_DIR` set as in that report.
- Where the spec marks an **owner decision** (Capabilities modal, Terminal tab, terminology, stop phrases), implement what the spec says and leave the named decision issue open with a comment that links the PR and quotes the spec line. Do not resolve decision issues yourself.
- Where the spec's §13 table gives a default for an open decision, take the default and say so in the PR description.
- Commit messages name the slice and the spec section. Push each `ticket/<n>` branch; do not merge to `feat/phase-2-workbench` without the owner's review.

## What the design requires of the code

- Colors, radii and fonts come from named tokens only (`04-tokens.json` into `DESIGN.md` and `ui.rs`). Two chromatic colors in the application; the terminal ANSI group is the one exception and is scoped to the terminal element.
- A state is a word next to its subject. No status dots, badges, pills, colored stripes, glows or all-caps labels. Selection is the raised fill plus weight, never a stripe.
- Requested and observed are separate phrases. A reset is never shown complete if stopping the program or resetting the backend failed. The reset dialog's text is exact.
- Node states come from process state and endpoint discovery only. `waiting` is shown only as a quoted `/rosout` line. Never read a source file to produce a state. Never assume a final zero-velocity command; show the last observed `/cmd_vel` with its stamp.
- Every discovered node row carries `owned` or `external`. ROSM-2's observer is not listed as a node. No `/diagnostics` producer is shown (decision B).
- Rates are measured against `/clock`; when a value is sampled for display, the measured rate and the preview rate are both shown. No producer is slowed to meet a gate.
- The four regions are fixed-width panels on `gpui 0.2.2`. Do not add `gpui-component` or any other UI dependency; if a text input needs one, stop and raise it on decision issue H.
- The active center view fills the space between the tab strip and the bottom pane exactly, at every window size at or above 1280×800. Views that are not active are not mounted.
- Copy is sentence case with full stops; no em dashes or middle dots in interface text; numbers use tabular figures.

## What not to do

- Do not treat mock values on the artboards as measurements or seed data; the labels and phrases are the spec, the numbers are not.
- Do not change the accepted architecture (frame transport, process boundaries, run registry) to fit the design; if the design needs something the architecture does not provide, report it on the slice's ticket and continue with the rest of the slice.
- Do not reintroduce the v1 boards' patterns (left-border selection, status dots, chips, caps labels, `≈ ros2 …` hints that are not actually run).
- Do not close, resolve or reassign issues other than your own claimed tickets.

## Report format, per slice

On the ticket: the branch and final commit; what changed (files and the spec sections covered); the tests added, written red first; the four checks with their results; a screenshot where the slice is visual; what is not done and why, with the decision issue it waits on; anything in the spec that the code could not satisfy, quoted, with the reason.

At the end: a short summary across slices listing which spec sections are implemented, which are partial, and the decision issues that must close before the remaining ones can be.
