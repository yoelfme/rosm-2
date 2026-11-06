# Follow-up: Graph view redesign, ownership tags, node inspector

Status: owner-accepted on 2026-10-21 and 2026-10-22. This is a delta on `rosm2-ui-implementation` (the package already being implemented). It changes spec §6 Graph, §7 Inspector (adds node mode) and §5 Sidebar (ownership tags), and adds tokens. Everything else in that package stands. The reference artboard is `artboards/V2Workbench.dc.html`, which now opens on the Graph view; its markup and script are literal for labels, geometry, the highlight rule and the per-node and per-topic lists.

## 1. What changes and why

The first Graph view listed each node with its topics as a paragraph and a table. The owner's review of the running workbench found that unreadable and asked for a diagram that shows how nodes connect and which way data flows, with zoom, click-to-inspect, a highlight of what a clicked box is wired to, a short on-demand legend, a clearer ownership label, and the clicked node's topics listed right under the diagram.

Discovery supplies the wiring: per topic, its publisher and subscriber endpoints with node names; per node, its service servers and clients and action servers and clients. The observer supplies the flow: the measured rate per topic and QoS compatibility per endpoint pair. The view draws wiring from discovery and labels flow from the observer; it never infers flow from wiring.

## 2. Graph view layout (replaces spec §6 Graph)

Inside the view, top to bottom: a header row, the diagram frame, the selection strip. The frame takes all height the other two do not use.

Header row (12 px, muted unless noted): `ROS graph` (600, 13 px); `domain <n>, wiring from discovery, flow from measured rates, live`; spacer; scope toggles `Around the selection` (default, underlined) and `All topics`; hairline; zoom controls `−`, percentage readout (38 px, centered), `+`, `Fit`; hairline; an `i` button (26 px square, 1 px line border, 3 px radius) that opens the legend popover.

Legend popover (240 px, panel fill, hairline border, below the `i` button, closed by default, closes on Escape or a second click), exactly five lines:
- `Reading the graph` (600, text color)
- `Tagged boxes are nodes. Plain boxes are topics.`
- `Arrows point the way data moves.`
- `Dashed border: external node.`
- `Click a box to see what it is wired to.`

Diagram frame: deep ground `#171b1f`, 1 px `#2c333b` border, `flex: 1 1 0` with a 260 px minimum, scrolls in both axes (scroll is pan). The drawing inside is a layered left-to-right layout scaled by the zoom factor from its top-left corner.

Boxes (all are buttons; 60 px high; 8 px 10 px padding; name on the first line, detail on the second):
- Node box: 160 px wide (200 for long names), panel fill `#262c33`, name in mono; owned nodes have a 1 px solid text-color border, external nodes a 1 px dashed `#6a7582` border; second line is the ownership tag followed by a muted 11 px summary (`run 3, running` for the owned node; `publishes 8, subscribes 1` for others).
- Topic box: 170 px wide, ground fill `#1f2429`, 1 px line border, name in mono 12 px, second line muted 11 px: short type name and measured rate (`geometry_msgs/Twist, 10 Hz`), `1 kHz`, `retained`, or `on event, quiet`. A topic with no subscribers says so on the second line.

Edges: one overlay drawn with the `canvas` element under the boxes. 1.2 px `#6a7582` at 90% opacity, arrowhead 9 px filled with the same color, oriented along the path. An edge leaves a publisher box on its right side and enters a subscriber box on its left side when the layout allows; return paths are routed on a lower row flowing right to left rather than looping over the top. Arrowheads always point the way data moves: node → topic means publishes; topic → node means that node subscribes and receives.

