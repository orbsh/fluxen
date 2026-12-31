#!/usr/bin/env python3
"""Fluxen walkthrough demo: ONE chat box, every element streamed into a data slot.

Steps (each waits for one Enter; --auto [SECONDS] runs unattended and pauses at
each step — 1 s by default, or e.g. `--auto 3` for 3 s; --delay paces the text):
  1  send 00.forcegraph.yaml  the two-column shell (left graph, right stream), with the
                            page's `sketch` option set first: every border in the
                            walkthrough is hand-drawn (ADR 0038)
  2  append the ONE message row (15 children, every child bound to a slot) and
                            seed the text slots
  3  TYPE the analytics intro
  4  drag the bubble's pin tile to the rail at the window's right edge — the
                            stage console shows the `pin` drop, `{id, tag}` (ADR 0034)
  5  send the chart data    the charts draw into their bands (FoF line chart, three FoF
                            polar radars, top-N bar, polar donut and department-mean bar)
  6  one update per day     the line chart grows to 30 days
  7  TYPE the summary
  8  append the review table + form into the row's review slot -> the form appears
  9  TYPE the controls paragraph, then append the controls block: an input whose
     field box carries a button (children, ADR 0082) and the two date-time picker
     kinds — a point (zh, date) and a range (en, minute); a pick uplinks
     `{day}` / `{span}` under `controls`
 10  TYPE the car paragraph, then set the splat payload
 11  TYPE the shoe paragraph, then set the shoe payload
 12  TYPE the code-review paragraph, then set the editor's {code, lang} payload
     (Monaco is pulled at THAT moment — ADR 0015) and press Ctrl/Cmd+S to watch
     the uplink land on the stage console
 13  TYPE the graph paragraph — the left graph has been growing all along: every
     beat above appended a delta, so a chart appearing on the right also added
     its node on the left (ADR 0061)

The box in child order (what the reader watches fill in):

    intro text | pin tile | line chart | radar band | summary text | review form |
    controls text | controls block | car text | splat addon | shoe text | shoe addon |
    patch text | code editor | graph text

Frames go to the mirror's POST /send, so no WS handshake is needed and the stage
console echoes each one. The typewriter is a PATCH stream paced by --delay, one
word per frame for every paragraph — a paragraph costs no Enter per frame, and a
model or a chart appears the moment its payload lands.

Implementation choices worth naming:

- ONE row, so ONE bubble. Every child is bound to a DATA slot — that is what lets
  a streamed write re-render only that child; patching the row itself would
  re-render the whole box and remount every module host inside it (docs/PLAN.md).
  An empty data area occupies NO space (ADR 0012), which is why the box opens
  holding nothing but the first paragraph and grows segment by segment.
- The bubble carries ONE draggable unit (ADR 0034): a `frame` whose `attrs.draggable`
  says the tag `snippet`, with a small chip as its only child. The cargo IS that
  subtree, read from the node at dragstart — there is no second payload bag to keep
  in step with the text, so dragging costs the same whether the paragraph is ten
  characters or ten thousand. The landing zone is a `frame` with `accept: {tag:
  snippet}` and `sink: {slot: pin}` on the shell's right edge, so only snippet-tagged
  cargo can land; anything else is refused silently, which is the pairing rule
  working, not a failure. The source adds no style and no size of its own — what you
  see is the `text` child.
- The charts are native fluxen `chart` nodes (ADR 0112) over FoF core/fof-web;
  ADR 0011 / 0097) and carry no size of their own, so the size comes from the
  container (ADR 0009): each one sits in a borderless band whose definite size
  comes from `attrs.grid`, the same shape the old radar example used. The band is part
  of the row from the start — unlike the model addon hosts below (where the size
  is on the node and ADR 0012 can collapse it), nothing here can be derived from
  an empty data area, so it reads as an empty band until the spec lands and draws
  into it.
- The charts are slot-bound (`trend` / `radar_rd` / `radar_mkt` / `radar_ops`).
  `examples/walkthrough_chart_data.py` holds that chart data: the
  demo reads its data lists (a tiny line parser, no YAML dependency), builds FoF
  specs and posts them as payloads; the tail days arrive as FoF `row_delta`
  appends on the `trend_updates` list slot.
- The review table + form is static layout, not a module host, so it cannot be
  payload-gated: it rides a `tiles` (slot `review`) and is appended when its turn
  comes — an empty slot renders nothing and takes no space. The table inside it is
  a `tiles` with `fields` (ADR 0031 §4), so a row is an `entry` in a row slot
  (`review_rows`), not a `<tr>`: there is no table/theader/tr/td family any more.
- Models land AFTER the paragraph above them; the trend keeps growing one day per
  frame (the walkthrough's original "chart grows" beat).
- The code editor is an addon pointed at the editor module (ADR 0025): it is in
  the row from the start, bound to its own slot, so it costs ZERO requests until
  the code payload lands (ADR 0015) — Monaco is ~4.5 MB and must never ride the
  page load. Its save is Ctrl/Cmd+S in the editor, which uplinks `{code, lang}`
  over the same leg the review form submits through (ADR 0016).
- The graph is the LEFT COLUMN, not a message (ADR 0018), and it is not a finale:
  each beat above pushes the nodes and links for what has appeared so far, so the
  two halves advance together. It is an Addon module (ADR 0061): the renderer and
  layout still live in wasm (`crates/forcegraph`), but the node is a normal
  `addon` with `data` for the initial snapshot and a normal list slot for deltas.
  `apply` merges each delta by node id; an append never re-frames the camera. The
  final update is a `focus` directive — the equivalent of "a search landed".

Prerequisites: crates/ui_leptos/assets/3dbrowser/ (with MaterialsVariantsShoe.glb),
crates/ui_leptos/assets/splatviewer/ (with truck.ksplat) (the FoF
wasm carrier + glue), and crates/ui_leptos/assets/editor/ + crates/ui_leptos/assets/monaco/ (the
editor wrapper + Monaco's AMD subset). Build recipes for all of them are in the Dockerfile. The
graph needs no assets: its renderer is compiled into the wasm bundle.
Run from the repo root (paths below are relative to it).

Usage:
  python3 examples/walkthrough.py [--host 127.0.0.1] [--port 3002] [--auto [SECONDS]]

Ctrl-C quits.
"""

import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.request

