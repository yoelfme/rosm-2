> **Note for this repository.** This is the v2 design package that the owner accepted on 2026-10-20, committed as received. Spec [#142](https://github.com/yoelfme/rosm-2/issues/142) governs where the two disagree. #142 overrides these parts of the package:
>
> - The base branch is `main`, not `feat/phase-2-workbench`.
> - The decision letters A to H are not used. Terminology follows #136. No `gpui-component` (#74).
> - Terminal: decision #92 and ADR 0004 govern. The multi-shell list, `Clear` and `Open in Terminal.app` are not built.
> - Stop timing follows ADR 0005 (terminate, then kill at 10 s), not 5 s and 2 s.
> - The phrase `simulation stopped with the run` is not built (#64 is resolved).
> - Finished-run words come from #136: `stopped`, `exited <code>`, `ended by signal <n>`, then `, historical`.
> - The inspector and the bottom pane stay collapsible and are remembered per workspace (#85). The fixed sizes are their open sizes. No splitters.
> - Help is the native Help menu. There is no in-window Help button.
> - Capabilities and the reset confirmation are an in-window modal, not a separate window or a native prompt.
> - `Connect graph` is removed, `Select runtime…` is a click on the Environment row, and `Start configured run` folds into Start program.
>
> The tokens in `04-tokens.json` are in `DESIGN.md` and in the token module `crates/rosm-workbench/src/tokens.rs`. A test keeps the three the same.

# ROSM-2 workbench UI, v2: implementation handoff

For the agent that implements the accepted design in `crates/rosm-workbench`.

Contents:

- `01-implementation-spec.md`: the specification. Principles, tokens and type, fixed layout, every region with its labels and phrases, lifecycle phrases, the reset dialog, failure attribution, the no-simulation state, the owner's terminology picks, and the default taken for each open decision.
- `02-work-breakdown.md`: ten slices in build order, each with tests to write and acceptance criteria. One slice is one ticket.
- `03-implementation-prompt.md`: the prompt to paste into the agent. It names the inputs, the working rules under `docs/agents/issue-tracker.md`, what the design requires of the code, what not to do, and the report format.
- `04-tokens.json`: machine-readable tokens for `DESIGN.md` and `ui.rs`: colors, semantic roles, the terminal group as corrected in the ticket 96 review, type, geometry.
- `artboards/`: the v2 artboard sources (`V2*.dc.html`) and `canvas.json`. The markup is literal; the interactive `V2Workbench.dc.html` carries its mock data in the script block at the end. Numbers are mock; labels and phrases are the spec.

How to use it:

1. Give the agent this folder and a checkout of `yoelfme/rosm-2` on `feat/phase-2-workbench` or its current descendant.
2. Paste the text below the line in `03-implementation-prompt.md`.
3. Review slices 1 to 4 from their screenshots before the agent continues to the lifecycle and terminal slices.

Related: the earlier audit handoff (`rosm2-ui-handoff`) produced the alignment matrix this design answers; its row IDs are referenced in the spec where a departure from the accepted contract is an owner decision. Nothing in this package closes a decision issue; GitHub Issues remains the source of truth.
