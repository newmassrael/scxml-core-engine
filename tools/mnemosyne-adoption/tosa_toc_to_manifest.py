#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""
Convert the vendored TOSA specification (Arm, release v1.1.0) into the inputs of
the `tosa` Mnemosyne workspace (docs/spec/tosa, ADR 0177 D3): a section manifest
for `import-sections`, the anchor map medium-forge locates sections with, and the
coverage classification of every section.

Adoption tooling, not part of the SCE engine. Deterministic (same vendored HTML
in, byte-identical JSON out) and standard library only, as the W3C SCXML
converter beside it is.

Section-id naming policy (SSOT: this module). Ids are stored BARE; the
citation form adds the sigil (`§tosa-2.13.2`):
  * a numbered heading keeps its label, trailing dot dropped:
        "2.13.2. RESCALE"            -> tosa-2.13.2
  * an unnumbered heading (TOSA's h5 under a numbered one) is the enclosing
    section's id plus its anchor, underscores turned into hyphens:
        "Integer Precision Requirements" (#_integer_precision_requirements,
        under 1.11.2)               -> tosa-1.11.2-integer-precision-requirements
  * front matter (the title, the licence preamble) carries no label and no
    enclosing section, so it is no section.

Coverage classification (SSOT: this module, `classify`). Every section is one of
Mnemosyne's three expectations, and the rule that decides it is written here
rather than applied by hand, so a new TOSA pin re-derives it:
  * an operator section (2.N.M) is normative when one row of its "Supported
    Data Types" table is reachable from PRO-INT and the admitted extensions
    alone (ADR 0177 D2), and out_of_scope_here otherwise;
  * an extension section (6.2.N) is normative when its status is Complete and
    PRO-INT is among its compatible profiles; that same rule is what decides
    the admitted extensions;
  * every other section is classified in CURATED, with its reason, except
    that a section under an out_of_scope_here heading inherits it;
A section neither rule nor CURATED decides is an error: a new heading in a
new release is a decision, not a default.

Usage:
    python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py \
        --anchor-map out/tosa-anchor-map.json
    python3 <mnemosyne>/tools/medium-forge/convert.py ... --out out/   # anchors.json
    python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py \
        --epub-anchors out/anchors.json --manifest out/tosa-manifest.json \
        --coverage out/tosa-coverage.json
    python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py \
        --apply-coverage --cli <pinned mnemosyne-cli> [--dry-run]
"""

import argparse
import json
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

TOSA_URL = "https://arm.github.io/tosa-specification/releases/v1.1.0/"
SOURCE_REVISION = "v1.1.0"
NAMESPACE = "tosa"
PARENT_DOC = "tosa"

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent.parent
DEFAULT_HTML = HERE / "spec-snapshot" / "tosa" / "tosa-1.1.0.html"
WORKSPACE = REPO_ROOT / "docs" / "spec" / "tosa"
STORE = WORKSPACE / ".atomic" / "workspace.atomic.json"

# "2.13.2. RESCALE": TOSA ends every label with a dot.
LABEL_RE = re.compile(r"^(\d+(?:\.\d+)*)\.\s+(.*)$", re.DOTALL)
HEADING_TAGS = {"h1", "h2", "h3", "h4", "h5", "h6"}
DROP_TEXT_TAGS = {"script", "style"}
# Elements whose boundary separates words: "<p>Status: Complete</p><p>Compatible
# profiles: ...</p>" is two phrases, whatever whitespace the HTML has between them.
BLOCK_TAGS = {"p", "div", "br", "li", "dt", "dd", "pre", "table", "tr", "td", "th"}

# The profile every admitted row starts from (ADR 0177 D2).
BASE_PROFILE = "PRO-INT"

NORMATIVE = "normative"
OUT_OF_SCOPE = "out_of_scope_here"
INFORMATIONAL = "informational"

_FP_REASON = (
    "Floating-point compliance is a tolerance, which Axis 1 excludes; the kind admits "
    "PRO-INT only (ADR 0177 D2)."
)
_INTRO = "Introductory prose; it states no requirement an implementation satisfies."
_GROUP = (
    "A heading that groups the operator sections below it; each operator section "
    "carries its own classification."
)

# Every section the two derived rules do not decide, with its reason.
CURATED = {
    "tosa-1": (INFORMATIONAL, "Chapter heading of the introduction; its subsections carry the requirements."),
    "tosa-1.1": (INFORMATIONAL, _INTRO),
    "tosa-1.2": (INFORMATIONAL, _INTRO),
    "tosa-1.3": (INFORMATIONAL, _INTRO),
    "tosa-1.4": (INFORMATIONAL, _INTRO),
    "tosa-1.5": (INFORMATIONAL, "How Arm selects operators for the specification; no requirement on an implementation."),
    "tosa-1.6": (INFORMATIONAL, "Versioning of the specification itself; the ledger pins one release (ADR 0177 D3)."),
    "tosa-1.6.1": (INFORMATIONAL, "Compatibility between releases; the ledger pins one release (ADR 0177 D3)."),
    "tosa-1.6.1-broadcasting": (INFORMATIONAL, "A note on compatibility between releases; the rule itself is 1.12.3."),
    "tosa-1.6.1-matmul-and-matmul-t": (INFORMATIONAL, "A note on compatibility between releases; MATMUL is 2.3.9."),
    "tosa-1.6.2": (INFORMATIONAL, "Versioning of operators between releases; the ledger pins one release (ADR 0177 D3)."),
    "tosa-1.7": (NORMATIVE, "Defines a profile and what implementing one means; PRO-INT is the kind's profile."),
    "tosa-1.8": (NORMATIVE, "Defines levels; the kind runs at No level (ADR 0177 D2)."),
    "tosa-1.9": (INFORMATIONAL, "Lists the status of each profile and extension; Appendix B carries the tables."),
    "tosa-1.10": (NORMATIVE, "The number formats the integer operators are defined over."),
    "tosa-1.10.1": (NORMATIVE, "Maps each extension to the data types it adds, which decides the admitted types."),
    "tosa-1.11": (NORMATIVE, "Defines compliance, the condition every backend is held to (ADR 0177 D2)."),
    "tosa-1.11.1": (NORMATIVE, "Graph compliance: tosa_valid, tosa_error and tosa_unpredictable."),
    "tosa-1.11.2": (NORMATIVE, "Integer profile compliance, the bit-exact condition of ADR 0177 D2."),
    "tosa-1.11.2-integer-precision-requirements": (NORMATIVE, "Integer results must be exact."),
    "tosa-1.11.3": (OUT_OF_SCOPE, _FP_REASON),
    "tosa-1.11.3-floating-point-precision-requirements": (OUT_OF_SCOPE, _FP_REASON),
    "tosa-1.11.3-operator-sequence-precision-requirement": (OUT_OF_SCOPE, _FP_REASON),
    "tosa-1.11.3-dot-product-accuracy-requirements": (OUT_OF_SCOPE, _FP_REASON),
    "tosa-1.12": (NORMATIVE, "Tensor definitions every operator is written against."),
    "tosa-1.12.1": (NORMATIVE, "Tensors: element types, shapes and their limits."),
    "tosa-1.12.2": (NORMATIVE, "Data layouts the operators read and write."),
    "tosa-1.12.3": (NORMATIVE, "Broadcasting of the elementwise operators."),
    "tosa-1.13": (NORMATIVE, "Integer behaviour, the arithmetic PRO-INT is defined by."),
    "tosa-1.13.1": (NORMATIVE, "Quantization: zero points and their checks."),
    "tosa-1.13.2": (NORMATIVE, "Precision scaling: apply_scale and the rounding of RESCALE."),
    "tosa-1.13.3": (NORMATIVE, "Integer convolutions and their accumulators."),
    "tosa-1.13.4": (NORMATIVE, "Integer elementwise operators and their saturation."),
    "tosa-1.13.5": (NORMATIVE, "General unary functions and the TABLE lookup they are built on."),
    "tosa-1.14": (NORMATIVE, "Reporting errors: REQUIRE, ERROR_IF and the graph result."),
    "tosa-1.15": (INFORMATIONAL, "Other publications; no requirement."),
    "tosa-2": (INFORMATIONAL, "Chapter heading of the operators; each operator section carries its own classification."),
    "tosa-2.1": (NORMATIVE, "Operator arguments: how every operator's inputs, attributes and outputs are typed."),
    "tosa-2.2": (NORMATIVE, "Operator graphs and tosa_execute_graph, the function a document denotes (ADR 0177 D2)."),
    "tosa-2.3": (INFORMATIONAL, _GROUP),
    "tosa-2.4": (INFORMATIONAL, _GROUP),
    "tosa-2.5": (INFORMATIONAL, _GROUP),
    "tosa-2.6": (INFORMATIONAL, _GROUP),
    "tosa-2.7": (INFORMATIONAL, _GROUP),
    "tosa-2.8": (INFORMATIONAL, _GROUP),
    "tosa-2.9": (INFORMATIONAL, _GROUP),
    "tosa-2.10": (INFORMATIONAL, _GROUP),
    "tosa-2.11": (INFORMATIONAL, _GROUP),
    "tosa-2.12": (INFORMATIONAL, _GROUP),
    "tosa-2.13": (INFORMATIONAL, _GROUP),
    "tosa-2.14": (INFORMATIONAL, _GROUP),
    "tosa-2.15": (OUT_OF_SCOPE, "Custom operators are defined by the implementation; the kind lowers only the operators of the specification (ADR 0177 D4)."),
    "tosa-2.16": (OUT_OF_SCOPE, "Control flow belongs to EXT-CONTROLFLOW, which is Experimental (ADR 0177 D2)."),
    "tosa-2.17": (OUT_OF_SCOPE, "Variables belong to EXT-VARIABLE, which is Experimental (ADR 0177 D2, D6)."),
    "tosa-2.18": (INFORMATIONAL, _GROUP),
    "tosa-3": (NORMATIVE, "An enumerated attribute must carry a valid enumerant of its type."),
    "tosa-3.1": (NORMATIVE, "resize_mode_t, an attribute of RESIZE, a PRO-INT operator."),
    "tosa-3.2": (NORMATIVE, "acc_type_t, the accumulator attribute of the PRO-INT pooling operators."),
    "tosa-3.3": (OUT_OF_SCOPE, "var_t types VARIABLE, which belongs to EXT-VARIABLE, an Experimental extension (ADR 0177 D2)."),
    "tosa-3.4": (NORMATIVE, "nan_propagation_mode_t, an attribute PRO-INT operators carry and must accept."),
    "tosa-3.5": (NORMATIVE, "rounding_mode_t, the rounding attribute of RESCALE."),
    "tosa-3.6": (OUT_OF_SCOPE, "block_shape_t types the MX formats, which are floating point and Experimental (ADR 0177 D2)."),
    "tosa-4": (INFORMATIONAL, "Chapter heading of the pseudocode; each helper section carries its own classification."),
    "tosa-4.1": (NORMATIVE, "for_each, used by the operation functions."),
    "tosa-4.2": (NORMATIVE, "for_each_data_position, used by the operation functions."),
    "tosa-4.3": (NORMATIVE, "for_data_positions, used by the operation functions."),
    "tosa-4.4": (NORMATIVE, "next(iterator, d), used by the operation functions."),
    "tosa-4.5": (NORMATIVE, "Operator validation helpers: REQUIRE, ERROR_IF and the level checks."),
    "tosa-4.6": (INFORMATIONAL, "Heading of the tensor access helpers; each helper carries its own classification."),
    "tosa-4.6.1": (NORMATIVE, "Tensor utilities: index to offset, size and rank."),
    "tosa-4.6.2": (NORMATIVE, "tensor_read, through which every operation function reads."),
    "tosa-4.6.3": (NORMATIVE, "tensor_write, through which every operation function writes."),
    "tosa-4.6.4": (OUT_OF_SCOPE, "Variable tensors belong to EXT-VARIABLE, an Experimental extension (ADR 0177 D2, D6)."),
    "tosa-4.6.5": (OUT_OF_SCOPE, "Variable tensors belong to EXT-VARIABLE, an Experimental extension (ADR 0177 D2, D6)."),
    "tosa-4.6.6": (NORMATIVE, "broadcast_shape and the broadcast index of the elementwise operators."),
    "tosa-4.7": (INFORMATIONAL, "Heading of the general helpers; each helper carries its own classification."),
    "tosa-4.7.1": (NORMATIVE, "The checked integer arithmetic of the operation functions (apply_add_s and the rest)."),
    "tosa-4.7.2": (NORMATIVE, "The types the operation functions compute in (make_signed and the rest)."),
    "tosa-4.7.3": (OUT_OF_SCOPE, "Floating-point accuracy helpers; the kind admits PRO-INT only (ADR 0177 D2)."),
    "tosa-4.7.4": (NORMATIVE, "Numeric conversions the integer operators use (sign_extend, truncate and the rest)."),
    "tosa-4.7.5": (NORMATIVE, "apply_scale_32 and apply_scale_16, the scaling of RESCALE."),
    "tosa-5": (INFORMATIONAL, "Appendix A, the generation of test data; it constrains the tests, not an implementation."),
    "tosa-5.1": (INFORMATIONAL, "Random data generation for the conformance tests."),
    "tosa-5.2": (OUT_OF_SCOPE, "Floating-point test data; the kind admits PRO-INT only (ADR 0177 D2)."),
    "tosa-5.3": (OUT_OF_SCOPE, "Floating-point operator test data; the kind admits PRO-INT only (ADR 0177 D2)."),
    "tosa-6": (INFORMATIONAL, "Appendix B heading; its tables carry their own classification."),
    "tosa-6.1": (INFORMATIONAL, "Heading of the profile tables; each table carries its own classification."),
    "tosa-6.1.1": (NORMATIVE, "The operators and modes of PRO-INT, the kind's profile."),
    "tosa-6.1.2": (OUT_OF_SCOPE, _FP_REASON),
    "tosa-6.2": (INFORMATIONAL, "Heading of the extension tables; each table carries its own classification."),
    "tosa-7": (INFORMATIONAL, "Appendix C, the rationale of the specification."),
    "tosa-7.1": (INFORMATIONAL, "Rationale for FP8; no requirement."),
    "tosa-7.2": (INFORMATIONAL, "Rationale for the transcendental functions; no requirement."),
    "tosa-7.3": (INFORMATIONAL, "Operators removed from earlier releases; no requirement."),
    "tosa-8": (INFORMATIONAL, "Appendix D, the change history of the specification."),
    "tosa-8.1": (INFORMATIONAL, "Changes between releases 1.0 and 1.1; no requirement."),
    "tosa-8.1.1": (INFORMATIONAL, "New features between releases 1.0 and 1.1; no requirement."),
    "tosa-8.1.2": (INFORMATIONAL, "Conformance changes between releases 1.0 and 1.1; no requirement."),
    "tosa-8.1.3": (INFORMATIONAL, "Fixes between releases 1.0 and 1.1; no requirement."),
}

# Operator sections whose data-type table does not decide the answer.
OVERRIDES = {
    "tosa-2.15.1": (
        OUT_OF_SCOPE,
        "CUSTOM carries an operator the implementation defines; the kind lowers only the "
        "operators of the specification (ADR 0177 D4).",
    ),
}


class ClassificationError(Exception):
    """A section neither a derived rule nor CURATED decides, or a rule that
    no longer reads the snapshot."""


class SectionScanner(HTMLParser):
    """One document-order pass over the snapshot.

    Collects every heading (level, anchor, text) and, per heading anchor, the
    body text up to the next heading and the tables in that body (header cells
    and body rows, each cell whitespace-collapsed). A body ends at the next
    heading of any level, so a section's tables are its own and not its
    subsections'."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.headings = []
        self.bodies = {}
        self.tables = {}
        self._level = None
        self._anchor = None
        self._hbuf = []
        self._cur = None
        self._buf = []
        self._drop = 0
        self._table = None
        self._row = None
        self._cell = None
        self._in_head = False

    def _flush(self):
        if self._cur is not None:
            self.bodies[self._cur] = " ".join("".join(self._buf).split())
        self._buf = []

    def handle_starttag(self, tag, attrs):
        if tag in BLOCK_TAGS and self._cur is not None:
            self._buf.append(" ")
        if tag in HEADING_TAGS:
            self._flush()
            self._level = int(tag[1])
            self._anchor = dict(attrs).get("id")
            self._hbuf = []
        elif tag in DROP_TEXT_TAGS:
            self._drop += 1
        elif tag == "table" and self._cur is not None:
            self._table = {"header": [], "rows": []}
            self.tables.setdefault(self._cur, []).append(self._table)
        elif self._table is not None:
            if tag == "thead":
                self._in_head = True
            elif tag == "tbody":
                self._in_head = False
            elif tag == "tr":
                self._row = []
            elif tag in ("td", "th"):
                self._cell = []

    def handle_endtag(self, tag):
        if tag in BLOCK_TAGS and self._cur is not None:
            self._buf.append(" ")
        if tag in HEADING_TAGS and self._level is not None:
            text = " ".join("".join(self._hbuf).split())
            self.headings.append((self._level, self._anchor, text))
            self._cur = self._anchor
            self._level = None
        elif tag in DROP_TEXT_TAGS and self._drop:
            self._drop -= 1
        elif self._table is not None:
            if tag in ("td", "th") and self._cell is not None and self._row is not None:
                self._row.append(" ".join("".join(self._cell).split()))
                self._cell = None
            elif tag == "tr" and self._row is not None:
                if self._in_head:
                    self._table["header"] = self._row
                else:
                    self._table["rows"].append(self._row)
                self._row = None
            elif tag == "thead":
                self._in_head = False
            elif tag == "table":
                self._table = None

    def handle_data(self, data):
        if self._drop:
            return
        if self._level is not None:
            self._hbuf.append(data)
            return
        if self._cur is not None:
            self._buf.append(data)
        if self._cell is not None:
            self._cell.append(data)

    def close(self):
        super().close()
        self._flush()


def scan(html):
    scanner = SectionScanner()
    scanner.feed(html)
    scanner.close()
    return scanner


def anchor_slug(anchor):
    """_integer_precision_requirements -> integer-precision-requirements."""
    return "-".join(p for p in anchor.split("_") if p)


def build_sections(headings):
    """Section dicts in document order: section_id, parent_section, title,
    anchor."""
    sections = []
    seen = set()
    stack = {}  # level -> section_id of the latest heading at that level
    for level, anchor, raw in headings:
        if not anchor or not raw or level < 2:
            continue
        m = LABEL_RE.match(raw)
        if m:
            label, title = m.group(1), m.group(2).strip()
            section_id = f"{NAMESPACE}-{label}"
            parent = f"{NAMESPACE}-{label.rsplit('.', 1)[0]}" if "." in label else None
        else:
            parent = next(
                (stack[lvl] for lvl in range(level - 1, 1, -1) if stack.get(lvl)), None
            )
            if parent is None:
                continue  # front matter
            title = raw
            section_id = f"{parent}-{anchor_slug(anchor)}"
        if section_id in seen:
            raise ClassificationError(f"two headings name {section_id}")
        seen.add(section_id)
        sections.append(
            {
                "section_id": section_id,
                "parent_section": parent,
                "title": title,
                "anchor": anchor,
            }
        )
        stack[level] = section_id
        for deeper in range(level + 1, 7):
            stack[deeper] = None
    return sections


def extension_sections(sections, scanner):
    """{extension name: (section_id, status, compatible profiles)} from the
    Appendix B extension tables (6.2.N)."""
    out = {}
    for s in sections:
        if not re.fullmatch(rf"{NAMESPACE}-6\.2\.\d+", s["section_id"]):
            continue
        m = re.fullmatch(r"(EXT-[A-Z0-9-]+) extension", s["title"])
        body = scanner.bodies.get(s["anchor"], "")
        status = re.search(r"Status: (\w+)", body)
        compat = re.search(r"Compatible profiles: ((?:PRO-[A-Z]+)(?:, PRO-[A-Z]+)*)", body)
        if not (m and status and compat):
            raise ClassificationError(
                f"{s['section_id']} ({s['title']!r}) does not read as an extension table"
            )
        out[m.group(1)] = (
            s["section_id"],
            status.group(1),
            tuple(compat.group(1).split(", ")),
        )
    return out


def admitted_extensions(extensions):
    """The extensions ADR 0177 D2 admits: Complete, and compatible with PRO-INT."""
    return frozenset(
        name
        for name, (_, status, compat) in extensions.items()
        if status == "Complete" and BASE_PROFILE in compat
    )


def profile_rows(scanner, anchor):
    """The Profile/Extension cells of a section's supported-data-type tables,
    or None when the section has no such table."""
    rows = None
    for table in scanner.tables.get(anchor, []):
        if table["header"][:1] != ["Profile/Extension"]:
            continue
        rows = rows or []
        rows.extend(r[0] for r in table["rows"] if r)
    return rows


def admissible(expression, admitted):
    """A row's Profile/Extension expression ("EXT-INT64 and PRO-INT or
    EXT-INT64 and PRO-FP") is admissible when one of its alternatives needs
    nothing but PRO-INT and admitted extensions."""
    allowed = admitted | {BASE_PROFILE}
    return any(set(alt.split(" and ")) <= allowed for alt in expression.split(" or "))


def classify(sections, scanner, curated=None, overrides=None):
    """{section_id: (expectation, reason)} for every section; raises
    ClassificationError naming every section nothing decides and every
    curated id the snapshot lacks. `curated` and `overrides` default to this
    module's tables; a test passes its own to judge a fragment."""
    curated = CURATED if curated is None else curated
    overrides = OVERRIDES if overrides is None else overrides
    extensions = extension_sections(sections, scanner)
    admitted = admitted_extensions(extensions)
    by_ext_section = {
        sid: (name, status, compat) for name, (sid, status, compat) in extensions.items()
    }
    admitted_text = ", ".join(sorted(admitted))

    out = {}
    undecided = []
    for s in sections:
        sid = s["section_id"]
        rows = profile_rows(scanner, s["anchor"])
        if sid in overrides:
            if rows is None:
                raise ClassificationError(f"OVERRIDES names {sid}, which is no operator section")
            out[sid] = overrides[sid]
        elif rows is not None:
            if sid in curated:
                raise ClassificationError(f"{sid} is an operator section; CURATED must not decide it")
            if any(admissible(r, admitted) for r in rows):
                out[sid] = (
                    NORMATIVE,
                    f"{s['title']} has data types reachable from {BASE_PROFILE} and the "
                    f"admitted extensions ({admitted_text}).",
                )
            else:
                needs = "; ".join(sorted(set(rows)))
                out[sid] = (
                    OUT_OF_SCOPE,
                    f"No data type of {s['title']} is reachable from {BASE_PROFILE} and the "
                    f"admitted extensions ({admitted_text}); its rows need {needs} "
                    "(ADR 0177 D2).",
                )
        elif sid in by_ext_section:
            name, status, compat = by_ext_section[sid]
            if name in admitted:
                out[sid] = (
                    NORMATIVE,
                    f"{name} is Complete and compatible with {BASE_PROFILE} (ADR 0177 D2).",
                )
            else:
                why = (
                    f"its status is {status}"
                    if status != "Complete"
                    else f"it is compatible only with {', '.join(compat)}"
                )
                out[sid] = (OUT_OF_SCOPE, f"{name} is not admitted by ADR 0177 D2: {why}.")
        elif sid in curated:
            out[sid] = curated[sid]
        elif out.get(s["parent_section"], (None,))[0] == OUT_OF_SCOPE:
            # Content under an out-of-scope heading is out of scope for the same
            # reason (the floating-point test data of Appendix A). Only that
            # expectation is inherited: a normative section can sit under an
            # informational heading, so no other one is.
            out[sid] = (OUT_OF_SCOPE, f"Part of {s['parent_section']}: {out[s['parent_section']][1]}")
        else:
            undecided.append(sid)

    stale = sorted(set(curated) - {s["section_id"] for s in sections})
    if undecided or stale:
        raise ClassificationError(
            f"sections no rule decides: {undecided}; CURATED ids the snapshot lacks: {stale}"
        )
    return out


def excerpt(anchor_url, text, text_sha256):
    """The import shape of a normative excerpt; import-sections checks
    sha256(text) == text_sha256 and anchors the excerpt at anchor_url."""
    return {
        "text": text,
        "text_sha256": text_sha256,
        "anchor_url": anchor_url,
        "source_revision": SOURCE_REVISION,
    }


def to_manifest(sections, epub_anchors=None):
    """import-sections manifest. With medium-forge's epub-anchor-map/v2, each
    section that has a body carries its normative_excerpt (text, sha256 and
    the spec anchor), so the store is created with the excerpts the pinned
    EPUB projects; a section with no body of its own carries none."""
    texts = {}
    if epub_anchors is not None:
        for a in epub_anchors["anchors"]:
            if "text" in a:
                texts[a["id"]] = (a["text"], a["text_sha256"])
    manifest = []
    for s in sections:
        entry = {
            "section_id": s["section_id"],
            "parent_doc": PARENT_DOC,
            "title": s["title"],
        }
        if s["parent_section"]:
            entry["parent_section"] = s["parent_section"]
        if s["section_id"] in texts:
            text, sha = texts[s["section_id"]]
            entry["normative_excerpt"] = excerpt(f"{TOSA_URL}#{s['anchor']}", text, sha)
        manifest.append(entry)
    return manifest


def to_anchor_map(sections):
    return {
        s["section_id"]: {
            "anchor_url": f"{TOSA_URL}#{s['anchor']}",
            "source_revision": SOURCE_REVISION,
        }
        for s in sections
    }


def convert(html):
    scanner = scan(html)
    return build_sections(scanner.headings), scanner


def store_expectations(store_path):
    """Each stored section's expectation. Mnemosyne writes none for a section
    that keeps its default, which is normative."""
    store = json.loads(Path(store_path).read_text(encoding="utf-8"))
    return {
        sid: s.get("coverage_expectation") or NORMATIVE
        for sid, s in store["sections"].items()
    }


def apply_coverage(coverage, cli, store_path, dry_run):
    """Carry each derived classification the store does not hold yet through
    the typed setter; this module never writes the store itself."""
    current = store_expectations(store_path)
    missing = sorted(set(coverage) - set(current))
    if missing:
        raise ClassificationError(f"sections absent from the store: {missing}")
    changed = 0
    for sid, (expectation, reason) in coverage.items():
        if current.get(sid) == expectation:
            continue
        changed += 1
        cmd = [
            cli, "set-section-coverage-expectation", "--section", f"§{sid}",
            "--expectation", expectation, "--reason", reason,
        ]
        if dry_run:
            print(" ".join(cmd))
        else:
            subprocess.run(cmd, cwd=WORKSPACE, check=True, capture_output=True)
    return changed


def _write(path, obj):
    Path(path).write_text(
        json.dumps(obj, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )


def main(argv=None):
    ap = argparse.ArgumentParser(description="TOSA specification -> Mnemosyne tosa workspace inputs")
    ap.add_argument("--html", default=str(DEFAULT_HTML))
    ap.add_argument("--anchor-map", help="medium-forge anchor map output path")
    ap.add_argument("--epub-anchors", help="medium-forge epub-anchor-map/v2 (anchors.json)")
    ap.add_argument("--manifest", help="import-sections manifest output path")
    ap.add_argument("--coverage", help="coverage classification output path")
    ap.add_argument(
        "--apply-coverage", action="store_true",
        help="carry the classification into the store through --cli",
    )
    ap.add_argument("--cli", help="the pinned mnemosyne-cli (with --apply-coverage)")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args(argv)

    sections, scanner = convert(Path(args.html).read_text(encoding="utf-8"))
    coverage = classify(sections, scanner)

    if args.anchor_map:
        _write(args.anchor_map, to_anchor_map(sections))
    if args.manifest:
        epub = None
        if args.epub_anchors:
            epub = json.loads(Path(args.epub_anchors).read_text(encoding="utf-8"))
        _write(args.manifest, to_manifest(sections, epub))
    if args.coverage:
        _write(
            args.coverage,
            {sid: {"expectation": e, "reason": r} for sid, (e, r) in coverage.items()},
        )
    if args.apply_coverage:
        if not args.cli:
            ap.error("--apply-coverage needs --cli")
        changed = apply_coverage(coverage, args.cli, STORE, args.dry_run)
        verb = "to change" if args.dry_run else "changed"
        sys.stderr.write(f"coverage: {changed} section(s) {verb}\n")

    tally = {}
    for expectation, _ in coverage.values():
        tally[expectation] = tally.get(expectation, 0) + 1
    sys.stderr.write(
        f"sections={len(sections)} "
        + " ".join(f"{k}={v}" for k, v in sorted(tally.items()))
        + "\n"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