TREND = "trend"                # data slot: the line chart's spec
RADARS = ("radar_rd", "radar_mkt", "radar_ops")   # data slots: the three radars
TOP = "top"                    # data slot: top-N bar chart
DONUT = "donut"                # data slot: polar weighted donut
DEPT = "dept_bar"              # data slot: department mean bar
SUMMARY = "summary"            # data slot: the summary paragraph
REVIEW = "review_form"         # data slot: the tiles the review form is appended to
REVIEW_ROWS = "review_rows"    # data slot: the review table's rows (entries)
REVIEW_CHANNEL = "review"      # uplink target the bundle submits on (ADR 0023)
ANALYTICS = "analytics_intro"  # data slot: the opening paragraph
SAY_CAR = "say_car"            # data slot: the splat paragraph
SAY_SHOE = "say_shoe"          # data slot: the shoe paragraph
SAY_PATCH = "say_patch"        # data slot: the code-review paragraph
SAY_CONTROLS = "say_controls"  # data slot: the controls paragraph
CONTROLS = "controls_demo"     # data slot: the controls block (input children + date-time pickers)
CONTROLS_CHANNEL = "controls"  # uplink dest the control looms submit on
CAR_SLOT = "intro_car"         # data slot: the splat scene's payload
SHOE_SLOT = "intro_shoe"       # data slot: the mesh model's payload
CODE_SLOT = "patch_code"       # data slot: the editor's payload {code, lang}
SAY_GRAPH = "say_graph"        # data slot: the relationship-graph paragraph
GRAPH_UPDATES_SLOT = "graph_updates"  # list slot: one forcegraph delta per beat

TEXT_VALUE = "/source/default"          # pointer into a text slot node

THREED_URL = "/assets/3dbrowser/index.js"
# The unified viewer entry routes both meshes and splats: the car .ksplat is detected there and
# delegated to the splat backend, the shoe .glb goes to the mesh worker.
SPLAT_URL = THREED_URL
EDITOR_URL = "/assets/editor/index.js"
SHOE_URL = "/assets/3dbrowser/MaterialsVariantsShoe.glb"
TRUCK_URL = "/assets/splatviewer/truck.ksplat"

# The two model areas inside the box. The node carries the size through a named class in
# trait.css, and an empty data area takes no space (ADR 0012), so the area appears with its payload.
SPLAT_CLASS = "walkthrough-splat"
SHOE_CLASS = "walkthrough-model"


# The editor area (ADR 0016 + 0025). It is an addon — the same host as the model
# areas — pointed at the editor module, with a definite size through its class; its payload is
# {code, lang} — "the code as a parameter".
CODE_CLASS = "walkthrough-editor"
PATCH_CODE = """pub fn render(nodes: &[Node]) -> Frame {
    // edit a couple of lines, press Ctrl/Cmd+S: the snippet and its language id go back up
    // the same uplink
    nodes.iter().map(Node::draw).collect()
}
"""

# The closing graph: the renderer's own pieces, i.e. what the reader has been
# watching work. 32 nodes / 41 links in five clusters; the standalone carrier is
# examples/yaml/20.forcegraph.yaml (smaller, same vocabulary) — this table keeps
# the demo free of a YAML parser. `weight` drives node size, `strength` drives
# edge width — both are payload fields the module interprets.
# The graph is the project's own structure, not decoration: crates, the nodes
# they render, the modules that ride inside them, and the libraries underneath.
# Small graphs all look like a blob, and a blob is exactly what this view must
# not look like.
#
# These are node IDS (payload data: `{id, name, kind, weight}`), not wire
# vocabulary: `stage` here is the crate, not the retired tile count.
# component names still say `rack`/`pages`/`form`/`layer` because the diagram is
# the diagram the narrative describes (32 points, 41 lines) — the demo's own
# frames below use the current types (`tiles`, `bundle`, `panel`).
_CRATES = [
    ("accrete", 9), ("ui_leptos", 8), ("stage", 6), ("content", 7),
    ("transport", 5), ("transport_ws", 4), ("forcegraph", 7),
    ("accrete_macro", 3), ("ui_leptos_macro", 3), ("fluxen", 6),
]
_NODES = [
    ("frame", "component", 7), ("addon", "component", 7), ("rack", "component", 6),
    ("pages", "component", 5), ("form", "component", 6),
    ("popup", "component", 4), ("layer", "component", 5), ("fold", "component", 4),
    ("svg", "component", 4), ("portal", "component", 3),
    ("3dbrowser", "module", 5), ("splatviewer", "module", 5), ("g2chart", "module", 4),
    ("monaco", "module", 6), ("mermaid", "module", 3),
    ("leptos", "lib", 7), ("wasm_bindgen", "lib", 6), ("web_sys", "lib", 6),
    ("serde", "lib", 5), ("tokio", "lib", 4), ("binaryen", "tool", 3), ("trunk", "tool", 3),
]
GRAPH_NODES = (
    [{"id": name, "name": name, "kind": "crate", "weight": w} for name, w in _CRATES]
    + [{"id": name, "name": name, "kind": kind, "weight": w} for name, kind, w in _NODES]
)

GRAPH_LINKS = [
    # the crate layer: who compiles into whom, who serves whom
    {"source": "ui_leptos", "target": "accrete", "kind": "renders", "strength": 5},
    {"source": "ui_leptos", "target": "ui_leptos_macro", "kind": "generates", "strength": 3},
    {"source": "accrete", "target": "accrete_macro", "kind": "generates", "strength": 3},
    {"source": "ui_leptos", "target": "forcegraph", "kind": "mounts", "strength": 4},
    {"source": "forcegraph", "target": "accrete", "kind": "node", "strength": 4},
    {"source": "stage", "target": "content", "kind": "encodes", "strength": 5},
    {"source": "stage", "target": "ui_leptos", "kind": "serves", "strength": 4},
    {"source": "stage", "target": "transport", "kind": "bridges", "strength": 3},
    {"source": "transport", "target": "transport_ws", "kind": "extends", "strength": 3},
    {"source": "transport", "target": "content", "kind": "carries", "strength": 3},
    {"source": "content", "target": "serde", "kind": "derives", "strength": 3},
    {"source": "transport", "target": "serde", "kind": "derives", "strength": 2},
    {"source": "transport_ws", "target": "tokio", "kind": "runs-on", "strength": 3},
    {"source": "fluxen", "target": "stage", "kind": "starts", "strength": 4},
    {"source": "fluxen", "target": "transport_ws", "kind": "starts", "strength": 3},
    # components the shell mounts, and the accrete nodes they are
    {"source": "frame", "target": "accrete", "kind": "node", "strength": 5},
    {"source": "frame", "target": "ui_leptos", "kind": "mounted-by", "strength": 3},
    {"source": "addon", "target": "ui_leptos", "kind": "mounted-by", "strength": 3},
    {"source": "rack", "target": "ui_leptos", "kind": "mounted-by", "strength": 3},
    {"source": "rack", "target": "pages", "kind": "rows", "strength": 3},
    {"source": "pages", "target": "frame", "kind": "arranges", "strength": 2},
    {"source": "form", "target": "accrete", "kind": "node", "strength": 3},
    {"source": "form", "target": "ui_leptos", "kind": "mounted-by", "strength": 2},
    {"source": "popup", "target": "ui_leptos", "kind": "mounted-by", "strength": 2},
    {"source": "layer", "target": "ui_leptos", "kind": "mounted-by", "strength": 2},
    {"source": "fold", "target": "layer", "kind": "stacks-in", "strength": 2},
    {"source": "svg", "target": "ui_leptos", "kind": "mounted-by", "strength": 2},
    {"source": "portal", "target": "layer", "kind": "escapes-to", "strength": 2},
    # modules ride inside components
    {"source": "3dbrowser", "target": "addon", "kind": "mounts", "strength": 4},
    {"source": "splatviewer", "target": "addon", "kind": "mounts", "strength": 4},
    {"source": "g2chart", "target": "addon", "kind": "mounts", "strength": 3},
    {"source": "monaco", "target": "addon", "kind": "mounts", "strength": 5},
    {"source": "mermaid", "target": "addon", "kind": "mounts", "strength": 3},
    # the platform underneath
    {"source": "leptos", "target": "wasm_bindgen", "kind": "compiles-to", "strength": 4},
    {"source": "web_sys", "target": "wasm_bindgen", "kind": "binds", "strength": 4},
    {"source": "ui_leptos", "target": "leptos", "kind": "built-with", "strength": 5},
    {"source": "forcegraph", "target": "web_sys", "kind": "draws-with", "strength": 5},
    {"source": "forcegraph", "target": "wasm_bindgen", "kind": "binds", "strength": 3},
    {"source": "trunk", "target": "ui_leptos", "kind": "builds", "strength": 3},
    {"source": "trunk", "target": "binaryen", "kind": "shrinks-with", "strength": 2},
    {"source": "binaryen", "target": "wasm_bindgen", "kind": "optimises", "strength": 2},
]

