#!/usr/bin/env python3
"""Minimal backend for the fluxen `tag` component (ADR 0111).

Run: python3 examples/tag_backend.py

The component sends an Outflow `{dest, id?, data}` on its dest:
    data = ["add", []]              open the root menu
    data = ["add", [1]]             select/drill node 1 (asks for its children)
    data = ["add", [1, 5]]          select/drill 1/5
    data = ["delete", [1, 5]]       clear the association (path matches/prefix)

The backend finds the row/tree from `id` (example: `task:t1:tag:tree1`), updates its
storage, and answers with a frame that writes the `options` and/or `value` data slots.
Fluxen data-slot writes carry a node whose `slot.value.default` is the payload.
"""

from __future__ import annotations

import json
from typing import Any

# One tag tree: id -> display name, and parent id -> children.
ROOTS = [(1, "团队"), (2, "个人"), (3, "归档")]
CHILDREN: dict[int, list[tuple[int, str]]] = {
    1: [(4, "设计"), (5, "开发")],
    5: [(6, "前端"), (7, "后端")],
    4: [(8, "品牌")],
}


def value_node(payload: Any) -> dict[str, Any]:
    """Fluxen data slots carry a node; `slot.value.default` is the slot's value (ADR 0012)."""
    return {"type": "text", "slot": {"value": {"default": payload}}}


def set_frame(slot: str, payload: Any) -> dict[str, Any]:
    return {"action": "set", "slot": slot, "data": value_node(payload)}


class TagBackend:
    """In-memory producer for one tag component; slot names live in the frame."""

    def __init__(
        self,
        *,
        dest: str = "jobs.ops",
        node_id: str = "task:t1:tag:tree1",
        value_slot: str = "tag.value",
        options_slot: str = "tag.options",
    ) -> None:
        self.dest = dest
        self.node_id = node_id
        self.value_slot = value_slot
        self.options_slot = options_slot
        self.path: list[tuple[int, str]] = [(1, "团队"), (4, "设计")]

    def _node(self, node_id: int) -> tuple[int, str] | None:
        for oid, name in ROOTS:
            if oid == node_id:
                return oid, name
        for children in CHILDREN.values():
            for oid, name in children:
                if oid == node_id:
                    return oid, name
        return None

    def _path(self, ids: list[Any]) -> list[tuple[int, str]] | None:
        """Resolve and validate a path of ids against the tree."""
        out: list[tuple[int, str]] = []
        parent: int | None = None
        for raw in ids:
            if not isinstance(raw, int):
                return None
            node = self._node(raw)
            if node is None:
                return None
            allowed = ROOTS if parent is None else CHILDREN.get(parent, [])
            if node not in allowed:
                return None
            out.append(node)
            parent = raw
        return out

    def _children(self, parent: int | None) -> list[list[Any]]:
        items = ROOTS if parent is None else CHILDREN.get(parent, [])
        return [[oid, name] for oid, name in items]

    def handle(self, outflow: dict[str, Any]) -> list[dict[str, Any]]:
        """Handle one component outflow and return a downlink frame (action list)."""
        if outflow.get("dest") != self.dest or outflow.get("id") != self.node_id:
            raise ValueError("unexpected destination/id")
        data = outflow.get("data") or []
        if not isinstance(data, list) or not data:
            raise ValueError("bad tag op")
        op = data[0]
        ids = data[1] if len(data) > 1 and isinstance(data[1], list) else []

        if op == "add":
            if not ids:
                # Open the root level: do not change the current association.
                return [set_frame(self.options_slot, ["option", 1, self._children(None)])]
            path = self._path(ids)
            if path is None:
                return [set_frame(self.options_slot, ["option", 1, []])]
            self.path = path
            children = self._children(path[-1][0])
            frame = [set_frame(self.options_slot, ["option", len(path) + 1, children])]
            if children:
                # Keep the capsule in sync at every selected prefix; an empty option list already
                # closes the menu, but a leaf still gets the new value written.
                frame.append(set_frame(self.value_slot, [[i, n] for i, n in path]))
            else:
                frame.append(set_frame(self.value_slot, [[i, n] for i, n in path]))
            return frame

        if op == "delete":
            current_ids = [i for i, _ in self.path]
            if not ids or current_ids[: len(ids)] == ids or ids[: len(current_ids)] == current_ids:
                self.path = []
            return [
                set_frame(self.options_slot, ["option", 1, []]),
                set_frame(self.value_slot, [[i, n] for i, n in self.path]),
            ]

        raise ValueError(f"unknown tag op: {op!r}")


def demo() -> None:
    backend = TagBackend()
    print("path", backend.path)
    outflows = [
        {"dest": "jobs.ops", "id": "task:t1:tag:tree1", "data": ["add", []]},
        {"dest": "jobs.ops", "id": "task:t1:tag:tree1", "data": ["add", [1]]},
        {"dest": "jobs.ops", "id": "task:t1:tag:tree1", "data": ["add", [1, 5]]},
        {"dest": "jobs.ops", "id": "task:t1:tag:tree1", "data": ["add", [1, 5, 6]]},
        {"dest": "jobs.ops", "id": "task:t1:tag:tree1", "data": ["delete", [1, 5, 6]]},
    ]
    for outflow in outflows:
        print("OUT ", json.dumps(outflow, ensure_ascii=False))
        print("IN  ", json.dumps(backend.handle(outflow), ensure_ascii=False))


if __name__ == "__main__":
    demo()
