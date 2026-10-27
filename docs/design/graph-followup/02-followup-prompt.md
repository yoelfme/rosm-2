# Prompt: follow-up on the Graph view, tags, selection strip and node inspector

Copy everything below the line into the agent that is implementing `rosm2-ui-implementation`, with this folder available to it.

---

This is a follow-up to the `rosm2-ui-implementation` package you are working from. It changes three things in that specification and leaves the rest as it is: the Graph view (spec §6) becomes a diagram with zoom, a highlight rule, an on-demand legend and a selection strip under it; the bare ownership word on node rows becomes a small tag (spec §5 and §7); and the Inspector gains a node mode with a Data flow section (spec §7). Read `01-graph-view-delta.md` in full; the reference artboard `artboards/V2Workbench.dc.html` opens on the Graph view and its script block carries the exact highlight rule, box geometry, edge paths and the per-node and per-topic lists used in the mock.

## How to work

- Same rules as before: `docs/agents/issue-tracker.md`, one ticket per slice, `ticket/<n>` worktrees, tests red first, the four cargo checks, no `gpui-component`, no source-file parsing for any state, decision issues left open with a linking comment.
- Where this lands: the tag goes into slice 4 (sidebar and inspector) if that ticket is still open, otherwise into a small ticket of its own; the Graph view replaces the Graph part of slice 5; the node-mode Inspector is a new ticket after slice 4. If slice 5 is already merged with the old Graph view, open a `wayfinder:task` ticket titled "Replace the Graph view with the wiring and flow diagram" and implement the delta there.
- Build order inside the Graph ticket: the tag; the diagram boxes and edges from discovery with the arrow-direction test; the highlight rule; the selection strip; zoom and pan; the legend popover; then the Inspector node mode. Post screenshots with `/fsm_demo_node` selected, with `/ros_gz_bridge` selected and with `/clock` selected, at 1440×900 and 1280×800.
- Edge direction must come from discovery endpoints (publisher → topic, topic → subscriber), never from box positions; write that test first.
- Layout: layered left-to-right over the bipartite node and topic graph, return paths on a lower row flowing right to left. Keep it simple; `All topics` on a large domain is a later ticket. Draw edges with the `canvas` element; boxes are ordinary elements so they stay focusable and clickable.
- One selection, shared by the diagram, the sidebar, the strip and the Inspector. Highlight: selected box (amber 2 px outline, raised fill), its incident edges (amber, 1.8 px, amber arrowheads), their other endpoints at full opacity, everything else at 35% (edges 30%).
- The strip is always present and has no toggle; the diagram frame fills the remaining height with a 260 px minimum.

## Acceptance

The eight checks in `01-graph-view-delta.md` §7, plus the four cargo checks. Report per ticket in the same format as before: branch and commit, what changed with the delta section covered, tests written red first, check results, screenshots, what is not done and the decision it waits on.