# What the first frame already shows: the crate layer and the shell that renders
# it, twenty nodes. The rest arrives with the beats that name it, so the graph
# grows while the stream talks — an edge appears only once BOTH ends are on
# screen.
# `graph_payload` builds cumulative snapshots; `grow` diffs them and appends one
# delta row. One update = one physics push; the module diffs by node id, so an
# append never re-frames the camera.
GRAPH_SEED = {
    "accrete", "ui_leptos", "stage", "content", "transport", "transport_ws",
    "forcegraph", "accrete_macro", "ui_leptos_macro", "fluxen",
    "frame", "addon", "rack", "pages", "form", "layer",
    "leptos", "wasm_bindgen", "web_sys", "serde",
}

# (beat label, node ids that arrive with it)
GRAPH_REVEAL = (
    ("analysis intro", ("g2chart", "fold")),
    ("charts land", ("svg", "mermaid")),
    ("review table and form", ("popup", "portal")),
    ("splat car", ("3dbrowser", "splatviewer")),
    ("shoe mesh", ("monaco",)),
    ("code editor", ("trunk", "binaryen", "tokio")),
    ("graph paragraph", ()),
)

def graph_payload(revealed):
    """The cumulative snapshot for the ids on screen; links need both ends."""
    nodes = [node for node in GRAPH_NODES if node["id"] in revealed]
    links = [
        link
        for link in GRAPH_LINKS
        if link["source"] in revealed and link["target"] in revealed
    ]
    return {"nodes": nodes, "links": links, "focus": None}

# The two chart bands. A chart is sized by its container (ADR 0009), so the band
# is a borderless container with a definite track height given through `attrs.grid`
# — the same mechanism 00.radar.yaml uses.
TREND_BAND = {"grid-template-rows": "260px"}
RADAR_BAND = {"grid-template-columns": "repeat(3, minmax(0, 1fr))", "grid-template-rows": "340px"}
BAR_BAND = {"grid-template-rows": "300px"}
DONUT_BAND = {"grid-template-rows": "340px"}
DEPT_BAND = {"grid-template-rows": "300px"}

# 3DGS scenes carry their own coordinate convention; the camera triple is the one
# from GaussianSplats3D's own demo page for this scene (demo/truck.html),
# otherwise the viewer's default ([0,10,15] looking at the origin, up=[0,1,0])
# frames the scene crooked.
TRUCK_CAMERA = {
    "up": [0, -1, -0.17],
    "position": [-5, -1, -1],
    "lookAt": [-1.72477, 0.05395, -0.00147],
}

# Days 16..30 of the simulated series — the walkthrough data ships days 1..15
# (09-03..09-17); these are the values the line chart grows with, one day per
# frame.
TAIL_DAYS = [
    ("09-18", 3.53, 3.53, 3.53),
    ("09-19", 3.64, 3.42, 3.77),
    ("09-20", 3.45, 3.38, 3.90),
    ("09-21", 3.28, 3.37, 3.67),
    ("09-22", 3.36, 3.51, 3.70),
    ("09-23", 3.55, 3.41, 3.80),
    ("09-24", 3.60, 3.45, 3.78),
    ("09-25", 3.77, 3.68, 3.77),
    ("09-26", 3.85, 3.46, 3.87),
    ("09-27", 3.92, 3.70, 4.03),
    ("09-28", 3.81, 3.65, 4.11),
    ("09-29", 3.57, 3.63, 3.95),
    ("09-30", 3.38, 3.41, 4.08),
    ("10-01", 3.20, 3.28, 4.03),
    ("10-02", 3.39, 3.20, 4.00),
]
DEPTS = ("R&D", "Marketing", "Operations")

ANALYTICS_TEXT = """**Start with a set of simulated numbers:** *11 people, 3 departments*, each person scoring on their own set of dimensions every day for 30 days — R&D on 5 (attendance, quality of work, effort, collaboration, learning and growth), Marketing on 6 (plus innovation), Operations on 7 (plus customer awareness), `0-5` each. The first chart below is each department's daily average; the second overlays every person in a department in one coordinate system so the shapes can be compared (the three radars have 5 / 6 / 7 axes — the axis count follows the data). Then a review table you can edit person by person and submit."""

SUMMARY_TEXT = """**Summary:** over the last 30 days the three departments' averages held steady or rose slightly.

- *R&D* swung widest (3.20-4.07)
- *Marketing* came second
- *Operations* stayed the steadiest and ended high

All three slipped together over the final two days (`~0.1` per day)."""

