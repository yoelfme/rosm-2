> **Note for this repository.** This is the Graph view follow-up package that the owner accepted on 2026-10-21 and 2026-10-22, committed as received except for the tokens addendum. Spec [#164](https://github.com/yoelfme/rosm-2/issues/164) governs where the two disagree. #164 overrides these parts of the package:
>
> - The selection strip is not built. Its not-drawn note and the `Show all topics` action move to the diagram header row, and the diagram frame takes the height. The selection-strip tokens are removed from `03-tokens-addendum.json`.
> - A Data flow item names at most three peers, then `N subscribers`.
> - There is no pinch to zoom: gpui 0.2.2 has no pinch event. Cmd with the scroll wheel zooms.
> - `Fit` picks the zoom that fits the drawing in the frame, 75% (#358) to 100%, and the diagram opens fitted (#174).
> - The `external` tag uses weight 500, the same as `owned`; the addendum is changed to match (owner decision on #172).
> - A topic box with a long second line uses `width-long: 220`, added to the addendum (owner decision on #176).
>
> The artboard's labels, geometry and highlight rule are literal; its numbers are mock data. The tokens of `03-tokens-addendum.json` are in `DESIGN.md` and in the token module `crates/rosm-workbench/src/tokens.rs`. A test keeps the three the same.

# ROSM-2 workbench UI: Graph view follow-up

A delta on the `rosm2-ui-implementation` package. Give it to the same agent; nothing here replaces that package.

- `01-graph-view-delta.md`: the whole Graph view redesign in one document: the wiring-and-flow diagram with zoom and an on-demand legend, the highlight rule, the ownership tag, the selection strip under the diagram, the Inspector node mode, acceptance checks, and the defaults taken for open points.
- `02-followup-prompt.md`: the prompt to paste. It says which existing slices the delta lands in and the build order inside the Graph ticket.
- `03-tokens-addendum.json`: the tag, graph and selection-strip tokens, extending the earlier `04-tokens.json`.
- `artboards/V2Workbench.dc.html` and `canvas.json`: the updated main artboard. It opens on the Graph view; the script block holds the exact box geometry, edge paths, highlight rule and the per-node and per-topic lists used in the mock. Numbers are mock; labels, geometry and rules are the spec.