Scope: `Around the selection` draws the selected node (or the selected topic's publisher and subscribers), its topics and their other endpoints, and nothing else. `All topics` draws the domain. `/rosout` and `/parameter_events` are hidden in both unless shown. The topics not drawn are named in the selection strip's header line with a `Show all topics` action.

Zoom: 25% (#350) to 200% in 25% steps via `−` and `+`; `Fit` picks the largest zoom from 75% (#358: node names stay at 9 px or more) to 100% that shows the whole drawing, so a larger drawing scrolls, and scrolls to the top-left (owner decision, #174). Since #358 the fsm demo around `/ros_gz_bridge` scrolls at 1280 and 1440: the whole-drawing rule of #174 yields to readable names; the diagram opens fitted whenever the selection or the scope changes; pinch and Cmd-wheel also zoom; plain wheel pans. The percentage is shown between the buttons.

## 3. Highlight rule (new)

Clicking a box selects it. With a selection:
- the selected box gets a 2 px amber outline offset 2 px and the raised fill `#2d343c`;
- every edge incident to the selected box is drawn amber `#f0a53a`, 1.8 px, with an amber arrowhead;
- every box at the other end of those edges stays at full opacity;
- every other box and edge drops to 35% opacity (edges 30%).
Clicking a node selects the node; clicking a topic selects the topic; selecting in the sidebar list or in the selection strip selects the same way. There is exactly one selection, shared by the diagram, the strip and the Inspector; by default it is the owned node, or the first node when there is none. No other color is used inside the diagram, so amber means exactly "related to what you clicked".

`aria-pressed` is true on the selected box. Keyboard: Tab moves between boxes, Enter selects, Escape returns to the default selection.

## 4. Ownership tag (replaces the bare word; new token `tag`)

A small label, never a pill: 18 px high, 11 px text, 0 6 px padding, 3 px radius, 1 px border, no fill, no dot.
- `owned`: border and text in the text color, weight 500.
- `external`: border in the line color, text muted.
Used identically in: sidebar Connected system rows (right-aligned), diagram node boxes (second line), the selection strip header, and the Inspector header for a node.

## 5. Selection strip (new; under the diagram, always present)

Fixed 150 px high, hairline above, 10 px top padding, 12 px text. Shows what the selected box is wired to; it never collapses and there is no toggle.

Node selected:
- Header line: name (mono, 13 px, 600), the ownership tag, the status phrase (`run 3, generation 2, running, pid 48213` or `external, not managed by ROSM-2`); then, right-aligned and muted, the not-drawn note (`6 topics not drawn: /odom /tf /tf_static /joint_states /imu /robot_description`) and the `Show all topics` action.
- Three equal columns, 24 px gap: `Publishes`, `Subscribes`, `Services and actions`. Each is a list with a muted dash bullet, the topic in mono, and the short type and measured rate in muted text (`/scan LaserScan, 5 Hz`; `/tf_static retained`; `6 parameter services callable`). Items are single-line and truncate with an ellipsis; the three columns scroll together inside the strip when a list is longer than fits. Empty groups are written out (`nothing beyond /rosout and /parameter_events`), not omitted.

Topic selected:
- Header line: name (mono, 600), type (mono, muted), the rate phrase (`5.0 Hz measured, 5 Hz preview`), then the same not-drawn note and action.
- Three columns: `Published by` (node names), `Received by` (node names, or `no subscriber`), `QoS of the publisher` (`best effort, volatile, depth 5` and the topic's status phrase).

Clicking a name inside the strip selects that box, the same as clicking it in the diagram. The strip is the at-a-glance list; the Inspector is the detail; both render from the same selection.

## 6. Inspector, node mode (adds to spec §7)

When a node is selected the Inspector shows, in this order:
- Header: `Inspector` with `node` at the right; name (mono, 16 px, 500) with the ownership tag beside it; a status line (`run 3, generation 2, running, pid 48213` or `external, not managed by ROSM-2`).
- `Data flow`: `In` and `Out` lists. Each item: `<topic> from <peer>` or `<topic> to <peer>` on the first line (mono names, muted connective), and on the second line the measured rate, the publisher's reliability and the compatibility verdict (`5.0 Hz measured, best effort, compatible`; `10.0 Hz measured, reliable, 1 subscriber`). When a peer list is long the item names the topics and says `see details`.
- `Interfaces`: `Services` (count and `callable`), `Lifecycle` (`not a managed node` or the current state), `Also publishes` (`/rosout, /parameter_events` in muted mono).
- `Parameters`: declared parameters with values, then `Set a parameter…` and `Call a service…`.
Selecting a topic returns the Inspector to topic mode (unchanged).

## 7. Acceptance for this follow-up

1. With `/fsm_demo_node` selected, exactly three edges are amber (`/cmd_vel` out, `/scan` in, `/clock` in), `/ros_gz_bridge` and `/robot_state_publisher` are at 35%, and the Inspector shows the node's Data flow with those three topics.
2. With `/clock` selected, its three edges are amber and all three nodes are at full opacity.
3. Zoom from 25% (#350) to 200% keeps the frame's size; the drawing scrolls; `Fit` fits the drawing to the frame, from 75% (#358) to 100%, and scrolls to the top-left (#174).
4. The legend has the five lines above and nothing else; it is closed by default.
5. The strip is present whenever the Graph view is, 150 px high, hairline above. With `/ros_gz_bridge` selected it lists six published topics in the first column and `/cmd_vel` in the second; with `/clock` selected it lists `/ros_gz_bridge` under Published by and both receivers under Received by. No item overflows its column at 1280 px window width; a longer list scrolls inside the strip without moving the diagram; the diagram frame is taller than 330 px at 1440×900.
6. Every tag in the four places has the same geometry; `owned` and `external` differ by border and text color only.
7. Arrowheads on every edge point from publisher to topic and from topic to subscriber; a test derives edge direction from discovery endpoints, never from box position.
8. No source file is read to populate the diagram, the strip or the Inspector; the Data flow notes come from the observer's rate and QoS compatibility.

## 8. Open points, defaults taken

- Layout algorithm: layered left-to-right with return paths on a lower row. A simple longest-path layering over the bipartite node and topic graph is enough for lab-sized graphs; `All topics` on a large domain may need a different layout and belongs in a later ticket.
- Per-edge rate: ROS measures delivery per topic, not per subscriber; the design labels the rate on the topic box and repeats it on the selected node's edges in the Inspector, and never invents per-edge numbers.
- Decision issue A still covers the view set; this follow-up does not change it.
