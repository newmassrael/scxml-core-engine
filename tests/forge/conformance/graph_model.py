# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An independent model of the graph statements, and the cases it writes
(docs/adr/0165, D2, C9 and step 4 of its order of work).

The library of the graph statements numbers a graph's vertices by their keys,
searches it by breadth-first search, Dijkstra's algorithm and Kahn's algorithm,
and writes each answer back by key. This file is a second reading of what D2
says the answers are, written from the record and not from the library, and it
states no algorithm the library runs:

* the vertices reached are the least fixed point of one step from the roots,
  reached by iterating the step from the roots until nothing is added (Kleene;
  Abiteboul, Hull and Vianu 1995, chapter 12);
* a vertex's label is the least of the labels of its walks, the sum of the
  weights and then the count of arcs, found by relaxing every arc until no label
  falls (Bellman 1958; Ford 1956);
* the arc a vertex keeps is, of the arcs into it whose tail's label plus the
  arc's is its label, the one of the least tail key and then the least entry
  key; `first` is the vertex after the root on the walk of those arcs;
* the topological order takes, each time, the least vertex no arc from a vertex
  of its scope not yet taken enters (Kahn 1962), found by looking at every
  vertex each time; the witness cycle of what it leaves follows the least
  predecessor among them from the least of them;
* a prune keeps the vertices reached and the entries whose two ends it keeps,
  or, where one table is both, the entries whose keys it keeps.

Keys are compared by the one comparison of docs/adr/0151, D2: an integer by its
number, a record by its fields in order, a text by its UTF-8 bytes.