CONTROLS_TEXT = """Before the two products, two controls that came in with the same vocabulary. The first is an input whose field box carries a button of its own — the `children` of an `input` are content inside the box, drawn before the editable area, and they are not part of the value: the text still packs from `source` / `tag`, while the chip's × is its own small loom that sends `controls.clear` when pressed.

The next two are date-time pickers, declared as `kind: {type: datetime, ...}` — one point at day precision (`lang: zh`, `precision: date`) and one range at minute precision (`lang: en`, `range: true`). The value is RFC 3339 text (one string for the point, `[start, end]` for the range): the declaration says it is a date-time, a strict parser checks the text, and a pick sends the loom's fields under `controls`. Click the point trigger for the calendar; click a day in the range to open its two side-by-side panels and the time wheels."""

CAR_TEXT = """Start with the big one. This car is not a mesh — no polygons, no UVs, no textures. It is a few hundred thousand Gaussian ellipsoids stacked by position, scale and orientation (the academic name is 3D Gaussian Splatting).

Think of it as a cloud of glowing fog: every point carries its own colour, opacity and direction; at render time the points are sorted by view direction and each ellipsoid is projected onto the screen and blended into the image — not reconstructed into triangles and then lit. The payoff is immediate: what it keeps is how the real thing looked when captured. The reflection in the panels, the thickness of the glass, the rim of highlights — all arrive at once, with no modelling and no guessing at material parameters. The cost is just as clear: big files, per-view sorting, and no way to retopologise it or rig it for animation the way a mesh allows. So today it is "put a real scene in a browser", not a replacement for a game's mesh assets.

Drag to spin it around, scroll to move in. The depth you notice is part of the capture — which is also why this kind of reconstruction reads as more solid than a low-poly asset."""

SHOE_TEXT = """Now something small. What these two items share is that neither convinces you with a spec sheet — both are about how they look and move. So the words carry only what is necessary and the rest arrives as a model you can spin.

The problem this shoe solves is not "run faster" but "still have feet afterwards". A shoe's value rarely shows up in shaving two seconds off one run; it shows up in whether you want to go out again tomorrow. The midsole is a two-layer density recipe: the upper layer is soft and takes the landing, the lower is firmer and gives the force back. Step down and most of the impact is absorbed, then you are pushed off the ground again — which is why it is not a purely soft sole that sinks and never returns. The lacing is a quick pull: one hand, one tighten, workable in gloves. The upper is a single knit with no stitched seams, so nothing grinds at the top of the foot or outside the toes over distance. The last is neutral with about a thumb's width up front, so a wide foot fits.

Here is the model: left-drag to orbit it and look at the sidewall structure and the outsole pattern; right-drag pans, the wheel zooms."""

PATCH_TEXT = """Last step, a different direction: everything so far has been looking — this one is changing. The editor below is Monaco, the core VS Code runs on. The code is not embedded in the page: like the two products above, it travels with the message as a parameter into a data slot, and the editor subscribes to that slot.

Two consequences. First, the library download is decided by the payload arriving: this paragraph gets there first, and Monaco's four-odd-megabyte are pulled only once the code is actually sent — so "a message with an editor in it" is not "four megabytes on first paint". Second, the uplink is the same leg: edit a couple of lines, press Ctrl/Cmd+S, and the whole snippet plus its language id goes back to the producer on the channel the review table submits on, so the producer writes the file or opens a review with it.

Try a line — swap collect() for something else — then press Ctrl/Cmd+S and watch the `<-` block in the stage console."""

GRAPH_TEXT = """One last look at the graph on the left — it has been here the whole time. This page has always had this shape: a permanent relationship graph on the left, a stream on the right, no menu or tabs. A tree-shaped menu hands "where do I go" to categories, a judgement fixed once; here it is handed to relations — "who else is connected to this" is a question categories cannot answer.

The dots are crates and modules, the lines are who renders or mounts whom, and bigger dots and thicker lines mean more weight in the chain. Rendering, layout, camera and picking all live in this wasm, with none of three.js; the graph grows by deltas, not snapshots, so settled points do not reshuffle. The last move is a focus — the camera flies to a few nodes while the rest fall back. Left-drag turns the view, the wheel zooms, clicking a node sends an event back up."""


def text_node(slot, tail="block"):
    """A paragraph subscribing to a data slot. Bubble styling comes from the chat
    rack's own item template, not from this node. `tail` picks the streaming tail
    preset while a PATCH grows the paragraph."""
    return {
        "type": "text",
        "attrs": {"format": "md", "tail": tail},
        "slot": {"value": {"name": slot}},
    }


def pin_tile(slot, title):
    """A draggable unit INSIDE the bubble (ADR 0034).

    A `frame` carries its own cargo: `attrs.draggable` tags this box `snippet`, and
    the cargo IS the subtree it owns — read from the node at dragstart, so there is
    no payload bag to keep in step with anything. The chip is just a `text` child
    with classes; the source adds no style and no size of its own, so what you see
    is the child. The rail's `accept: {tag: snippet}` in 00.forcegraph.yaml is what
    matches this tag — nothing else can land there, and the drop reports
    `{id, tag}` (this frame's id plus the tag).
    """
    return {
        "type": "frame",
        "id": f"pin-{slot}",
        "attrs": {"class": ["nogrow"], "draggable": {"tag": "snippet"}},
        "children": [
            {
                "type": "text",
                "attrs": {"class": ["box", "is-border", "round", "nogrow"]},
                "slot": {"value": {"default": f"≡ drag \"{title}\" to the right"}},
            }
        ],
    }


def chart_node(node_id, slot):
    """A native FoF chart (ADR 0112). `flex` makes it a grid item of the band
    container; `updates` is a normal list slot for post-mount FoF deltas and
    interaction events go up the `fof/select` sink."""
    return {
        "type": "chart",
        "attrs": {"class": ["flex"]},
        "slot": {"data": {"name": slot}, "updates": {"name": f"{slot}_updates"}},
        "dest": {"value": {"name": "fof/select"}},
    }


def chart_band(children, grid, css_class=None):
    """A borderless container that gives its charts a definite size."""
    attrs = {"grid": grid}
    if css_class:
        attrs["class"] = css_class
    return {"type": "frame", "attrs": attrs, "children": children}


def addon_node(url, slot, css_class, options=None):
    node = {
        "type": "addon",
        "url": url,
        "attrs": {"class": css_class},
        "slot": {"data": {"name": slot}},
    }
    # A module's private settings ride Addon.options (ADR 0017): the core moves bytes,
    # the module interprets them.
    if options is not None:
        node["options"] = options
    return node


def editor_node(node_id, slot, css_class):
    """A code editor bound to a data slot (ADR 0016). It is the same `addon` host
    as the model areas, pointed at the editor module (ADR 0025); what the module
    renders is Monaco, and the payload is `{code, lang}`."""
    return {
        "type": "addon",
        "url": EDITOR_URL,
        "attrs": {"class": css_class},
        "slot": {"data": {"name": slot}},
    }


