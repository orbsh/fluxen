#!/usr/bin/env python3
"""FoF walkthrough demo: one chat box whose charts are FoF Addon modules.

FoF (Form of Figures, ~/world/fof) is the grammar-driven chart engine whose wasm
carrier crosses the fluxen Addon boundary (`assets/modules/fof/index.js`). The
charts below are ordinary `addon` nodes; each one mounts from a `data` slot and
takes later updates through a normal list slot.

Steps (each waits for one Enter; --auto [SECONDS] runs unattended):

  1  send 00.main.yaml      the two-column shell (left graph, right stream)
  2  append the message row  paragraphs + three FoF addon hosts; the chart areas
                             open only when their payload lands (ADR 0012)
  3  type the intro
  4  mount the trend chart  a line with three series, `presentation` marks
                             [line, point], hover + multi-select + y brush
  5  one update per day     the line grows by row deltas (`row_delta.append`)
  6  mount the top-N chart  bar with `series` + `top_n` transform keeping the
                             two best products per category
  7  mount the polar donut  `aggregate` + `percent` transforms plus weighted
                             polar categories, drawn as a donut (`donut_hole` option)
  8  mount the table view   the same trend rows through `options.table`: sortable
                             headers, filter, pagination, column visibility and
                             double-click cell editing over FoF's `table_model`
  9  type the summary

The charts also enable FoF v2's built-in controls overlay (`options.controls`):
coordinate/mark/stack switches, OKLCH lightness/chroma sliders, category colours
and legend toggles. Interaction: hover a mark for the FoF tooltip and guide
(vertical guide with cross-series comparison on the line chart, bar-top guide on
the bar chart, radial/ring guide on the polar chart), click the legend to toggle
a series, click a mark to select, drag on the y axis to brush; every FoF event
goes up through the Addon sink `fof/select` and appears in the stage console
(`<- fof/select`).

Usage:
  python3 examples/walkthrough_fof.py [--host 127.0.0.1] [--port 3002]
                                      [--auto [SECONDS]] [--delay SECONDS]

Needs FoF built and copied next to `assets/modules/fof/index.js` (see
assets/modules/fof/README.md). Run from the repo root; Ctrl-C quits.
"""

import argparse
import json
import math
import sys
import time

from walkthrough import (
    Mirror,
    Step,
    append_update,
    frame_seed_text,
    send_json,
    set_addon_payload,
    text_node,
    type_out,
)

FOF_URL = "/assets/fof/index.js"
FOF_SINK = "fof/select"

TREND_SLOT = "trend"
TOP_SLOT = "top"
DONUT_SLOT = "donut"
TABLE_SLOT = "table"
INTRO = "fof_intro"
TOP_TEXT = "fof_top_text"
DONUT_TEXT = "fof_donut_text"
TABLE_TEXT = "fof_table_text"
SUMMARY = "fof_summary"

DEPTS = ("R&D", "Marketing", "Operations")
TAIL_DAYS = range(6, 16)  # days 6..15 arrive one frame at a time

INTRO_TEXT = """**Four small figures, one grammar.** Every chart in this box is a FoF Addon module: the spec is plain JSON, the data table is rows with ids, and the engine derives scales, axes, geometry and hit testing. The handle that produced this row only had to send payloads and row deltas — no chart options, no library-specific dataset shape. The built-in controls overlay shows FoF v2's readable/writable surface: coordinate, mark and stack choices, OKLCH lightness/chroma, category colours and legend visibility."""

TOP_TEXT = """The second chart is a bar chart whose spec declares `series` and a `top_n` transform (`count: 2`). FoF evaluates transforms on the rows before drawing: each category keeps only its two best products, and the result is still an ordinary bar chart with band x, linear y, and a colour band for the category."""

DONUT_TEXT = """The third chart changes the coordinate, not the mark: `coordinate: polar` with weighted category bands (`axis_layout.category_weights`) and `unit_extent` turns the same bar mark into a pie ring. Two transforms prepare the rows — `aggregate` sums each department and `percent` turns that total into a share — and the `donut_hole` style option opens the ring."""

TABLE_TEXT = """The fourth is not a new data shape but another display mode: `options.table` hands the same id-keyed rows to FoF's table view model. Click a header to cycle sort, type in the filter box (string columns match substring, numeric columns match parsed value), page through rows, toggle column visibility, and double-click a cell to edit it (commits emit `table_edit`)."""

SUMMARY_TEXT = """**Summary:** the line grew from five to fifteen days through `row_delta.append` updates without resending history; the top-N bar kept two products per category by declaration; the polar weighted bar turned aggregated shares into a ring; and the table view exposed the same rows with sorting, filtering, paging and editing. Hover, click, y-brush and table events land in the Addon sink `fof/select` (watch the `<-` lines in the stage console)."""


def fof_node(slot, options=None):
    """An Addon host pointed at FoF; data is a payload slot, updates a list slot."""
    node = {
        "type": "addon",
        "url": FOF_URL,
        "attrs": {"class": "addon-fof"},
        "data": {"slot": slot},
        "updates": {"slot": f"{slot}_updates"},
        "sink": {"dest": FOF_SINK},
    }
    if options is not None:
        node["options"] = options
    return node


def trend_day_rows(day_index):
    """Three department rows for one UTC day."""
    day = f"2026-12-{day_index:02d}"
    rows = []
    for dept_index, dept in enumerate(DEPTS):
        value = round(
            3.7 + 0.12 * math.sin(day_index * 0.7 + dept_index * 0.8) + 0.03 * dept_index,
            2,
        )
        rows.append(
            {
                "id": f"trend-{day_index}-{dept_index}",
                "fields": {"day": day, "avg": value, "dept": dept},
            }
        )
    return rows