C2's laws are checked on each answer before a case is written: every root is
reached with the label zero; no arc from a vertex reached leads to a vertex
whose label is above its tail's plus the arc's (Bellman's condition); each
vertex's kept arc is tight and its walk of parents ends at a root; every arc
between two vertices the order took goes forward in it; the witness is a cycle
of vertices the order left, and every vertex it left is reached from the
witness's cycle or lies on it; and a prune leaves no entry with an end it
removed.

It writes `graph_cases.json`: from recorded seeds, graphs of at most
`VERTICES` vertices and `ENTRIES` entries of `edges` (the size bound the cases
name), over keys of an integer, a record and a text, with parallel arcs, loops,
symmetric graphs, one table that is both, weights of zero, ends that are no
vertex, no root among the vertices, and ties of every kind; and each with its
answers. `backends/rust/forge-conformance/tests/forge_graph.rs` holds the
library to them.
"""

from __future__ import annotations

import json
from pathlib import Path

CASES = Path("tests/forge/conformance/graph_cases.json")

#: The size bound the cases are drawn under: the bound of `nodes` and of
#: `edges` each case's tables are declared with.
VERTICES = 8
ENTRIES = 12

#: The kinds of key, each with its seeds.
SEEDS = {
    "integer": tuple(165_401 + i for i in range(24)),
    "record": tuple(165_501 + i for i in range(16)),
    "text": tuple(165_601 + i for i in range(16)),
}

#: How each case's graph is drawn, in turn, so that every kind is drawn under
#: every key.
SHAPES = (
    "directed",
    "symmetric",
    "one-table",
    "zero-weights",
    "ties",
    "no-root",
    "acyclic",
    "dangling",
)

#: The texts a text key is drawn from: a prefix before what extends it, a
#: capital before a small letter, the empty text, and letters past ASCII of two
#: and three UTF-8 bytes, whose bytes order them by their code points.
TEXTS = (
    "a",
    "ab",
    "abc",
    "B",
    "b",
    "ba",
    "z",
    "\N{LATIN SMALL LETTER E WITH ACUTE}",
    "\N{LATIN CAPITAL LETTER A WITH MACRON}",
    "\N{LATIN SMALL LETTER A WITH RING BELOW}",
    "",
    "Z9",
)


def order(kind: str, key):
    """The place of `key` in the one comparison of its kind."""
    if kind == "integer":
        return key
    if kind == "record":
        return tuple(key)
    return key.encode("utf-8")


def vertex_key(kind: str, rng):
    if kind == "integer":
        return rng.pick((0, 1, 2, 3, 5, 8, 13, 21, 34, 2**32, 2**63, 2**64 - 1))
    if kind == "record":
        return [rng.between(0, 2), rng.between(0, 3)]
    return rng.pick(TEXTS)


def draw(kind: str, shape: str, seed: int, split_mix) -> dict:
    """A graph and its roots, drawn from `seed` to reach what `shape` names."""
    rng = split_mix(seed)
    count = rng.between(1, VERTICES)
    nodes = []
    for _ in range(4 * VERTICES):
        if len(nodes) == count:
            break
        key = vertex_key(kind, rng)
        if key not in nodes:
            nodes.append(key)
    # Keys that are no vertex, which an end or a root may name.
    strangers = []
    for _ in range(16):
        key = vertex_key(kind, rng)
        if key not in nodes and key not in strangers:
            strangers.append(key)
    heaviest = 0 if shape == "zero-weights" else (1 if shape == "ties" else 4)
    entries = []
    if shape == "one-table":
        # Each vertex's entry is its arc too, `key -> row.to`, as a map of
        # parent pointers is; an end may be no vertex.
        for key in nodes:
            to = rng.pick(strangers) if strangers and rng.below(6) == 0 else rng.pick(nodes)
            entries.append({"key": key, "tail": key, "head": to, "weight": rng.between(0, heaviest)})
    else:
        used = set()
        for _ in range(rng.between(0, ENTRIES)):
            ekey = rng.between(0, 40)
            if ekey in used:
                continue
            used.add(ekey)
            ends = []
            for _ in range(2):
                if strangers and (shape == "dangling" or rng.below(10) == 0) and rng.below(3) == 0:
                    ends.append(rng.pick(strangers))
                else:
                    ends.append(rng.pick(nodes))
            tail, head = ends
            if shape == "acyclic" and order(kind, tail) >= order(kind, head):
                tail, head = head, tail
                if tail == head:
                    continue
            entries.append(
                {"key": ekey, "tail": tail, "head": head, "weight": rng.between(0, heaviest)}
            )
        # A parallel arc, now and then: one more entry of the same ends.
        if entries and len(entries) < ENTRIES and rng.below(2) == 0:
            twin = dict(rng.pick(entries))
            ekey = rng.between(41, 60)
            if ekey not in used:
                twin["key"] = ekey
                entries.append(twin)
    if shape == "no-root":
        roots = [rng.pick(strangers)] if strangers else []
    else:
        roots = []
        for _ in range(rng.between(1, 3)):
            key = rng.pick(nodes) if not strangers or rng.below(5) else rng.pick(strangers)
            if key not in roots:
                roots.append(key)
    return {
        "keys": kind,
        "shape": shape,
        "seed": seed,
        "symmetric": shape == "symmetric",
        "one_table": shape == "one-table",
        "nodes": nodes,
        "edges": entries,
        "roots": roots,
    }


class Graph:
    """The graph a case's tables declare (D1): the vertices, and an arc of each
    entry whose two ends are vertices, both ways on a symmetric graph, a loop
    one arc."""

    def __init__(self, case: dict) -> None:
        kind = case["keys"]
        self.kind = kind
        self.key = lambda k: order(kind, k)
        self.vertices = sorted((tuple_of(k) for k in case["nodes"]), key=self.key)
        held = set(self.vertices)
        self.arcs = []
        for entry in case["edges"]:
            tail, head = tuple_of(entry["tail"]), tuple_of(entry["head"])
            if tail not in held or head not in held:
                continue
            ekey = tuple_of(entry["key"]) if case["one_table"] else entry["key"]
            self.arcs.append((tail, head, entry["weight"], ekey))
            if case["symmetric"] and tail != head:
                self.arcs.append((head, tail, entry["weight"], ekey))
        self.ekey = (lambda k: order(kind, k)) if case["one_table"] else (lambda k: k)
        self.roots = [tuple_of(r) for r in case["roots"] if tuple_of(r) in held]

    def reach(self, roots) -> set:
        reached = set(roots)
        while True:
            grown = reached | {h for t, h, _, _ in self.arcs if t in reached}
            if grown == reached:
                return reached
            reached = grown

    def labels(self, roots, weighted: bool) -> dict:
        label = {r: (0, 0) for r in roots}
        changed = True
        while changed:
            changed = False
            for t, h, w, _ in self.arcs:
                if t not in label:
                    continue
                offered = (label[t][0] + (w if weighted else 0), label[t][1] + 1)
                if h not in label or offered < label[h]:
                    label[h] = offered
                    changed = True
        return label

    def tree(self, roots, weighted: bool) -> dict:
        label = self.labels(roots, weighted)
        parent, via = {}, {}
        for v in label:
            if v in roots:
                continue
            tight = [
                (self.key(t), self.ekey(e), t, e)
                for t, h, w, e in self.arcs
                if h == v
                and t in label
                and (label[t][0] + (w if weighted else 0), label[t][1] + 1) == label[v]
            ]
            _, _, parent[v], via[v] = min(tight, key=lambda c: (c[0], c[1]))
        first = {}
        for v in parent:
            at = v
            while parent[at] not in set(roots):
                at = parent[at]
            first[v] = at
        return {"label": label, "parent": parent, "via": via, "first": first}

    def topological(self, scope) -> dict:
        scope = set(scope)
        inner = [(t, h) for t, h, _, _ in self.arcs if t in scope and h in scope]
        taken = []
        while True:
            free = [
                v
                for v in scope
                if v not in taken and not any(h == v and t not in taken for t, h in inner)
            ]
            if not free:
                break
            taken.append(min(free, key=self.key))
        left = [v for v in self.vertices if v in scope and v not in taken]
        cycle = []
        if left:
            def pred(v):
                return min((t for t, h in inner if h == v and t in left), key=self.key)

            path, seen = [], {}
            x = left[0]
            while x not in seen:
                seen[x] = len(path)
                path.append(x)
                x = pred(x)
            stretch = path[seen[x] :]
            least = min(range(len(stretch)), key=lambda i: self.key(stretch[i]))
            cycle = [stretch[(least - k) % len(stretch)] for k in range(len(stretch))]
        return {"rank": {v: i for i, v in enumerate(taken)}, "cycle": cycle, "left": left}

    def sorted_items(self, mapping: dict):
        return sorted(mapping.items(), key=lambda item: self.key(item[0]))


def tuple_of(key):
    """A record key, a list in JSON, as a value a set can hold."""
    return tuple(key) if isinstance(key, list) else key


def json_of(key):
    """A key as JSON writes it: a record as the list of its fields."""
    return list(key) if isinstance(key, tuple) else key


def check_laws(g: Graph, tree: dict, weighted: bool, reached: set, roots) -> None:
    """C2's laws of a tree, which the answer must keep before it is written."""
    label = tree["label"]
    if set(label) != reached:
        raise SystemExit("graph_model: the labelled vertices are not the vertices reached")
    for r in roots:
        if label[r] != (0, 0):
            raise SystemExit("graph_model: a root's label is not zero")
    for t, h, w, _ in g.arcs:
        if t in label:
            bound = (label[t][0] + (w if weighted else 0), label[t][1] + 1)
            if label[h] > bound:
                raise SystemExit("graph_model: an arc leads below its tail's label")
    for v, p in tree["parent"].items():
        if not label[p] < label[v]:
            raise SystemExit("graph_model: a parent's label is not below its child's")
        at, steps = v, 0
        while at in tree["parent"]:
            at = tree["parent"][at]
            steps += 1
            if steps > len(g.vertices):
                raise SystemExit("graph_model: a walk of parents never reaches a root")
        if at not in roots:
            raise SystemExit("graph_model: a walk of parents ends at no root")


def check_order(g: Graph, scope, topo: dict) -> None:
    """C2's laws of a topological order and its witness."""
    rank = topo["rank"]
    for t, h, _, _ in g.arcs:
        if t in rank and h in rank and not rank[t] < rank[h]:
            raise SystemExit("graph_model: an arc goes backward in the order")
    left = set(topo["left"])
    if left != set(scope) - set(rank):
        raise SystemExit("graph_model: the order leaves other vertices than its scope less it")
    cycle = topo["cycle"]
    if bool(cycle) != bool(left):
        raise SystemExit("graph_model: a witness where nothing is left, or none where something is")
    if cycle:
        arcs = {(t, h) for t, h, _, _ in g.arcs}
        for k, v in enumerate(cycle):
            if v not in left or (v, cycle[(k + 1) % len(cycle)]) not in arcs:
                raise SystemExit("graph_model: the witness is no cycle of what is left")
    # Every vertex left lies on a cycle of vertices left, or is reached from
    # one (Kahn 1962), and the witness lies on one.
    among = [(t, h) for t, h, _, _ in g.arcs if t in left and h in left]

    def reach_among(start) -> set:
        reached = set(start)
        while True:
            grown = reached | {h for t, h in among if t in reached}
            if grown == reached:
                return reached
            reached = grown

    on_cycle = {v for v in left if v in reach_among({h for t, h in among if t == v})}
    if not set(cycle) <= on_cycle or not left <= reach_among(on_cycle):
        raise SystemExit("graph_model: a vertex left lies neither on nor after a cycle")


def answer(case: dict) -> dict:
    """The answers of every statement over the case's graph."""
    g = Graph(case)
    roots = g.roots
    reached = g.reach(roots)
    out = {"reach": [json_of(v) for v in g.vertices if v in reached]}
    for name, weighted in (("breadth_first", False), ("shortest_paths", True)):
        tree = g.tree(roots, weighted)
        check_laws(g, tree, weighted, reached, roots)
        if name == "breadth_first":
            values = {"hops": [[json_of(v), lab[1]] for v, lab in g.sorted_items(tree["label"])]}
        else:
            values = {"distance": [[json_of(v), lab[0]] for v, lab in g.sorted_items(tree["label"])]}
        for result in ("parent", "first", "via"):
            values[result] = [[json_of(v), json_of(x)] for v, x in g.sorted_items(tree[result])]
        out[name] = values
    for name, scope in (
        ("topological_order", list(g.vertices)),
        ("topological_order_from", sorted(reached, key=g.key)),
    ):
        topo = g.topological(scope)
        check_order(g, scope, topo)
        out[name] = {
            "rank": [[json_of(v), r] for v, r in g.sorted_items(topo["rank"])],
            "cycle": [json_of(v) for v in topo["cycle"]],
            "acyclic": not topo["left"],
        }
    kept = [k for k in case["nodes"] if tuple_of(k) in reached]
    if case["one_table"]:
        kept_edges = [e["key"] for e in case["edges"] if tuple_of(e["key"]) in reached]
    else:
        kept_edges = [
            e["key"]
            for e in case["edges"]
            if tuple_of(e["tail"]) in reached and tuple_of(e["head"]) in reached
        ]
    for e in case["edges"]:
        if e["key"] not in kept_edges:
            continue
        ends = (e["key"],) if case["one_table"] else (e["tail"], e["head"])
        if any(tuple_of(end) not in reached for end in ends):
            raise SystemExit("graph_model: a prune keeps an entry with an end it removed")
    out["prune"] = {
        "nodes": kept,
        "edges": kept_edges,
        "removed": len(case["nodes"]) - len(kept),
    }
    return out


def validate() -> None:
    """The model's comparison is the record's: a text's prefix before what
    extends it and its code points' order; a record by its first field that
    differs."""
    texts = sorted(TEXTS, key=lambda t: order("text", t))
    if texts.index("a") > texts.index("ab") or texts.index("B") > texts.index("b"):
        raise SystemExit("graph_model: a text is not ordered by its UTF-8 bytes")
    if not order("record", [0, 9]) < order("record", [1, 0]):
        raise SystemExit("graph_model: a record is not ordered by its first field")


def regenerate(split_mix) -> tuple[str, str]:
    """The text of graph_cases.json and a report, the seeds drawn by split_mix,
    the generator gen_cases.py draws every case by."""
    validate()
    cases = []
    for kind, seeds in SEEDS.items():
        for i, seed in enumerate(seeds):
            case = draw(kind, SHAPES[i % len(SHAPES)], seed, split_mix)
            case["answers"] = answer(case)
            cases.append(case)
    text = json.dumps(
        {
            "about": (
                "Cases of the graph statements (docs/adr/0165, D2), written by an independent "
                "model (tests/forge/conformance/graph_model.py) from recorded seeds, each a "
                "graph's tables in the order their entries were put and the answers of every "
                "statement over them, results in the ascending order of their keys."
            ),
            "bound": {"vertices": VERTICES, "entries": ENTRIES},
            "cases": cases,
        },
        indent=1,
        ensure_ascii=False,
    )
    return text + "\n", f"graph_cases.json: {len(cases)} cases of at most {VERTICES} vertices"