def frame_message():
    """The whole demo as ONE chat row: the children, in reading order."""
    return {
        "action": "append",
        "slot": "chat",
        "data": {
            "type": "frame",
            "children": [
                text_node(ANALYTICS, "block"),
                # One draggable cell inside the bubble (ADR 0034): the paragraphs are content,
                # this cell is an action.
                pin_tile(ANALYTICS, "analysis intro"),
                chart_band([chart_node("dept-trend", TREND)], TREND_BAND),
                chart_band(
                    [chart_node("radar-rd", RADARS[0]),
                     chart_node("radar-mkt", RADARS[1]),
                     chart_node("radar-ops", RADARS[2])],
                    RADAR_BAND,
                    ["gap"],
                ),
                chart_band([chart_node("top-bar", TOP)], BAR_BAND),
                chart_band([chart_node("polar-donut", DONUT)], DONUT_BAND),
                chart_band([chart_node("dept-bar", DEPT)], DEPT_BAND),
                text_node(SUMMARY, "gear"),
                # the review form is static layout, not a module host: it rides a
                # tiles so it can be appended when its turn comes (empty = nothing)
                {"type": "tiles", "slot": {"value": {"name": REVIEW}}},
                text_node(SAY_CONTROLS, "ring"),
                {"type": "tiles", "slot": {"value": {"name": CONTROLS}}},
                text_node(SAY_CAR, "block"),
                addon_node(SPLAT_URL, CAR_SLOT, SPLAT_CLASS),
                text_node(SAY_SHOE, "gear"),
                addon_node(THREED_URL, SHOE_SLOT, SHOE_CLASS),
                text_node(SAY_PATCH, "ring"),
                editor_node("patch-editor", CODE_SLOT, CODE_CLASS),
                # The graph is NOT part of the stream any more (ADR 0018): it is
                # the left column of the shell, fed by its own slot. The row ends
                # with the sentence that explains it.
                text_node(SAY_GRAPH, "block"),
            ],
        },
    }


def frame_seed_text(slot):
    """Create the slot as an empty string — the first append needs a target."""
    return {
        "action": "set",
        "slot": slot,
        "data": {"type": "text", "slot": {"value": {"default": ""}}},
    }


def set_addon_payload(slot, payload):
    """Set an addon's data slot to a payload envelope.

    `payload` is the data-only node an `Addon` reads: the host unwraps `value`
    and hands it to the module, so the value does not need a frame (and does not
    render a DOM node of its own).
    """
    return {
        "action": "set",
        "slot": slot,
        "data": {"type": "payload", "value": payload},
    }


def frame_patch(slot, path, value):
    """Patch into a text slot (no row id: slots are addressed by name)."""
    return {"action": "patch", "slot": slot, "path": path, "op": "append", "value": value}


def append_update(slot, update_id, value):
    """Append one delta to an Addon's normal list slot.

    The row identity is `data.id` (the list slot's own append rule); its payload is
    the `source.default` value the host hands to the module's `apply(cid, delta)`.
    This is initialization + update, not a whole-state `patch`.
    """
    return {
        "action": "append",
        "slot": slot,
        "data": {
            "type": "frame",
            "id": update_id,
            "slot": {"value": {"default": value}},
        },
    }


def frame_review_form():
    """The review table + form — 06.table.yaml's shape: a `bundle` (what `form`
    was) holding a text, a `tiles` grid and a submit button, with the rows appended
    into their own slot as `entry` nodes. There is no table/thead/tbody/tr/th/td
    family any more (ADR 0031 §4): a field is `{key, title, width, align}`, the
    header is a hook (`{selector, layers}`) whose cells are derived from the keys,
    and a row is an `entry` whose children carry `attrs.selector`.

    All three input kinds appear (number / bool / text); each writes to a local
    slot keyed by its row, and the bundle's submit carries the form up the `review`
    channel.
    """

    fields = [
        {"key": "score", "title": "item", "width": "8rem"},
        {"key": "name", "title": "name"},
        {"key": "dept", "title": "dept"},
        {"key": "avg", "title": "daily avg", "width": "6rem", "align": "end"},
        {"key": "note", "title": "note"},
    ]

    def cell(name, text):
        return {
            "type": "text",
            "attrs": {"selector": name, "format": "plain"},
            "slot": {"value": {"default": text}},
        }

    def row(key, kind, default, name, dept, avg, note):
        return {
            "action": "append",
            "slot": REVIEW_ROWS,
            "data": {
                "type": "entry",
                "id": key,
                "children": [
                    {
                        "type": "input",
                        "tag": key,
                        "attrs": {"selector": "score", "kind": kind},
                        "slot": {"value": {"default": default}},
                    },
                    cell("name", name),
                    cell("dept", dept),
                    cell("avg", avg),
                    cell("note", note),
                ],
            },
        }

    form = {
        "action": "append",
        "slot": REVIEW,
        "data": {
            "type": "loom",
            "id": "review-form",
            "attrs": {"submit": ["enter", "button"]},
            # The uplink name, NOT the list slot it is appended to: a value whose
            # `dest` names its own slot would render itself, and the renderer's
            # cycle guard drops such a row at the write (slots::note in ctx.rs).
            "dest": {"value": {"name": REVIEW_CHANNEL}},
            "children": [
                {
                    "type": "text",
                    "attrs": {"format": "md"},
                    "slot": {"value": {"default":
                        "Review (the first column is editable, one field of each kind; on "
                        "submit the whole table goes up as `review` and shows in the stage console)"}},
                },
                {
                    "type": "frame",
                    "attrs": {"class": ["gap", "gap-md"]},
                    "children": [
                        {
                            "type": "tiles",
                            "attrs": {
                                "class": ["--review"],
                                "fields": fields,
                                "header": {"selector": "--review-head"},
                            },
                            "slot": {"value": {"name": REVIEW_ROWS}},
                        }
                    ],
                },
                {
                    "type": "button",
                    "attrs": {"oneshot": False},
                    "slot": {"value": {"default": "submit review"}},
                },
            ],
        },
    }
    return [
        form,
        row("zw", "number", "4.13", "Zhang Wei", "R&D", "4.13", "slow in the second half"),
        row("cj", "bool", False, "Chen Jing", "Marketing", "4.24", "widest swing"),
        row("sy", "text", "reviewed", "Sun Yue", "Operations", "4.28", "ends high"),
    ]