def trend_spec(initial_rows):
    return {
        "spec": {
            "coordinate": "cartesian",
            "data": {"rows": initial_rows},
            "series": {"field": "dept"},
            "presentation": {"marks": ["line", "point"], "stack": ["y", "off"]},
            "interaction": {
                "hover": True,
                "select": "multi",
                "brush": "y",
                "tooltip": {"title": "day", "fields": ["dept", "avg"]},
            },
            "mark": "line",
            "line": {"smooth": True, "fill": True},
            "encoding": {
                "x": {"field": "day", "scale": "time"},
                "y": {"field": "avg", "scale": "linear"},
                "color": {"field": "dept", "scale": "band"},
            },
        }
    }


def top_spec():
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
            "data": {"rows": rows},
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


def donut_spec():
    rows = [
        {"id": "rd", "fields": {"dept": "R&D", "score": 3.9}},
        {"id": "mkt", "fields": {"dept": "Marketing", "score": 4.1}},
        {"id": "ops", "fields": {"dept": "Operations", "score": 3.7}},
    ]
    return {
        "spec": {
            "coordinate": "polar",
            "data": {"rows": rows},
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
        }
    }


def table_payload(rows):
    return {"data": {"rows": rows}, "state": {"selection": [rows[0]["id"]]}}


def frame_message():
    """One message row: paragraphs and FoF addon hosts (three charts + table), all slot-bound."""
    return {
        "action": "append",
        "slot": "chat",
        "data": {
            "type": "frame",
            "children": [
                text_node(INTRO, "block"),
                fof_node(TREND_SLOT, {"controls": True}),
                text_node(TOP_TEXT, "gear"),
                fof_node(TOP_SLOT, {"controls": True}),
                text_node(DONUT_TEXT, "ring"),
                fof_node(DONUT_SLOT, {"controls": True, "style": {"donut_hole": 0.35}}),
                text_node(TABLE_TEXT, "block"),
                fof_node(
                    TABLE_SLOT,
                    {"table": True, "view": {"page_size": 5, "sort": [{"field": "avg", "order": "desc"}]}},
                ),
                text_node(SUMMARY, "block"),
            ],
        },
    }


def main():
    ap = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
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
    print("fluxen FoF walkthrough — open the UI (e.g. http://localhost:3002?codec=json) and we start.")

    def push_file(fname):
        return mirror.send(open(f"examples/yaml/{fname}", encoding="utf-8").read())

    step.wait("send 00.main.yaml")
    print(f"    send → {push_file('00.main.yaml')}")

    step.wait("the message row arrives (three FoF chart hosts, all slot-bound; charts open when payloads land)")
    print(f"    append row → {send_json(mirror, frame_message())}")
    for slot in (INTRO, TOP_TEXT, DONUT_TEXT, TABLE_TEXT, SUMMARY):
        print(f"    seed slot  → {send_json(mirror, frame_seed_text(slot))}")

    step.wait("typewriter: the intro")
    type_out(mirror, INTRO, INTRO_TEXT, delay, "intro")

    step.wait("mount the trend chart (line + three series + hover/select/brush)")
    initial = trend_day_rows(1) + trend_day_rows(2) + trend_day_rows(3) + trend_day_rows(4) + trend_day_rows(5)
    print(f"    trend payload → {send_json(mirror, set_addon_payload(TREND_SLOT, trend_spec(initial)))}")

    step.wait(f"one update per day, {len(list(TAIL_DAYS))} days (row_delta.append grows the line)")
    for day_index in TAIL_DAYS:
        rows = trend_day_rows(day_index)
        body = [append_update(f"{TREND_SLOT}_updates", f"trend-day-{day_index}", {"row_delta": {"append": rows}})]
        print(f"    [{day_index - 5}/10] 2026-12-{day_index:02d} → {send_json(mirror, body)}")
        time.sleep(0.12)

    step.wait("typewriter: the top-N explanation")
    type_out(mirror, TOP_TEXT, TOP_TEXT, delay, "top text")

    step.wait("mount the top-N bar chart (series + top_n count 2 per category)")
    print(f"    top payload → {send_json(mirror, set_addon_payload(TOP_SLOT, top_spec()))}")

    step.wait("typewriter: the polar donut explanation")
    type_out(mirror, DONUT_TEXT, DONUT_TEXT, delay, "donut text")

    step.wait("mount the polar donut (aggregate + percent + weighted categories, donut_hole 0.35)")
    print(f"    donut payload → {send_json(mirror, set_addon_payload(DONUT_SLOT, donut_spec()))}")

    step.wait("typewriter: the table view explanation")
    type_out(mirror, TABLE_TEXT, TABLE_TEXT, delay, "table text")

    step.wait("mount the table view (same trend rows, sort/filter/paging/edit via table_model)")
    table_rows = [row for day in range(1, 16) for row in trend_day_rows(day)]
    print(f"    table payload → {send_json(mirror, set_addon_payload(TABLE_SLOT, table_payload(table_rows)))}")

    step.wait("typewriter: the summary")
    type_out(mirror, SUMMARY, SUMMARY_TEXT, delay, "summary")

    step.wait("hover / click / drag on the charts; watch `<- fof/select` in the stage console")

    print(
        "\nDone. In the box: a 15-day line grown by row deltas, a top-2 product bar,"
        " an aggregated polar donut, and a table view of the trend rows — all FoF v2,"
        " all via the Addon boundary."
    )


if __name__ == "__main__":
    sys.exit(main())