def frame_controls():
    """The controls block: an input with a button inside its field box (ADR 0082) and the
    two date-time picker kinds (ADR 0085) — a point (zh, date) and a range (en, minute).

    The input's `children` sit inside its box before the editable area; they are content,
    not the field's value. The chip's × is a small loom of its own (id + sink), so a press
    uplinks `Outflow {dest: controls.clear, ...}` while typing still packs `q` into the
    enclosing loom. The two pickers share a loom whose `change` submit carries `{day}` or
    `{span}` under `controls`; their `source.default` is the RFC 3339 text shape (one
    string for a point, `[start, end]` for a range).
    """
    input_loom = {
        "type": "loom",
        "attrs": {"submit": ["change"]},
        "dest": {"value": {"name": CONTROLS_CHANNEL}},
        "children": [
            {
                "type": "input",
                "tag": "q",
                "slot": {"placeholder": {"default": "type a filter…"}},
                "children": [
                    {
                        "type": "frame",
                        "attrs": {"horizontal": True, "class": ["flex", "ac", "gap-sm"]},
                        "children": [
                            {
                                "type": "text",
                                "attrs": {"class": ["muted", "nogrow", "text-sm"], "format": "plain"},
                                "slot": {"value": {"default": "filter"}},
                            },
                            {
                                "type": "loom",
                                "id": "controls-input-clear",
                                "attrs": {"submit": ["button"]},
                                "dest": {"value": {"name": "controls.clear"}},
                                "children": [
                                    {
                                        "type": "button",
                                        "children": [
                                            {
                                                "type": "text",
                                                "attrs": {"format": "plain"},
                                                "slot": {"value": {"default": "×"}},
                                            }
                                        ],
                                    }
                                ],
                            },
                        ],
                    }
                ],
            }
        ],
    }
    picker_loom = {
        "type": "loom",
        "attrs": {"submit": ["change"]},
        "dest": {"value": {"name": CONTROLS_CHANNEL}},
        "children": [
            {
                "type": "picker",
                "tag": "day",
                "attrs": {"kind": {"type": "datetime", "lang": "zh", "precision": "date"}},
                "slot": {"value": {"default": "2026-12-23"}},
            },
            {
                "type": "picker",
                "tag": "span",
                "attrs": {"kind": {
                    "type": "datetime",
                    "lang": "en",
                    "precision": "minute",
                    "range": True,
                }},
                "slot": {"value": {
                    "default": [
                        "2026-12-23T09:00:00Z",
                        "2026-12-24T18:30:00Z",
                    ]
                }},
            },
        ],
    }
    return {
        "action": "append",
        "slot": CONTROLS,
        "data": {
            "type": "frame",
            "attrs": {"class": ["gap"]},
            "children": [
                {
                    "type": "text",
                    "attrs": {"class": ["muted", "text-sm"], "format": "plain"},
                    "slot": {
                        "value": {"default": "input with a button inside its field box — click × to send controls.clear"}
                    },
                },
                input_loom,
                {
                    "type": "text",
                    "attrs": {"class": ["muted", "text-sm"], "format": "plain"},
                    "slot": {
                        "value": {"default": "date-time picker — point (zh, date) and range (en, minute)"}
                    },
                },
                picker_loom,
            ],
        },
    }


def _chart_slots():
    """The trend and radar rows used by the walkthrough charts (generated from the
    retired 00.radar.yaml data file and stored in walkthrough_chart_data.py)."""
    from walkthrough_chart_data import SLOTS

    return {key: [dict(row) for row in rows] for key, rows in SLOTS.items()}


def _columnar(rows):
    """FoF JSON Data columnar shape: row ids once plus one array per field."""
    keys = []
    for row in rows:
        for key in row["fields"]:
            if key not in keys:
                keys.append(key)
    return {
        "ids": [row["id"] for row in rows],
        "columns": {key: [row["fields"].get(key) for row in rows] for key in keys},
    }


def _trend_payload(raw_rows):
    rows = [
        {
            "id": f"trend-{index}",
            "fields": {
                "day": row["day"],
                "avg": float(row["avg"]),
                "dept": row["dept"],
            },
        }
        for index, row in enumerate(raw_rows)
    ]
    return {
        "spec": {
            "coordinate": "cartesian",
            "data": _columnar(rows),
            "series": {"field": "dept"},
            "presentation": {"marks": ["line", "point"], "stack": ["y", "off"]},
            "interaction": {
                "hover": True,
                "select": "multi",
                "brush": "y",
                "tooltip": {"title": "day", "fields": ["dept", "avg"]},
            },
            "mark": "line",
            "encoding": {
                "x": {"field": "day", "scale": "point"},
                "y": {"field": "avg", "scale": "linear"},
                "color": {"field": "dept", "scale": "band"},
            },
        }
    }


def _radar_payload(raw_rows):
    """A FoF polar radar: one closed line per person (the closing point repeats
    the first dimension so the line returns to its start)."""
    people = {}
    for row in raw_rows:
        people.setdefault(row["name"], []).append(row)
    rows = []
    index = 0
    for name, dims in people.items():
        for row in dims:
            rows.append(
                {
                    "id": f"radar-{index}",
                    "fields": {
                        "name": name,
                        "dim": row["dim"],
                        "value": float(row["value"]),
                    },
                }
            )
            index += 1
        first = dims[0]
        rows.append(
            {
                "id": f"radar-{index}",
                "fields": {
                    "name": name,
                    "dim": first["dim"],
                    "value": float(first["value"]),
                },
            }
        )
        index += 1
    return {
        "spec": {
            "coordinate": "polar",
            "data": _columnar(rows),
            "series": {"field": "name"},
            "presentation": {
                "coordinates": ["polar", "cartesian"],
                "marks": ["line", "point"],
            },
            "interaction": {
                "hover": True,
                "select": "single",
                "tooltip": {"title": "name", "fields": ["dim", "value"]},
            },
            "mark": "line",
            "encoding": {
                "x": {"field": "dim", "scale": "band"},
                "y": {"field": "value", "scale": "linear"},
                "color": {"field": "name", "scale": "band"},
            },
        }
    }


def _top_payload():
    """Top-2 products per category (series + top_n transform)."""
    rows = [
        {"id": "hw-1", "fields": {"category": "Hardware", "product": "Router", "sales": 42}},
        {"id": "hw-2", "fields": {"category": "Hardware", "product": "Switch", "sales": 36}},
        {"id": "hw-3", "fields": {"category": "Hardware", "product": "Sensor", "sales": 18}},
        {"id": "hw-4", "fields": {"category": "Hardware", "product": "Gateway", "sales": 27}},
        {"id": "sw-1", "fields": {"category": "Software", "product": "Monitor", "sales": 31}},
        {"id": "sw-2", "fields": {"category": "Software", "product": "Library", "sales": 47}},
        {"id": "sw-3", "fields": {"category": "Software", "product": "SDK", "sales": 39}},
        {"id": "sw-4", "fields": {"category": "Software", "product": "CLI", "sales": 22}},
    ]
    return {
        "spec": {
            "coordinate": "cartesian",
            "data": _columnar(rows),
            "series": {"field": "category"},
            "presentation": {"marks": ["bar", "point"], "stack": ["y", "off"]},
            "interaction": {
                "hover": True,
                "select": "multi",
                "brush": "y",
                "tooltip": {"title": "product", "fields": ["category", "sales"]},
            },
            "mark": "bar",
            "encoding": {
                "x": {"field": "product", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"},
                "color": {"field": "category", "scale": "band"},
            },
            "transforms": [{"type": "top_n", "field": "sales", "count": 2}],
        }
    }


def _donut_payload():
    """Polar weighted donut: aggregate + percent + donut_hole."""
    rows = [
        {"id": "rd", "fields": {"dept": "R&D", "score": 3.9}},
        {"id": "mkt", "fields": {"dept": "Marketing", "score": 4.1}},
        {"id": "ops", "fields": {"dept": "Operations", "score": 3.7}},
    ]
    return {
        "style": {"donut_hole": 0.35},
        "spec": {
            "coordinate": "polar",
            "data": _columnar(rows),
            "series": {"field": "dept"},
            "presentation": {
                "coordinates": ["polar", "cartesian"],
                "marks": ["bar"],
            },
            "interaction": {
                "hover": True,
                "select": "single",
                "tooltip": {"title": "dept", "fields": ["total", "share"]},
            },
            "mark": "bar",
            "axis_layout": {"category_weights": "share", "unit_extent": True},
            "encoding": {
                "x": {"field": "dept", "scale": "band"},
                "y": {"field": "share", "scale": "linear"},
                "color": {"field": "dept", "scale": "band"},
            },
            "transforms": [
                {
                    "type": "aggregate",
                    "group_by": ["dept"],
                    "ops": [{"op": "sum", "field": "score", "as": "total"}],
                },
                {"type": "percent", "field": "total", "as": "share"},
            ],
        },
    }


def _dept_payload(raw_rows):
    """Department mean bars from the same trend rows."""
    rows = [
        {
            "id": f"trend-{index}",
            "fields": {"day": row["day"], "avg": float(row["avg"]), "dept": row["dept"]},
        }
        for index, row in enumerate(raw_rows)
    ]
    return {
        "spec": {
            "coordinate": "cartesian",
            "data": _columnar(rows),
            "transforms": [
                {
                    "type": "aggregate",
                    "group_by": ["dept"],
                    "ops": [{"op": "mean", "field": "avg", "as": "avg"}],
                }
            ],
            "mark": "bar",
            "encoding": {
                "x": {"field": "dept", "scale": "band"},
                "y": {"field": "avg", "scale": "linear"},
                "color": {"field": "dept", "scale": "band"},
            },
        }
    }


def chart_data():
    """FoF chart payloads built from the walkthrough chart data (trend line + three
    polar radars + top-N bar + polar donut + department-mean bar), sent as one JSON
    array of set frames."""
    slots = _chart_slots()
    frames = [set_addon_payload(TREND, _trend_payload(slots[TREND]))]
    for slot in RADARS:
        frames.append(set_addon_payload(slot, _radar_payload(slots[slot])))
    frames.append(set_addon_payload(TOP, _top_payload()))
    frames.append(set_addon_payload(DONUT, _donut_payload()))
    frames.append(set_addon_payload(DEPT, _dept_payload(slots[TREND])))
    return json.dumps(frames, ensure_ascii=False)


def split_by_words(text):
    """Word-sized chunks, keeping the whitespace that follows each word."""
    return re.findall(r"\S+\s*", text)


def type_out(mirror, slot, text, delay, label):
    """Stream `text` into `slot` one word per frame; the per-frame delay is `--delay`."""
    chunks = split_by_words(text)
    done = 0
    for chunk in chunks:
        r = send_json(mirror, frame_patch(slot, TEXT_VALUE, chunk))
        done += len(chunk)
        print(f"    [{label} {done}/{len(text)}] {chunk!r} → {r}")
        time.sleep(delay)


class Mirror:
    def __init__(self, host, port):
        self.url = f"http://{host}:{port}/send"

    def send(self, body):
        req = urllib.request.Request(self.url, data=body.encode("utf-8"), method="POST")
        try:
            with urllib.request.urlopen(req, timeout=15) as r:
                return r.read().decode().strip()
        except urllib.error.HTTPError as e:
            return f"HTTP {e.code}: {e.read().decode().strip()}"
        except urllib.error.URLError as e:
            return f"unreachable ({e.reason}) — is `stage serve` running?"


def send_json(mirror, payload):
    return mirror.send(json.dumps(payload, ensure_ascii=False))


class Step:
    def __init__(self, auto):
        self.auto = auto
        self.n = 0

    def wait(self, title):
        self.n += 1
        print(f"\n[{self.n}] {title}")
        if self.auto is not None:
            time.sleep(self.auto)
        else:
            try:
                input("    ↵ Enter to continue … ")
            except EOFError:
                print("    (stdin closed — switching to --auto)")
                self.auto = 1.0
                time.sleep(self.auto)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=3002)
    ap.add_argument(
        "--auto",
        nargs="?",
        const=1.0,
        default=None,
        type=float,
        metavar="SECONDS",
        help="run unattended; pause SECONDS (default 1) at every Enter point",
    )
    ap.add_argument(
        "--delay",
        type=float,
        default=None,
        help="seconds per typewriter word (default 0.01 with --auto, else 0.015)",
    )
    args = ap.parse_args()
    delay = args.delay if args.delay is not None else (0.01 if args.auto is not None else 0.015)

    mirror = Mirror(args.host, args.port)
    step = Step(args.auto)
    print("fluxen walkthrough — open the UI (e.g. http://localhost:3002?codec=json) and we start.")

    def push_file(fname):
        return mirror.send(open(f"examples/yaml/{fname}", encoding="utf-8").read())

    # The graph grows with the stream: every beat that makes something appear on
    # the right also adds its node on the left, so the reader watches the two
    # halves tell the same story instead of a reveal at the end. `00.forcegraph.yaml`
    # seeds the crate layer as the Addon's initial `data`; every later beat is one
    # delta row in `graph_updates`, never a full snapshot.
    revealed = set(GRAPH_SEED)
    shown_nodes = {"accrete", "ui_leptos", "content", "transport", "stage"}
    shown_links = {
        ("ui_leptos", "accrete", "renders"),
        ("stage", "content", "encodes"),
        ("stage", "ui_leptos", "serves"),
        ("transport", "content", "carries"),
    }

    def grow(label):
        ids = next((ids for name, ids in GRAPH_REVEAL if name == label), ())
        revealed.update(ids)
        snapshot = graph_payload(revealed)
        new_nodes = [n for n in snapshot["nodes"] if n["id"] not in shown_nodes]
        new_links = [
            l
            for l in snapshot["links"]
            if (l["source"], l["target"], l["kind"]) not in shown_links
        ]
        if not new_nodes and not new_links:
            print(f"    graph ← {label}: no new nodes or links")
            return
        shown_nodes.update(n["id"] for n in new_nodes)
        shown_links.update((l["source"], l["target"], l["kind"]) for l in new_links)
        delta = {}
        if new_nodes:
            delta["nodes"] = new_nodes
        if new_links:
            delta["links"] = new_links
        row_id = "graph-" + "-".join(label.lower().split())
        print(
            f"    graph ← {label}: +{len(new_nodes)} nodes / +{len(new_links)} links → "
            f"{send_json(mirror, append_update(GRAPH_UPDATES_SLOT, row_id, delta))}"
        )

    step.wait("send 00.forcegraph.yaml")
    # Hand-drawn borders (ADR 0038 §3): this demo starts sketched. `sketch` is one member of the object
    # that lives in the page's option slot, sent with the page — a value like any other, so a page that
    # wants a switch owns the same member from its side (a bool field whose sink names the path).
    print(
        f"    sketch → {mirror.send('- action: set\n  slot: __CONFIG__\n  data:\n    type: frame\n    source:\n      default: {sketch: true}\n')}"
    )
    print(f"    send → {push_file('00.forcegraph.yaml')}")

    step.wait("the whole message arrives (one box: intro / line / radar / summary / review table / car / shoe / editor / graph, every child bound to a slot)")
    print(f"    append row → {send_json(mirror, frame_message())}")
    for slot in (ANALYTICS, SUMMARY, SAY_CONTROLS, SAY_CAR, SAY_SHOE, SAY_PATCH, SAY_GRAPH):
        print(f"    seed slot  → {send_json(mirror, frame_seed_text(slot))}")

    step.wait("typewriter: the analytics intro")
    type_out(mirror, ANALYTICS, ANALYTICS_TEXT, delay, "intro")
    grow("analysis intro")

    step.wait(
        "That \"≡ drag analysis intro to the right\" cell is an element, not decoration: hold it "
        "and drag it to the narrow rail at the window's right edge (the rail opens while a drag "
        "is in flight); let go → the stage console shows `<- pin` with the drop id and {id, tag} "
        "(the cargo is that box's own subtree); the same cargo dragged anywhere else does "
        "nothing (that rail only takes snippets)"
    )

    step.wait("the FoF chart payloads land (trend line + three polar radars + top-N bar + polar donut + department-mean bar)")
    print(f"    send chart data → {mirror.send(chart_data())}")
    grow("charts land")

    step.wait(f"one update per day, {len(TAIL_DAYS)} days (the line grows to 30 days)")
    for i, (day, rd, mkt, ops) in enumerate(TAIL_DAYS, start=1):
        rows = [
            {
                "id": f"trend-tail-{day}-{index}",
                "fields": {"day": day, "avg": v, "dept": d},
            }
            for index, (v, d) in enumerate(zip((rd, mkt, ops), DEPTS))
        ]
        body = [append_update(f"{TREND}_updates", f"trend-{day}", {"row_delta": {"append": rows}})]
        print(f"    [{i}/{len(TAIL_DAYS)}] {day} → {send_json(mirror, body)}")
        time.sleep(0.12)

    step.wait("typewriter: the summary")
    type_out(mirror, SUMMARY, SUMMARY_TEXT, delay, "summary")

    step.wait("the review table + form arrive (appended into this row's review slot; the row is the entry in review_rows)")
    print(f"    append form + rows → {send_json(mirror, frame_review_form())}")
    grow("review table and form")

    step.wait("typewriter: the controls paragraph")
    type_out(mirror, SAY_CONTROLS, CONTROLS_TEXT, delay, "controls")

    step.wait(
        "the controls block arrives: an input with a × button inside its field box, and two "
        "date-time pickers (point zh/date, range en/minute); click the point for its calendar, "
        "click a day in the range for both panels and the time wheels, type in the input and "
        "press Enter — the stage console shows <- controls (and controls.clear on the ×)"
    )
    print(f"    append controls → {send_json(mirror, frame_controls())}")

    step.wait("typewriter: the first product (the splat car)")
    type_out(mirror, SAY_CAR, CAR_TEXT, delay, "car")

    step.wait("the splat car arrives (the payload lands in the slot and opens the box as it gets there)")
    print(
        "    set payload → "
        f"{send_json(mirror, set_addon_payload(CAR_SLOT, {'assets': {'scene': TRUCK_URL}, 'camera': TRUCK_CAMERA}))}"
    )
    grow("splat car")

    step.wait("typewriter: the second product (the shoe)")
    type_out(mirror, SAY_SHOE, SHOE_TEXT, delay, "shoe")

    step.wait("the shoe mesh arrives (the payload lands in the slot)")
    print(
        f"    set payload → {send_json(mirror, set_addon_payload(SHOE_SLOT, {'assets': {'shoe': SHOE_URL}}))}"
    )
    grow("shoe mesh")

    step.wait("typewriter: the note about the code under review")
    type_out(mirror, SAY_PATCH, PATCH_TEXT, delay, "code note")

    step.wait("the editor arrives (the code lands in the slot as a parameter; Monaco is pulled when the payload gets there — ADR 0015)")
    print(
        "    set payload → "
        f"{send_json(mirror, set_addon_payload(CODE_SLOT, {'code': PATCH_CODE, 'lang': 'rust'}))}"
    )
    grow("code editor")

    step.wait("edit a couple of lines and press Ctrl/Cmd+S: the stage console shows `<-` submit + this node's id + {code, lang}")

    step.wait("typewriter: the last paragraph — the graph (this thing growing itself into a picture)")
    type_out(mirror, SAY_GRAPH, GRAPH_TEXT, delay, "graph")
    grow("graph paragraph")

    step.wait("focus the graph: the equivalent of a search — the camera flies to the accrete/content/transport cluster")
    focus_payload = {"focus": {"ids": ["accrete", "content", "transport"], "seq": 1}}
    print(
        f"    focus delta → {send_json(mirror, append_update(GRAPH_UPDATES_SLOT, 'graph-focus', focus_payload))}"
    )
    time.sleep(1.2)

    print(
        "\nDone. On the left is the permanent graph (drag to turn, wheel to zoom, click a node to send"
        " an event up); on the right the message stream, the line at 30 days, a review table you can"
        " submit, and an editor that hands code back."
    )


if __name__ == "__main__":
    sys.exit(main())