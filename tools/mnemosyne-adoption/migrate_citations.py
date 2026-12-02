#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""
Migrate SCE's W3C spec citations in source *comments* to the Mnemosyne citation
form (``§scxml-<id>``) so that the Mnemosyne ``set_equality_validator``
(validate-code-refs) can check every code citation against the vendored
spec-mirror ledger (docs/spec/scxml). Two source shapes are recognized:

  * prose:      ``W3C SCXML <label>``     (digits follow the prefix)
  * bare-sigil: ``W3C §<label>`` / ``W3C SCXML §<label>``  (a ``§`` sigil was
                written by hand, without the Mnemosyne ``scxml-`` namespace)

Both collapse to the same canonical ``§scxml-<id>``. A bare ``§`` *without* a
W3C marker (``RFC §3``, ``SCE_FORGE.md §3.1``) is an SCE-internal design-doc
reference, not a W3C citation, and is left untouched for the design-ledger
workspace.

This is *adoption tooling*, not part of the SCE engine. It is deterministic and
uses only the Python standard library.

Scope and safety rules (why this is not a one-line sed):

  * Only the citation *label* is rewritten, never surrounding prose. A label is
    eligible only if it is a real section number:
      - numeric:          ``6.2``  ``5.10``  ``5.10.1``  ``3.13``
      - lettered/appendix: ``C.2``  ``B.2``  ``C.1``     ``C.2.1``
    Word-led mentions (``W3C SCXML BasicHTTPEventProcessor``, ``... Platform``,
    ``... specification``) are left untouched -- they are prose, not citations.

  * Section-id normalization is the SAME policy the A1 converter owns
    (scxml_toc_to_manifest.label_to_leaf): numeric labels keep their dots,
    lettered labels turn dots into hyphens. A1 is the SSOT; this module imports
    it so the two can never drift.

  * A label is migrated only if its normalized id EXISTS in the ledger. A number
    that is not a section (``W3C SCXML 1.0`` -- the spec *version*) or a typo'd /
    hallucinated citation has no ledger entry, so it is left as prose AND
    reported. That report is the human-review surface for the prose->§ cutover;
    versions stay prose, genuine citation errors get fixed at the source.

  * Replacements happen only inside *comments* (``//``, ``/* */``, and the
    ``*``-prefixed continuation lines of a block/doc comment). String- and
    char-literal contents are never edited, so runtime strings cannot change.

Usage::

    migrate_citations.py PATH [PATH ...]              # dry-run: print the plan
    migrate_citations.py PATH [PATH ...] --apply      # rewrite files in place
    migrate_citations.py PATH [PATH ...] --json        # machine-readable report

    --ledger PATH    atomic store to validate ids against
                     (default: docs/spec/scxml/.atomic/workspace.atomic.json,
                      resolved relative to this file's repo)
    --prefix TEXT    citation prefix to match (default: "W3C SCXML")
"""

import argparse
import ast
import json
import os
import re
import subprocess
import sys

# A1 owns the label -> id normalization policy; import it so we never drift.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from scxml_toc_to_manifest import label_to_leaf  # noqa: E402

# The synth converter owns the synth leaf policy (extractor token rule: a dot
# survives only between digits, 5.B -> 5-B, 5.J.2 -> 5-J-2); import it so the
# migrator and the manifest can never drift.
from synth_rfc_to_manifest import label_to_leaf as synth_label_to_leaf  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
DEFAULT_LEDGER = os.path.join(
    REPO_ROOT, "docs", "spec", "scxml", ".atomic", "workspace.atomic.json"
)
DEFAULT_MESH_LEDGER = os.path.join(
    REPO_ROOT, "docs", "sce-ledger", "mesh", ".atomic", "workspace.atomic.json"
)
DEFAULT_WIRE_LEDGER = os.path.join(
    REPO_ROOT, "docs", "sce-ledger", "wire", ".atomic", "workspace.atomic.json"
)
DEFAULT_SYNTH_LEDGER = os.path.join(
    REPO_ROOT, "docs", "spec", "synth", ".atomic", "workspace.atomic.json"
)
DEFAULT_BYTESGUARD_LEDGER = os.path.join(
    REPO_ROOT, "docs", "sce-ledger", "bytesguard", ".atomic", "workspace.atomic.json"
)
DEFAULT_TOSA_LEDGER = os.path.join(
    REPO_ROOT, "docs", "spec", "tosa", ".atomic", "workspace.atomic.json"
)
_NS_DEFAULT_LEDGER = {
    "mesh": DEFAULT_MESH_LEDGER,
    "wire": DEFAULT_WIRE_LEDGER,
    "synth": DEFAULT_SYNTH_LEDGER,
    "bytesguard": DEFAULT_BYTESGUARD_LEDGER,
}
# The TOSA mirror (docs/spec/tosa, ADR 0177 D3) is read by the existence gate
# only: its cites are written in the token form from the start, so there is no
# prose or bare-sigil form to migrate and no `--namespace tosa` to plan one.
_ALL_NS_LEDGER = dict(_NS_DEFAULT_LEDGER, scxml=DEFAULT_LEDGER, tosa=DEFAULT_TOSA_LEDGER)

# A citation ALREADY in §<ns>-<id> form. This module's own output looks like
# this, so nothing here ever re-read it — the migrator only ever inspected the
# forms it can rewrite (prose and bare sigil). The consequence, measured: a
# fabricated id typed straight in §-form was invisible to `--check-ledger`,
# whose error text nevertheless promises to reject a bad section number
# "whether or not the cite is in §-form". Inside a tree the Mnemosyne
# set_equality_validator enrolls, that promise was kept by the validator; in
# the trees deliberately kept in PROSE (tools/codegen/templates, tests,
# backends, examples, web) it was kept by nobody, and those are exactly the
# trees this gate exists to cover.
#
# The leaf must start and end alphanumeric so sentence punctuation ("§scxml-6.2.")
# and a trailing paren do not fuse into the id.
MIGRATED_TOKEN_RE = re.compile(
    r"§(?P<ns>scxml|mesh|wire|synth|bytesguard|tosa)-"
    r"(?P<leaf>[A-Za-z0-9](?:[A-Za-z0-9.\-]*[A-Za-z0-9])?)"
)
TOKEN_ABSENT_REASON = "§-form id absent from the ledger"

# A citation label: a numeric path (digits + dotted digits) or a lettered
# appendix path (single uppercase letter + at least one dotted-digit group).
# Bare single letters and word tokens are intentionally NOT matched.
LABEL_RE = r"(?:[0-9]+(?:\.[0-9]+)*|[A-Z](?:\.[0-9]+)+)"

# Words that may sit between the marker and the label and still mean "this is a
# section citation": `W3C SCXML Appendix D.2`, `W3C SCXML Section 3.6`. Without
# them the word occupies the label position and the whole citation matches
# NOTHING — neither migrated nor reported — so a wrong section number passes
# every gate. Measured across three separate words before this became a set:
# `Appendix` hid 376 sites (D.2, which is not a ledger id), `Section` 22 and
# `specification` 14, the first two of them inside directories a ledger already
# enrolls.
#
# The set is deliberately CLOSED, and `HIDDEN_CITE_RE` below reports any other
# word in that position rather than silently accepting or silently ignoring it.
# Growing this list on demand would make gate coverage depend on authoring
# vocabulary, which is what let the class recur three times.
CONNECTIVE_RE = r"(?:Appendix|Section|section|specification)"

# The class detector lives in `_plan_marked` (it needs the runtime `prefix`):
# marker, then a word that is NOT a known connective, then a section-shaped
# label. That shape is either a citation hidden behind prose or prose that reads
# like one; both need a human, so it is reported as its own violation rather than
# guessed either way.

# The mesh namespace (SCE_MESH.md) has purely numeric section labels; unlike the
# scxml namespace there is no prose "W3C SCXML <n>" marker — the source always
# writes a bare `§<n>` sigil. Matching a bare sigil is far less self-evident than
# a marked one, so the bare path leans on three guards (see _plan_bare): ledger
# membership, a cross-namespace ambiguity check, and a foreign-marker denylist.
MESH_LABEL_RE = r"[0-9]+(?:\.[0-9]+)*"

# The wire namespace (Wire RFC) labels its commit-series waves W0..W5 and the
# half-wave W4.5. The label starts with a letter and keeps its dot verbatim
# (W4.5 -> wire-W4.5; the dot is digit-flanked so the extractor reads it whole).
# A wire label is unique to this namespace (scxml/mesh never start a label with
# 'W'), so the cross-namespace and foreign-marker guards are harmless no-ops for
# it -- "RFC §W4" is the Wire RFC, not the IETF "RFC <digits>" form.
WIRE_LABEL_RE = r"W[0-9]+(?:\.[0-9]+)?"

# The synth namespace (protocol-synthesis RFC, docs/spec/synth) labels mix
# dotted digits and single-uppercase segments: 5.B, 5.J.2, 6.2.6, 2.1, 7.
#
# A LETTERED label (one with a `.UPPERCASE` segment) is structurally unique
# to this RFC across every document SCE comments cite, so it is claimable
# bare. A NUMERIC label is not: "RFC §<n>" in this codebase names at least
# six different internal documents (the C11-backend RFC's "§2.1 dim
# coverage", the EventSchema RFC's "§3 B2/B3", the sce:template RFC's
# "§6.3 Q3", the NL->IR design RFC's "§8 strict variant membership",
# SCE_FORGE.md, SCE_ERROR_CONTRACT.md ...), and sibling-ledger exclusion
# cannot see unregistered documents. So a numeric label is claimed ONLY
# under a marker that names the document ("SCE Protocol-Synthesis RFC §7"); every
# other numeric sighting is reported for manual review — the reviewer
# resolves it by rewriting the confirmed-synth sites to the §synth-<id>
# form directly (the namespace token itself names the document).
SYNTH_LABEL_RE = r"[0-9]+(?:\.(?:[0-9]+|[A-Z]))*"
SYNTH_DOC_MARKER_RE = re.compile(r"(?i)\bSCE[ \t]+Protocol-Synthesis[ \t]+RFC[ \t]*§?[ \t]*$")

# The bytesguard namespace (EventSchema bytes-guard RFC, docs/sce-ledger/
# bytesguard) has purely numeric labels (1, 1.3, 3, 3.1, 6) — every one
# collides with sibling-ledger numbers AND with the other internal documents
# that share the bare "RFC §<n>" convention, so a bytesguard cite is claimed
# ONLY under its document-naming marker ("rfc-eventschema-bytes-guard.md §3",
# backtick-quoted or bare). Unmarked sightings are reported; the reviewer
# resolves confirmed ones to the §bytesguard-<n> form directly.
BYTESGUARD_LABEL_RE = r"[0-9]+(?:\.[0-9]+)*"
BYTESGUARD_DOC_MARKER_RE = re.compile(r"bytes-guard\.md`?[ \t]*$")

# An external-standard marker that DIRECTLY precedes the sigil (anchored to the
# end of the line-so-far) names a non-mesh citation the bare-sigil migrator must
# not claim:
#   W3C / W3C SCXML -> a W3C SCXML cite (the marked path's namespace, scxml)
#   RFC <digits>    -> an IETF RFC ("RFC 9562 §5.7" UUID, "RFC 8949 §4.2.1" CBOR)
#   ISO/LGPL/MIT    -> a standard / licence section
#   ARCHITECTURE    -> ARCHITECTURE.md, whose headings carry no numbers at all,
#                      so "ARCHITECTURE §9.3" can never denote a mesh section.
#                      Measured: without this the mesh path rewrote
#                      "ARCHITECTURE §9.3" on a `StageCopyPolicy` variant into
#                      §mesh-9.3 "Remote Invoke Lifecycle" — a real section, so
#                      every gate stayed green on a citation about the wrong
#                      subject. 9 sibling occurrences live under sce-build/src/
#                      forge and would migrate the same way if that tree is ever
#                      enrolled.
# Anchored to `$` (immediately before the §) on purpose: a foreign cite earlier
# on the same line ("W3C §5.10 ... see §16.7") must not disqualify a later mesh
# cite. Other-doc references ("rfc-...-phase-c.md §3", "Phase C P2 §3") and the
# mesh doc's own name ("SCE_MESH.md §16.7") are deliberately NOT markers here:
# the former all cite low §1-§6 numbers caught by the cross-namespace guard, and
# the latter IS the mesh source — treating "SCE_MESH.md" as foreign would skip
# the very citations this path exists to migrate.
FOREIGN_MARKER_RE = re.compile(
    r"(?:\bW3C(?:[ \t]+SCXML)?|\bRFC[ \t]+[0-9]+|\bISO|\bLGPL|\bMIT"
    r"|\bARCHITECTURE(?:\.md)?)[ \t]*$"
)

# File extensions we know how to tokenize for comments. Rust block comments
# nest; C/C++ ones do not. The mask family mirrors mnemosyne's
# comment_syntax_for dispatch (Slash / Hash / whole-text) so the migrator
# rewrites exactly what validate-code-refs will scan:
#   slash:      C-family line+block comments
#   hash:       `#` line comments (string literals masked)
#   whole-text: no comment grammar (templates, XML) — the validator
#               whole-text-scans these unknown extensions, so the migrator
#               rewrites whole-text too (lockstep over precision).
NESTED_BLOCK = {".rs"}
SLASH_EXTS = {".rs", ".cpp", ".cc", ".cxx", ".h", ".hpp", ".hxx", ".jinja", ".j2",
              ".c", ".go", ".kt", ".kts"}
HASH_EXTS = {".py", ".sh"}
WHOLE_TEXT_EXTS = {".jinja2", ".scxml", ".xsd"}
KNOWN_EXTS = SLASH_EXTS | HASH_EXTS | WHOLE_TEXT_EXTS

# The node kinds Python attaches a docstring to. Named rather than inlined so
# `docstring_spans` states the language rule it implements instead of a tuple
# a reader has to recognise.
DOCSTRING_OWNERS = (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)


def comment_mask(text, nested, raw_backtick=False):
    """Return a bytearray-like list of booleans, True where text[i] is inside a
    line or block comment (and not inside a string/char literal).

    Go-aware when `raw_backtick` is set (the .go dispatch): a backtick string
    is opaque to its closing backtick, with no escapes and any number of `"`
    inside. The plain-quote state machine read the `"` of a raw string such as
    ``return `"` + s`` as the opening of an ordinary string and flipped parity,
    so every comment after it was masked out until a later raw string flipped
    it back. Measured on backends/go/runtime/helpers.go: the citations at five
    places in one stretch of the file were invisible to the existence check and
    to the backend citation comparison (`--list-cited`).

    Rust-aware when `nested` is set (the .rs dispatch): raw strings
    (`r"..."`, `r#"..."#`, `br##"..."##`) terminate only at the matching
    `"#...#` run — a plain-quote state machine flips parity on a raw-string
    body containing an odd number of `"` and silently mis-masks everything
    after it (found on forge/diagnostic.rs, 316 raw strings; comment cites
    downstream were skipped). A `'` is a char literal only when it closes
    within the next few chars (`'x'`, `'\\n'`, `'\\u{...}'`); otherwise it is
    a lifetime (`&'a str`, `'static`) and must not open a string-like state."""
    mask = [False] * len(text)
    i, n = 0, len(text)
    NORMAL, STR, LINE, BLOCK = range(4)
    state = NORMAL
    depth = 0

    def char_literal_end(start):
        """Index one past a char literal opening at text[start] == \"'\", or
        None if this quote is a lifetime, not a char literal."""
        j = start + 1
        if j >= n:
            return None
        if text[j] == "\\":
            j += 2
            if j < n and text[j - 1] == "u" and text[j] == "{":
                close = text.find("}", j)
                if close == -1:
                    return None
                j = close + 1
        elif text[j] == "'":
            return None  # '' is not a char literal
        else:
            j += 1
        if j < n and text[j] == "'":
            return j + 1
        return None

    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if state == NORMAL:
            if c == "/" and nxt == "/":
                state = LINE
                mask[i] = mask[i + 1] = True
                i += 2
                continue
            if c == "/" and nxt == "*":
                state = BLOCK
                depth = 1
                mask[i] = mask[i + 1] = True
                i += 2
                continue
            # Rust raw / byte-raw strings: r"..."  r#"..."#  br##"..."##.
            # The body is opaque (no escapes); it ends at `"` + the same
            # number of `#` as the opener.
            if nested and c in "rb":
                j = i
                if text[j] == "b" and j + 1 < n and text[j + 1] == "r":
                    j += 1
                if text[j] == "r":
                    k = j + 1
                    hashes = 0
                    while k < n and text[k] == "#":
                        hashes += 1
                        k += 1
                    if k < n and text[k] == '"':
                        closer = '"' + "#" * hashes
                        end = text.find(closer, k + 1)
                        i = n if end == -1 else end + len(closer)
                        continue
            if raw_backtick and c == "`":
                end = text.find("`", i + 1)
                i = n if end == -1 else end + 1
                continue
            if c == '"' or (nested and c == "b" and nxt == '"'):
                if c == "b":
                    i += 1  # the opening quote of a byte string
                state = STR
                i += 1
                continue
            if c == "'":
                if nested:
                    end = char_literal_end(i)
                    i = end if end is not None else i + 1
                    continue
                # Non-Rust C family: treat as a char literal with escapes.
                j = i + 1
                while j < n:
                    if text[j] == "\\":
                        j += 2
                        continue
                    if text[j] == "'":
                        j += 1
                        break
                    if text[j] == "\n":
                        break  # unterminated; bail at line end
                    j += 1
                i = j
                continue
            i += 1
        elif state == STR:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                state = NORMAL
            i += 1
        elif state == LINE:
            if c == "\n":
                state = NORMAL
            else:
                mask[i] = True
            i += 1
        elif state == BLOCK:
            if c == "/" and nxt == "*" and nested:
                depth += 1
                mask[i] = mask[i + 1] = True
                i += 2
                continue
            if c == "*" and nxt == "/":
                depth -= 1
                mask[i] = mask[i + 1] = True
                i += 2
                if depth == 0:
                    state = NORMAL
                continue
            mask[i] = True
            i += 1
    return mask


def hash_comment_mask(text):
    """True where text[i] is inside a `#` line comment (string literals
    masked out, mirroring mnemosyne's Hash comment syntax)."""
    mask = [False] * len(text)
    i, n = 0, len(text)
    NORMAL, STR1, STR2, LINE = range(4)
    state = NORMAL
    while i < n:
        c = text[i]
        if state == NORMAL:
            if c == "#":
                state = LINE
                mask[i] = True
            elif c == "'":
                state = STR1
            elif c == '"':
                state = STR2
            i += 1
        elif state in (STR1, STR2):
            if c == "\\":
                i += 2
                continue
            if (state == STR1 and c == "'") or (state == STR2 and c == '"'):
                state = NORMAL
            i += 1
        else:  # LINE
            if c == "\n":
                state = NORMAL
            else:
                mask[i] = True
            i += 1
    return mask


def rewrite_mask_for(path, text):
    """Where an EDIT may land: comment mask dispatch, in lockstep with
    mnemosyne's comment_syntax_for. Slash-family files get the C tokenizer,
    hash-family the `#` tokenizer (CMakeLists.txt included), and everything
    else — the whole-text extensions (templates, XML) and any extension not
    named at all — an all-True mask.

    The unknown-extension case falls to whole-text, not to the C tokenizer,
    for two reasons that point the same way. It is what the validator does
    with an extension it does not know, so the two stay in lockstep. And a
    mask is a *filter*: an all-True mask reads the citation wherever it sits,
    while a wrong comment grammar (`//` rules applied to markdown or TOML)
    silently hides the ones it mis-tokenizes. For a read-only existence check
    the conservative direction is to see more, so the extension list stops
    being the thing that decides whether a false citation is visible.

    Adding a real grammar for a family (`.js`, `.css`) would narrow the scan
    to comments there. It is deliberately NOT done ahead of evidence: measured
    over all 6333 tracked files, whole-text costs zero false positives that the
    code-span mention channel does not already answer.

    This is the mask for the paths that rewrite or report what a rewrite would
    fix (`--apply`, `--check`). What a read-only existence check may JUDGE is a
    different question and has its own mask — see `read_mask_for`.
    """
    if os.path.basename(path) == "CMakeLists.txt":
        return hash_comment_mask(text)
    ext = os.path.splitext(path)[1]
    if ext in HASH_EXTS:
        return hash_comment_mask(text)
    if ext in SLASH_EXTS:
        return comment_mask(text, nested=(ext in NESTED_BLOCK), raw_backtick=(ext == ".go"))
    return [True] * len(text)


def docstring_spans(text):
    """(start, end) character offsets of every Python docstring, or None when
    the source does not parse.

    Python documents in STRINGS, not in comments. A module, class or function
    docstring is the language's own documentation form, and `hash_comment_mask`
    masks it out as a string literal — correctly, for a rewriter. Measured over
    the eighteen lexical contexts this repository cites from, that was the only
    place a fabricated section number was invisible: fifteen contexts were seen
    (Go, Kotlin, C, C++, Rust, JS comments in every form; Markdown, YAML and XML
    whole-text) and the three that were blind were all Python strings.

    It was hiding a real one. `IScriptEngine`'s class docstring named "W3C SCXML
    B.3" as the ECMAScript data model; the ledger's Appendix B has B.1 and B.2
    and no B.3, and ECMAScript is B.2. A false claim about the spec sat in the
    Python runtime's central interface, and the gate whose whole purpose is to
    reject exactly that claim reported OK over it.

    Docstrings only — not every string literal. A string that is not a
    docstring is a VALUE (test input, an expected message, a fragment being
    generated), which is the same line the tool already draws for a quoted
    spec-string shown inside a comment. Measured: widening to every string
    literal instead surfaces 40+ hits in this checker's OWN test suite, whose
    fixtures carry fabricated ids deliberately to prove the checker rejects
    them. A gate that fails on the evidence of its own correctness is reporting
    the wrong thing.

    `ast.AST.col_offset` is a UTF-8 BYTE offset, not a character index, so a
    line containing `§` (two bytes) would shift every span after it. The
    conversion goes through the line's encoded bytes rather than assuming they
    are the same number.
    """
    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return None
    line_starts = [0]
    for line in text.splitlines(keepends=True):
        line_starts.append(line_starts[-1] + len(line))

    def offset(lineno, byte_col):
        start = line_starts[lineno - 1]
        line = text[start:line_starts[lineno]]
        return start + len(line.encode("utf-8")[:byte_col].decode("utf-8", "ignore"))

    spans = []
    for node in ast.walk(tree):
        body = getattr(node, "body", None)
        if not isinstance(node, DOCSTRING_OWNERS) or not body:
            continue
        first = body[0]
        if not isinstance(first, ast.Expr) or not isinstance(first.value, ast.Constant):
            continue
        if not isinstance(first.value.value, str):
            continue
        const = first.value
        spans.append(
            (
                offset(const.lineno, const.col_offset),
                offset(const.end_lineno, const.end_col_offset),
            )
        )
    return spans


def read_mask_for(path, text):
    """Where a read-only existence check may JUDGE a citation.

    Reading and rewriting are scoped by different questions, and the file-list
    predicate already says so (`in_scope` vs `rewritable`). The mask is that
    same question one layer down, and it was answered only once: the existence
    sweep inherited the rewriter's mask, so a suffix the rewriter had a grammar
    for decided what the gate could see. `.py` is where the two answers differ,
    because it is the one family whose documentation lives in a string.

    So this is the rewrite mask WIDENED by the documentation forms an edit may
    not touch but a reader must not miss. A `.py` that does not parse falls to
    whole-text: the language cannot name its docstrings, and for a read-only
    check the honest direction is to see more rather than to report a clean
    verdict over text nobody looked at. Measured: 0 of 217 tracked `.py` files
    fail to parse, so this is the boundary's statement, not a routine path.
    """
    mask = rewrite_mask_for(path, text)
    if os.path.splitext(path)[1] != ".py":
        return mask
    spans = docstring_spans(text)
    if spans is None:
        return [True] * len(text)
    for start, end in spans:
        for i in range(start, end):
            mask[i] = True
    return mask


def _leaf(label, namespace):
    """The id leaf (the part after '<ns>-'). wire keeps its wave label verbatim
    (W4.5); synth applies the extractor token rule (dots survive only between
    digits, owned by synth_rfc_to_manifest); scxml/mesh apply the A1 policy
    (numeric dots / lettered hyphens)."""
    if namespace == "wire":
        return label
    if namespace == "synth":
        return synth_label_to_leaf(label)
    return label_to_leaf(label)


def label_to_id(label, namespace="scxml"):
    """'6.2' -> 'scxml-6.2' ; 'C.2' -> 'scxml-C-2' (A1 policy) ; 'W4.5' ->
    'wire-W4.5'. The namespace segment defaults to scxml."""
    return f"{namespace}-" + _leaf(label, namespace)


def _read_text(path):
    """The file's decoded text, or None when its bytes are not UTF-8 text.

    A citation is a sequence of characters, so "can this be decoded" is the
    honest test for whether a file can carry one — and it is decided by
    reading, not by trusting a suffix. An unreadable file is None for the same
    reason: it makes no claim this gate can judge.
    """
    try:
        with open(path, "r", encoding="utf-8") as fh:
            return fh.read()
    except (UnicodeDecodeError, OSError):
        return None


def _line_offsets(text):
    line_starts = [0]
    for m in re.finditer("\n", text):
        line_starts.append(m.end())

    def lineno(off):
        import bisect

        return bisect.bisect_right(line_starts, off)

    return line_starts, lineno


def plan_file(
    path,
    ledger_ids,
    prefix="W3C SCXML",
    namespace="scxml",
    exclude_ledger_ids=None,
    token_ledgers=None,
    mask_fn=rewrite_mask_for,
):
    """Return (new_text, migrations, skipped) for one file without writing.

    migrations: list of dicts {line, label, id}
    skipped:    list of dicts {line, label, id, reason}

    namespace="scxml" runs the *marked* path (prose "W3C SCXML <n>" / bare
    "W3C §<n>"), unchanged. namespace="mesh" runs the *bare-sigil* path, where
    exclude_ledger_ids is the sibling (scxml) ledger used by the cross-namespace
    ambiguity guard in _plan_bare.

    token_ledgers ({namespace: id set}) additionally reports already-§-form
    citations naming an absent section. It is opt-in because only the
    existence gate wants them: the form gates read `skipped` to decide what
    must be rewritten, and a token needs no rewriting — it needs a correct
    number.

    mask_fn decides WHERE in the file a citation counts, and the default is
    the rewriting answer because every caller that can write must get that one.
    The existence gate passes `read_mask_for`: its verdict is about whether a
    section number is true, which no comment grammar makes more or less so, and
    `new_text` is not written on that path.

    Returns (None, [], []) when the file's bytes are not UTF-8 text. That
    verdict belongs at the read: the alternative is an extension list of
    "binary" suffixes, which is the same list-shaped defect one layer down,
    and lifting the scan set without it is a traceback on the first PNG.
    """
    text = _read_text(path)
    if text is None:
        return None, [], []
    mask = mask_fn(path, text)
    line_starts, lineno = _line_offsets(text)

    if namespace == "scxml":
        new_text, migrations, skipped = _plan_marked(text, mask, ledger_ids, prefix, lineno)
    else:
        new_text, migrations, skipped = _plan_bare(
            text, mask, ledger_ids, exclude_ledger_ids or set(), namespace, lineno, line_starts
        )
    if token_ledgers:
        skipped = skipped + _plan_tokens(text, mask, token_ledgers, lineno)
    return new_text, migrations, skipped


def _is_code_span_mention(text, i):
    """Whether the citation starting at text[i] is a *mention* rather than a
    claim, by the one-backtick code-span rule.

    EXACTLY one backtick immediately before the citation marks it as text the
    comment is talking ABOUT (`` `W3C SCXML Appendix D.2` `` in the sentence
    that explains why that label is not a ledger id); two backticks, or a
    trailing backtick alone, do not exempt. The rule is the pinned validator's,
    measured against mnemosyne-cli 3e2cb146 with five probe shapes for the
    token axis — and it is shared with the prose axis here rather than restated,
    because a document that discusses a citation has the same need whichever
    form the citation takes. Without one channel, a checker that widens its file
    set eventually reaches the prose of the tools that describe it, and the only
    remaining answer is a path exemption — which is what the token axis already
    refused.
    """
    return i >= 1 and text[i - 1] == "`" and (i < 2 or text[i - 2] != "`")


def _plan_marked(text, mask, ledger_ids, prefix, lineno):
    """The scxml path: a W3C marker (prose or sigil) is required before the
    label. See plan_file's module docstring for the two shapes."""
    # A citation may be a slash chain ("3.8/3.9" = sections 3.8 and 3.9). Each
    # member is rewritten independently and rejoined with " / " (the spaces let
    # the extractor see two separate §ids; "§a/§b" without them would read as a
    # single id with a stray slash). "I/O" never matches: "I" alone is not a
    # LABEL_RE label (it needs a .digit), so the chain cannot start.
    # `(?!/)` after the chain refuses a trailing slash that no label follows.
    # "3.13/Appendix D" would otherwise migrate its head to "§scxml-3.13" and
    # leave "/Appendix D" glued to it, and the validator reads that whole run as
    # ONE id ("scxml-3.13/Appendix") -> a section_missing on a section nobody
    # cited. Emitting a token that parses as a different citation than the author
    # wrote is worse than not migrating: refusing leaves the prose in place, so
    # the citation-form gate reports it and a human separates the chain.
    chain = LABEL_RE + r"(?:/" + LABEL_RE + r")*" + r"(?!/)"
    #   prose:      W3C SCXML 5.10            (digits directly after the prefix)
    #   bare-sigil: W3C §5.5 / W3C SCXML §3.3 (a § sigil already present)
    # The sigil branch is tried first so "W3C SCXML §3.3" is read as sigil, not
    # as a prose miss. A bare "§3" with no W3C marker (e.g. "RFC §3",
    # "SCE_FORGE.md §3.1") is never matched here -> SCE-internal design-doc refs
    # are handled by the bare-sigil path under their own namespace.
    sig_re = r"(?:W3C[ \t]+SCXML|W3C)[ \t]*§[ \t]*(?P<sigchain>" + chain + r")"
    # `Appendix ` may sit between the marker and the label ("W3C SCXML Appendix
    # D.2"). Without this the word occupies the label position, so the whole
    # citation matched nothing at all — neither migrated nor reported — and a
    # fabricated appendix subsection passed every gate silently. Measured: the
    # Kotlin engine carried seven "Appendix D.2" cites while `D.2` is not a
    # ledger section, and `--check-ledger` saw none of them. The group is
    # non-capturing and inside the match span, so a migration replaces the word
    # along with the label — the §id already names the appendix.
    prose_re = (
        re.escape(prefix)
        + r"[ \t]+(?:"
        + CONNECTIVE_RE
        + r"[ \t]+)?(?P<prosechain>"
        + chain
        + r")"
    )
    pattern = re.compile(sig_re + r"|" + prose_re)
    migrations, skipped = [], []
    out, last = [], 0
    for m in pattern.finditer(text):
        if not mask[m.start()]:
            continue  # outside a comment -> never touch
        if _is_code_span_mention(text, m.start()):
            continue  # the comment is discussing the citation, not making one
        is_sig = m.group("sigchain") is not None
        chain_text = m.group("sigchain") if is_sig else m.group("prosechain")
        ln = lineno(m.start())
        # A quoted W3C citation ("W3C SCXML §5.8") is a runtime *string value*
        # shown inside a comment, not a section citation. Rewriting it would
        # desync the comment from the literal the code emits, so leave it
        # verbatim and report it for human review.
        if is_sig and m.start() > 0 and text[m.start() - 1] == '"':
            for lbl in chain_text.split("/"):
                skipped.append(
                    {
                        "line": ln,
                        "label": lbl,
                        "id": label_to_id(lbl),
                        "reason": "quoted spec-string value (runtime literal); left verbatim",
                    }
                )
            continue
        labels = chain_text.split("/")
        ids = [label_to_id(lbl) for lbl in labels]
        if all(s in ledger_ids for s in ids):
            out.append(text[last : m.start()])
            out.append(" / ".join("§" + s for s in ids))  # `§scxml-a` / `§scxml-b`
            last = m.end()
            for lbl, s in zip(labels, ids):
                migrations.append({"line": ln, "label": lbl, "id": s})
        else:
            # Whole chain left as prose; report only the member(s) not in the
            # ledger (version-like or hallucinated).
            for lbl, s in zip(labels, ids):
                if s not in ledger_ids:
                    skipped.append(
                        {
                            "line": ln,
                            "label": lbl,
                            "id": s,
                            "reason": "id not in ledger (version-like or hallucinated)",
                        }
                    )
    out.append(text[last:])

    # Class detector: a citation hidden behind a word in the label position.
    # `CONNECTIVE_RE` above lists the words that legitimately precede a label;
    # anything else there means the marker is followed by prose that a
    # section-shaped number then follows, and the main pattern skipped the whole
    # thing silently. Report it so a human normalises the comment, rather than
    # extending the connective list on demand — that is how this class recurred
    # three times (Appendix / Section / specification).
    hidden_re = re.compile(
        re.escape(prefix)
        + r"[ \t]+(?!"
        + CONNECTIVE_RE
        + r"[ \t])(?P<word>[A-Za-z][A-Za-z-]*)[ \t]+(?P<hidden>"
        + LABEL_RE
        + r")(?![0-9])"
    )
    for m in hidden_re.finditer(text):
        if not mask[m.start()]:
            continue
        if _is_code_span_mention(text, m.start()):
            continue
        lbl = m.group("hidden")
        # A BARE integer after a word is a W3C IRP *test* number, not a section
        # ("W3C SCXML test 530"). Spec sections are 1-7 plus lettered appendices,
        # every one of which carries a dot. Same rule the two check paths apply,
        # applied here so the detector cannot invent citations out of test ids.
        if "." not in lbl or lbl == "1.0":
            continue
        skipped.append(
            {
                "line": lineno(m.start()),
                "label": m.group("hidden"),
                "id": label_to_id(m.group("hidden")),
                "reason": (
                    f"citation hidden behind the word {m.group('word')!r}; the "
                    f"label is not in the position any gate inspects — write "
                    f"'{prefix} {m.group('hidden')}' or the §-form"
                ),
            }
        )
    return "".join(out), migrations, skipped


def _plan_bare(text, mask, target_ids, exclude_ids, namespace, lineno, line_starts):
    """The mesh path: a bare `§<n>` (no marker) is claimed for this namespace
    only when three guards all pass:
      1. ledger membership — `<ns>-<n>` is a real section in this ledger;
      2. cross-namespace   — `scxml-<n>` is NOT also a section. A number in both
         the mesh and scxml ledgers (e.g. §6.4: the W3C <invoke> section AND the
         mesh Custom-Transport profile) is ambiguous from the number alone, so
         it is reported for manual review rather than auto-claimed;
      3. foreign marker    — the text immediately before the sigil is not a
         W3C / RFC <digits> / ISO / licence marker (an external-standard cite).
    A reported (skipped) citation stays bare, which the namespace-scoped gate
    skips anyway — so leaving it is safe; the report is the manual-review surface.
    """
    label_re = {
        "wire": WIRE_LABEL_RE,
        "synth": SYNTH_LABEL_RE,
        "bytesguard": BYTESGUARD_LABEL_RE,
    }.get(namespace, MESH_LABEL_RE)
    chain = label_re + r"(?:/" + label_re + r")*"
    pattern = re.compile(r"§[ \t]*(?P<barechain>" + chain + r")")
    migrations, skipped = [], []
    out, last = [], 0
    for m in pattern.finditer(text):
        if not mask[m.start()]:
            continue
        ln = lineno(m.start())
        labels = m.group("barechain").split("/")
        ids = [label_to_id(lbl, namespace) for lbl in labels]
        # Quoted runtime string value shown in a comment -> leave verbatim.
        if m.start() > 0 and text[m.start() - 1] == '"':
            for lbl, sid in zip(labels, ids):
                skipped.append(
                    {
                        "line": ln,
                        "label": lbl,
                        "id": sid,
                        "reason": "quoted string value (runtime literal); left verbatim",
                    }
                )
            continue
        # A hyphen-glued suffix ("§16.5-L3500", a line back-reference) would fuse
        # into the §id on render (`§mesh-16.5-L3500` reads as one bad id, since
        # '-' is a section-id char). Refuse it; the source must space-separate the
        # suffix ("§16.5 L3500") first.
        tail = text[m.end() : m.end() + 2]
        if len(tail) == 2 and tail[0] == "-" and tail[1].isalnum():
            for lbl, sid in zip(labels, ids):
                skipped.append(
                    {
                        "line": ln,
                        "label": lbl,
                        "id": sid,
                        "reason": "hyphen-glued suffix would corrupt the §id; space-separate it",
                    }
                )
            continue
        # Same-line context before the sigil that marks another namespace.
        line_prefix = text[line_starts[ln - 1] : m.start()]
        if FOREIGN_MARKER_RE.search(line_prefix):
            for lbl, sid in zip(labels, ids):
                skipped.append(
                    {
                        "line": ln,
                        "label": lbl,
                        "id": sid,
                        "reason": "foreign-standard marker before sigil (W3C/RFC/ISO/licence)",
                    }
                )
            continue
        # synth document-naming marker ("SCE Protocol-Synthesis RFC §8 Q8"): names
        # the protocol-synthesis RFC explicitly, so a numeric label under it
        # is claimable. Ledger membership still gates either way.
        synth_doc_marked = namespace == "synth" and SYNTH_DOC_MARKER_RE.search(line_prefix)
        bguard_doc_marked = namespace == "bytesguard" and BYTESGUARD_DOC_MARKER_RE.search(
            line_prefix
        )
        reasons = []
        for lbl, sid in zip(labels, ids):
            leaf = _leaf(lbl, namespace)
            lettered = namespace == "synth" and any(ch.isupper() for ch in lbl)
            if sid not in target_ids:
                reasons.append((lbl, sid, f"id not in {namespace} ledger (non-section)"))
            elif (namespace == "synth" and not lettered and not synth_doc_marked) or (
                namespace == "bytesguard" and not bguard_doc_marked
            ):
                reasons.append(
                    (
                        lbl,
                        sid,
                        "numeric label without document-naming marker; manual review",
                    )
                )
            elif not synth_doc_marked and not bguard_doc_marked and any(
                (ns + "-" + leaf) in exclude_ids for ns in ("scxml", "mesh")
            ):
                reasons.append((lbl, sid, "ambiguous: also a sibling-ledger section; manual review"))
        if not reasons:
            out.append(text[last : m.start()])
            out.append(" / ".join("§" + s for s in ids))
            last = m.end()
            for lbl, sid in zip(labels, ids):
                migrations.append({"line": ln, "label": lbl, "id": sid})
        else:
            for lbl, sid, reason in reasons:
                skipped.append({"line": ln, "label": lbl, "id": sid, "reason": reason})
    out.append(text[last:])
    return "".join(out), migrations, skipped


def _plan_tokens(text, mask, token_ledgers, lineno):
    """Report §<ns>-<id> citations already in migrated form whose id is absent
    from that namespace's ledger.

    Reports only — a token is never rewritten. The namespace comes from the
    token itself, so one pass covers every ledger and a §scxml- cite inside a
    synth-enrolled file is checked against the scxml ledger, matching how the
    validator scopes by token rather than by file.

    The code-span rule is mirrored from the pinned validator rather than
    invented here, because a checker that disagrees with the thing it mirrors
    reports violations the real gate does not have. `_is_code_span_mention`
    holds it, shared with the prose axis.
    """
    skipped = []
    for m in MIGRATED_TOKEN_RE.finditer(text):
        i = m.start()
        if not mask[i]:
            continue  # outside a comment -> never a citation
        if _is_code_span_mention(text, i):
            continue
        ns = m.group("ns")
        ids = token_ledgers.get(ns)
        if ids is None:
            continue  # no ledger loaded for that namespace -> nothing to claim
        sid = f"{ns}-{m.group('leaf')}"
        if sid in ids:
            continue
        skipped.append(
            {
                "line": lineno(i),
                "label": f"§{sid}",
                "id": sid,
                "reason": TOKEN_ABSENT_REASON,
            }
        )
    return skipped


def cited_section_ids(path, ledger_ids, prefix="W3C SCXML"):
    """The W3C SCXML sections a file cites, in either form, or None when the
    file is not UTF-8 text.

    The two forms are recognised by the same code the gates use: a prose or
    bare-sigil cite by the planner `--check` and `--apply` run, an
    already-§-form token by the pattern `--check-ledger` reads. Regions are
    the existence check's (`read_mask_for`), so a template, which is read whole,
    and a Python docstring count as they do there. A label naming no ledger
    section is left out; what to do about it is `--check-ledger`'s to say.

    Read-only, for the backend parity check, which asks which sections each
    backend's runtime and templates cite. A second recogniser for that question
    would be free to disagree with the gates about what a citation is.
    """
    text = _read_text(path)
    if text is None:
        return None
    _, migrations, _ = plan_file(path, ledger_ids, prefix, "scxml", mask_fn=read_mask_for)
    ids = {m["id"] for m in migrations}
    mask = read_mask_for(path, text)
    for m in MIGRATED_TOKEN_RE.finditer(text):
        if m.group("ns") != "scxml" or not mask[m.start()]:
            continue
        if _is_code_span_mention(text, m.start()):
            continue
        sid = f"scxml-{m.group('leaf')}"
        if sid in ledger_ids:
            ids.add(sid)
    return ids


def tracked_paths():
    """Repo-relative paths git tracks, as git stores them.

    `-z`, always. Without it git's default `core.quotePath` writes a path
    holding any byte outside printable ASCII as a quoted octal escape, which
    names no file on disk, and a caller splitting on whitespace also cuts a
    path with a space in two — either way the file is skipped in silence.

    A git that cannot answer raises. The one caller with an honest fallback,
    `_tracked_files`, catches it; every other caller must not read an empty
    list as an empty tree.
    """
    out = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "ls-files", "-z"],
        capture_output=True,
        timeout=60,
        check=True,
    )
    return [p.decode("utf-8", "surrogateescape") for p in out.stdout.split(b"\0") if p]


def _tracked_files():
    """Repo-relative paths git tracks, or None when that cannot be determined.

    None means "do not filter": outside a git checkout (a vendored copy, a
    release tarball) every file present is the content under review, so falling
    back to no filter is the honest default rather than silently checking
    nothing.
    """
    try:
        return set(tracked_paths())
    except (OSError, subprocess.SubprocessError):
        return None


# Exit status for "this check could not run", kept distinct from 1 ("the
# content is wrong") and from argparse's 2 ("the invocation is wrong"). An
# unreadable ledger used to surface as a plain traceback, and the calling gate
# reported it as `staged citation names a section absent from the ledger` — a
# verdict about the author's text for a fault in the checker's own inputs.
EXIT_CANNOT_RUN = 3


def load_ledger_ids(ledger_path):
    try:
        with open(ledger_path, "r", encoding="utf-8") as fh:
            store = json.load(fh)
    except OSError as e:
        print(f"ERROR: cannot read the ledger store {ledger_path}: {e}", file=sys.stderr)
        raise SystemExit(EXIT_CANNOT_RUN)
    except json.JSONDecodeError as e:
        print(f"ERROR: ledger store {ledger_path} is not valid JSON: {e}", file=sys.stderr)
        raise SystemExit(EXIT_CANNOT_RUN)
    if "sections" not in store:
        print(
            f"ERROR: ledger store {ledger_path} carries no `sections` map",
            file=sys.stderr,
        )
        raise SystemExit(EXIT_CANNOT_RUN)
    return set(store["sections"].keys())


def paths_from_toml(toml_path):
    """Extract the set_equality_validator `paths` array from a mnemosyne.toml.

    Returns each enrolled path resolved against REPO_ROOT (the toml's
    [workspace] root is the repo root). Reading the array here keeps the
    --check form gate in lockstep with what validate-code-refs covers: a
    dir enrolled in the toml is automatically form-gated, no second list to
    drift. Hand-rolled (no tomllib on the py3.10 CI image); the array is a
    flat list of quoted strings, with `#` comments stripped per line before
    the array is looked for: a `]` in a comment (`lib.rs`'s `#[path]`) ended
    the array there when they were stripped after, and every directory
    enrolled below that comment went unread."""
    with open(toml_path, "r", encoding="utf-8") as fh:
        text = fh.read()
    # Anchor the table header to a line start (re.MULTILINE) so a `#`-
    # commented mention of [plugins.set_equality_validator] earlier in the
    # file is not mistaken for the real table.
    sec = re.search(
        r"^\[plugins\.set_equality_validator\](.*?)(?:^\[|\Z)",
        text,
        re.DOTALL | re.MULTILINE,
    )
    body = _without_toml_comments(sec.group(1) if sec else text)
    arr = re.search(r"paths\s*=\s*\[(.*?)\]", body, re.DOTALL)
    if not arr:
        raise SystemExit(f"no set_equality_validator.paths in {toml_path}")
    return [os.path.join(REPO_ROOT, p) for p in re.findall(r'"([^"]+)"', arr.group(1))]


def _without_toml_comments(text):
    """`text` with each line's comment removed: from a `#` that stands outside a
    basic string (`"..."`) to the end of its line."""
    kept = []
    for line in text.split("\n"):
        in_string = False
        escaped = False
        for at, ch in enumerate(line):
            if escaped:
                escaped = False
            elif in_string and ch == "\\":
                escaped = True
            elif ch == '"':
                in_string = not in_string
            elif ch == "#" and not in_string:
                line = line[:at]
                break
        kept.append(line)
    return "\n".join(kept)


def rewritable(path):
    """Whether the migrator may REWRITE this file: `mask_for` has a real
    comment grammar for it, so an edit lands inside a comment and nowhere else.

    The predicate is shared by both arms of `iter_source_files` on purpose. A
    directory walk always applied it; an explicitly named file did not, so
    `migrate_citations.py notes.md` ran the C tokenizer over markdown — a
    wrong answer rather than a conservative one, and under `--apply` a
    rewriting one. Callers that hand over a file list (the pre-commit stage
    passes the staged set) get the same coverage as the sweep instead of a
    second, accidental rule.

    This is NOT the predicate for reading. One predicate used to answer both
    questions, and that made "may I edit this file" decide "may I read this
    file for a false citation" — so the existence gate, whose whole job is
    reading, inherited a rewrite-safety list. Measured on this repo: the gate
    named `web/` among the trees it sweeps and scanned 0 of its 46 tracked
    files, because `.js`/`.css`/`.html` are not rewrite targets. Seven
    fabricated section numbers lived there, in a tree the gate reported as
    clean.
    """
    return (
        os.path.splitext(path)[1] in KNOWN_EXTS
        or os.path.basename(path) == "CMakeLists.txt"
    )


def iter_source_files(paths, predicate=rewritable):
    """Files under `paths` that `predicate` accepts.

    `predicate=None` means every file is a candidate — the reading side, where
    an extension list has no business deciding what a citation gate may see.
    Whether the bytes are text is then settled at the read (`_read_text`), the
    only place that actually knows.

    The predicate is given the FULL path in both arms. The walk arm used to
    pass a bare basename, which happens to work for an extension test and
    silently mis-answers any predicate that looks at the path or the content —
    a probe written against it read 0 violations from a tree that had 7.
    """
    for p in paths:
        if os.path.isfile(p):
            if predicate is None or predicate(p):
                yield p
        elif os.path.isdir(p):
            for root, dirs, files in os.walk(p):
                # `.git` is the object database, not content anyone authored.
                # Every other dotted directory IS authored content: skipping
                # them by the leading dot hid 33 tracked files from the
                # existence check, 21 of them CI workflows — the files that
                # describe the gates. Build outputs stay out for speed; nothing
                # tracked lives under them, and the tracking filter would
                # discard their verdicts anyway.
                dirs[:] = [
                    d
                    for d in dirs
                    if d != ".git" and d not in ("target", "node_modules", "build")
                ]
                for f in sorted(files):
                    full = os.path.join(root, f)
                    if predicate is None or predicate(full):
                        yield full


def list_cited(args):
    """`--list-cited`: the sections each tracked file under `args.paths` cites.

    Tracked content only, for the reason the existence gate gives: an untracked
    file is a build leftover, and a citation is a claim the repository makes.
    Prints `{"files": {path: [section ids]}, "files_scanned": n,
    "files_not_text": n}` with paths relative to the repository root and the
    ids sorted, so two runs over one tree print the same bytes.
    """
    ledger_ids = load_ledger_ids(args.ledger or DEFAULT_LEDGER)
    tracked = _tracked_files()

    def in_scope(path):
        if tracked is None:
            return True
        rel = os.path.relpath(os.path.abspath(path), REPO_ROOT)
        return rel.startswith("..") or rel in tracked

    report = {"files": {}, "files_scanned": 0, "files_not_text": 0}
    for path in iter_source_files(args.paths, in_scope):
        ids = cited_section_ids(path, ledger_ids, args.prefix)
        if ids is None:
            report["files_not_text"] += 1
            continue
        report["files_scanned"] += 1
        rel = os.path.relpath(os.path.abspath(path), REPO_ROOT)
        report["files"][rel] = sorted(ids)
    print(json.dumps(report, indent=1, sort_keys=True))
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "paths", nargs="*", help="files or directories to migrate"
    )
    ap.add_argument(
        "--namespace",
        default="scxml",
        choices=["scxml", "mesh", "wire", "synth", "bytesguard"],
        help="scxml: W3C-marked cites (default); mesh: bare §<n> SCE_MESH.md "
        "cites; wire: bare §W<n> Wire RFC wave cites; synth: protocol-"
        'synthesis RFC cites ("RFC §5.B" marked + bare §5.J.2 / §6.2.6); '
        "bytesguard: rfc-eventschema-bytes-guard.md-marked cites",
    )
    ap.add_argument(
        "--ledger",
        default=None,
        help="target atomic store (default: the namespace's workspace ledger)",
    )
    ap.add_argument(
        "--exclude-ledger",
        default=None,
        help="sibling ledger for the mesh cross-namespace guard "
        "(default: the scxml ledger)",
    )
    ap.add_argument("--prefix", default="W3C SCXML")
    ap.add_argument("--apply", action="store_true", help="write changes in place")
    ap.add_argument("--json", action="store_true", help="machine-readable report")
    ap.add_argument(
        "--check",
        action="store_true",
        help="read-only gate: exit 1 if any enrolled comment carries a "
        "free-text 'W3C SCXML <n>' section cite (it must be §scxml- form so "
        "validate-code-refs can gate it). The spec version 1.0 is "
        "allowlisted; string literals are out of scope (comment_only).",
    )
    ap.add_argument(
        "--check-ledger",
        action="store_true",
        help="read-only gate for trees kept in PROSE: exit 1 only if a "
        "section-SHAPED label names a section absent from the ledger (a "
        "fabricated cite). Unlike --check it does not demand §-form, so it "
        "suits tools/codegen/templates/, whose comments are emitted verbatim "
        "into generated code and must stay readable to consumers.",
    )
    ap.add_argument(
        "--report-root",
        default=None,
        help="report paths relative to this directory instead of the repo "
        "root. For scanning a materialised copy of content that lives "
        "elsewhere (the pre-commit stage checks `git checkout-index` output): "
        "a report naming the temp directory names a file the author cannot "
        "open, and the tracked-file scope test would see a path outside the "
        "repo and stop filtering.",
    )
    ap.add_argument(
        "--from-toml",
        default=None,
        help="check exactly the set_equality_validator paths enrolled in "
        "this mnemosyne.toml (keeps the form gate in lockstep with the "
        "validator's coverage instead of a hand-maintained dir list)",
    )
    ap.add_argument(
        "--only-enrolled",
        action="store_true",
        help="with --from-toml, judge only the PATHS GIVEN that lie inside "
        "the enrolled directories, instead of those plus every enrolled "
        "directory. For the pre-commit stage, which hands over the staged "
        "set: the form gate CI runs covers exactly the enrolled directories, "
        "so a staged file outside them is not its to judge, and one inside "
        "them must be, at the commit that introduces it and not at the push "
        "that carries a batch of commits (measured 2026-10-02: two free-text "
        "cites in an enrolled file reached CI because the commit stage ran "
        "the existence half only).",
    )
    ap.add_argument(
        "--list-cited",
        action="store_true",
        help="read-only: print, as JSON, the W3C SCXML sections each tracked "
        "file under the paths cites in either form, recognised as the gates "
        "recognise them. For the backend parity check.",
    )
    args = ap.parse_args(argv)

    if args.list_cited:
        if args.apply or args.check or args.check_ledger or args.only_enrolled:
            ap.error("--list-cited reads and reports; it takes paths and no gate flag")
        if args.namespace != "scxml":
            ap.error("--list-cited lists W3C SCXML sections, the scxml namespace")
        if args.from_toml:
            # The enrolled directories, so a caller asking about the code the
            # ledger validates names it by the enrolment and not by a copy.
            args.paths = list(args.paths) + paths_from_toml(args.from_toml)
        if not args.paths:
            ap.error("--list-cited needs paths, or --from-toml")
        return list_cited(args)

    # The existence gate reads a wider region than a rewrite may touch — a
    # Python docstring is documentation the language keeps in a string, so it
    # is judged but not editable. Combining the two flags would carry that
    # wider region into the writer and rewrite inside string literals. The
    # combination has no use anyway (`--check-ledger` demands no §-form, so
    # there is nothing for `--apply` to do about what it reports), so it is
    # refused here rather than left to behave.
    if args.apply and args.check_ledger:
        ap.error(
            "--apply cannot be combined with --check-ledger: the existence "
            "check judges regions (Python docstrings) that a rewrite must not "
            "edit, and its findings are corrected by hand, not migrated"
        )

    if args.only_enrolled and not args.from_toml:
        ap.error("--only-enrolled needs --from-toml: the enrolment it narrows to")
    if args.from_toml:
        enrolled = paths_from_toml(args.from_toml)
        if args.only_enrolled:
            # Paths are compared as repo-relative spellings: a materialised copy
            # of the index stands in for the tracked path it came from
            # (`--report-root`), and the enrolment is spelt against the repo.
            root = os.path.abspath(args.report_root) if args.report_root else REPO_ROOT
            inside = [os.path.relpath(e, REPO_ROOT) for e in enrolled]

            def enrolled_path(path):
                rel = os.path.relpath(os.path.abspath(path), root)
                return any(rel == e or rel.startswith(e + os.sep) for e in inside)

            args.paths = [p for p in args.paths if enrolled_path(p)]
            if not args.paths:
                # Nothing handed over is enrolled: not "no input", which is a
                # caller's mistake, but a set the form gate has nothing to say
                # about, and it says so rather than staying silent.
                print(
                    "citation-form check: OK — none of the paths given is "
                    "enrolled, so there is nothing for the form gate to judge."
                )
                return 0
        else:
            args.paths = list(args.paths) + enrolled
    if not args.paths:
        ap.error("no paths given (pass paths or --from-toml)")

    ledger_path = args.ledger or _NS_DEFAULT_LEDGER.get(args.namespace, DEFAULT_LEDGER)
    ledger_ids = load_ledger_ids(ledger_path)
    # The cross-namespace guard applies where numeric labels can collide:
    # mesh excludes against the W3C scxml ledger; synth (whose §6.2.6 / §3 /
    # §7 numbers exist in BOTH siblings) excludes against scxml AND mesh.
    # wire labels (W<n>) are unique, so no sibling ledger is loaded.
    exclude_ids = set()
    if args.namespace == "mesh":
        exclude_ids = load_ledger_ids(args.exclude_ledger or DEFAULT_LEDGER)
    elif args.namespace == "synth":
        if args.exclude_ledger:
            exclude_ids = load_ledger_ids(args.exclude_ledger)
        else:
            exclude_ids = load_ledger_ids(DEFAULT_LEDGER) | load_ledger_ids(
                DEFAULT_MESH_LEDGER
            )

    # The existence gate resolves an already-§-form token through the namespace
    # the token itself names, so every ledger is loaded; `--ledger` still
    # overrides the one for the selected namespace, which is what lets a test
    # point the gate at a fixture store.
    token_ledgers = None
    if args.check_ledger:
        token_ledgers = {}
        for ns, default_path in _ALL_NS_LEDGER.items():
            path = args.ledger if (args.ledger and ns == args.namespace) else default_path
            token_ledgers[ns] = load_ledger_ids(path)

    report_root = os.path.abspath(args.report_root) if args.report_root else REPO_ROOT
    report = {
        "migrations": [],
        "skipped": [],
        "files_changed": 0,
        "files_scanned": 0,
        "files_not_text": 0,
    }
    # Tracked content only, and decided at the file list rather than at the
    # verdict. A citation is a claim the REPOSITORY makes, and untracked files
    # make none: the hits there are gitignored generated artifacts left over
    # from a build that predates a template fix. Scanning them turns a citation
    # gate into a build-freshness gate. It also inflates the scanned count this
    # run reports — 9034 read against 6333 that could be judged, measured — and
    # a coverage number that counts files whose verdict is discarded is not a
    # coverage number.
    #
    # `tracked is None` (outside a git checkout: a vendored copy, a release
    # tarball) means do not filter, so the honest default there is to read
    # everything present rather than nothing.
    tracked = _tracked_files() if args.check_ledger else None

    def in_scope(path):
        if tracked is None:
            return True
        rel = os.path.relpath(os.path.abspath(path), REPO_ROOT)
        # Anything outside this repo (a caller-supplied directory, a test's
        # temp dir) is the content under review wherever it came from.
        return rel.startswith("..") or rel in tracked

    # Reading and rewriting are scoped by different questions. The form gates
    # rewrite, so they are confined to files with a comment grammar; the
    # existence check only reads, and nothing about a file's suffix makes a
    # fabricated section number in it true.
    #
    # The same split has to be made twice, because the scan is filtered twice:
    # once by which FILES are opened, and once by which REGIONS of an opened
    # file count. Only the first was split. The second kept the rewriter's
    # answer, so `.py` — the one family whose documentation is a string rather
    # than a comment — was read for its `#` lines and nothing else, and a
    # fabricated section number in a docstring passed every gate. Measured: 15
    # of 18 lexical contexts seen, the 3 blind ones all Python strings.
    predicate = in_scope if args.check_ledger else rewritable
    mask_fn = read_mask_for if args.check_ledger else rewrite_mask_for
    for path in iter_source_files(args.paths, predicate):
        new_text, migs, skips = plan_file(
            path,
            ledger_ids,
            args.prefix,
            args.namespace,
            exclude_ids,
            token_ledgers,
            mask_fn,
        )
        if new_text is None:
            report["files_not_text"] += 1
            continue
        report["files_scanned"] += 1
        rel = os.path.relpath(os.path.abspath(path), report_root)
        for d in migs:
            report["migrations"].append({"file": rel, **d})
        for d in skips:
            report["skipped"].append({"file": rel, **d})
        if migs:
            report["files_changed"] += 1
            if args.apply:
                with open(path, "w", encoding="utf-8") as fh:
                    fh.write(new_text)

    if args.check_ledger:
        # Hallucination gate for trees that deliberately stay in PROSE.
        #
        # `--check` bundles two demands: cites must be in §<ns>- form, AND every
        # section-shaped label must exist in the ledger. The form half cannot
        # apply to `tools/codegen/templates/`: a template comment has two
        # audiences, its own documentation and the text it EMITS into generated
        # code, and the same string serves both. Forcing §-form there rewrites
        # the citations that ship inside every generated file, and it puts
        # §ids into committed generated trees that the Rust scan set excludes —
        # measured, that made Mnemosyne R840 report 7 sections as reachable only
        # from an excluded tree even though the authoring templates were scanned
        # and bound.
        #
        # This mode keeps only the half that matters for those trees: a label
        # shaped like a section but absent from the ledger is a fabricated
        # citation and fails. Prose stays prose; a wrong section number cannot
        # survive. `label_to_id` already normalises lettered forms, and the same
        # allowlist logic as `--check` exempts the spec version and bare W3C
        # test numbers.
        #
        # A tree that yields no readable file is a gate reporting a verdict it
        # never reached. `web/` sat in the sweep list for as long as the list
        # existed and contributed 0 scanned files, so its seven fabricated
        # citations were "checked" at every push. The count is asserted here, at
        # the only place that knows it, rather than as a per-tree floor some gate
        # script would have to keep current. EXIT_CANNOT_RUN, not 1: nothing is
        # wrong with the author's text — the check did not run.
        if report["files_scanned"] == 0:
            print(
                "ERROR: no readable file under "
                + ", ".join(args.paths)
                + " — the existence check swept a path that yields nothing, so "
                "its verdict would cover no content.",
                file=sys.stderr,
            )
            return EXIT_CANNOT_RUN

        version_allowlist = {"1.0"}

        def is_violation(d):
            # Tracking scope is settled by `in_scope` when the file list is
            # built, so every record here is already about content the
            # repository claims. Filtering twice would let the two rules drift.
            #
            # A hidden citation is a violation whatever its label resolves to:
            # the number may be perfectly valid and still be invisible to every
            # gate, which is the defect. Ledger membership is irrelevant here.
            if d["reason"].startswith("citation hidden behind"):
                return True
            # An already-§-form token carries its own verdict: _plan_tokens
            # reports it only when the id is absent from the ledger it names.
            # The section-shaped-label test below cannot judge it — a lettered
            # id ("synth-5-B") has no dot.
            if d["reason"] == TOKEN_ABSENT_REASON:
                return True
            if d["reason"].startswith("quoted spec-string"):
                return False
            return d["label"] not in version_allowlist and "." in d["label"]

        bad = [d for d in report["skipped"] if is_violation(d)]
        if bad:
            print(
                "ERROR: citation(s) naming a section absent from the ledger. A "
                "section number that does not exist is a false claim about the "
                "spec, whether or not the cite is in §-form:",
                file=sys.stderr,
            )
            for d in sorted(bad, key=lambda d: (d["file"], d["line"])):
                # A token names its own section; rendering it as a migration
                # ("W3C SCXML `§synth-F4` -> `§synth-F4`") would misreport what
                # the file actually says.
                if d["reason"] == TOKEN_ABSENT_REASON:
                    print(
                        f"  {d['file']}:{d['line']}  §{d['id']}: {d['reason']}",
                        file=sys.stderr,
                    )
                    continue
                print(
                    f"  {d['file']}:{d['line']}  {args.prefix} {d['label']} "
                    f"-> §{d['id']}: {d['reason']}",
                    file=sys.stderr,
                )
            print(
                "\nResolve each against the ledger (title/body), then correct "
                "the number. Do NOT migrate it to §-form to silence this.",
                file=sys.stderr,
            )
            return 1
        # The file count is part of the verdict, not decoration: "OK" over a
        # scan set that quietly shrank reads exactly like "OK" over the whole
        # tree. Printing what was read lets the number be compared across runs.
        print(
            "ledger-existence check: OK — every section-shaped citation "
            f"resolves to a ledger section ({report['files_scanned']} files "
            f"read, {report['files_not_text']} not text)."
        )
        return 0

    if args.check and args.namespace != "scxml":
        # Non-scxml form gate: a *claimable* free-text cite (one --apply
        # would rewrite) is the violation; skipped cites are legitimately
        # bare (sibling-namespace numbers, other documents' ids, quoted
        # runtime strings) and stay for their own ledgers' rounds.
        if report["migrations"]:
            print(
                f"ERROR: free-text {args.namespace} RFC section cite(s) in "
                f"enrolled comments. Citations must use the §{args.namespace}- "
                "form so validate-code-refs can gate them against the ledger:",
                file=sys.stderr,
            )
            for d in sorted(report["migrations"], key=lambda d: (d["file"], d["line"])):
                print(f"  {d['file']}:{d['line']}  §{d['label']} -> §{d['id']}", file=sys.stderr)
            print(
                "\nMigrate with: python3 tools/mnemosyne-adoption/"
                f"migrate_citations.py <path> --namespace {args.namespace} --apply",
                file=sys.stderr,
            )
            return 1
        print(
            f"citation-form check: OK — no claimable free-text {args.namespace} "
            "section cites in enrolled comments."
        )
        return 0

    if args.check:
        # The spec is "SCXML 1.0"; "W3C SCXML 1.0" is the version, not a
        # section reference, so it legitimately stays prose.
        version_allowlist = {"1.0"}
        # migrations  = free-text cites that map to a real section (must be
        #               §scxml- form).
        # skipped     = free-text whose id is not in the ledger. Three sub-
        #               cases, only the third is a violation:
        #                 - the version string ("1.0", allowlisted);
        #                 - a bare integer ("403") — a W3C IRP *test* number,
        #                   not a spec section (sections are 1-7 + lettered
        #                   appendices, all in the ledger), so it stays prose;
        #                 - a section-SHAPED label not in the ledger ("5.11",
        #                   "3.13.2", "G.99") — a hallucinated / wrong section
        #                   cite that must be rewritten to §scxml- so that
        #                   validate-code-refs surfaces it as section_missing.
        #               (String-literal cites carry a different reason and are
        #               out of scope — the validator is comment_only.)
        violations = list(report["migrations"])
        for d in report["skipped"]:
            # A hidden citation ("W3C SCXML Section 3.6") is a violation whatever
            # its label resolves to — the number is not in the position the
            # validator inspects, so the cite is ungated even though it is right.
            if d["reason"].startswith("citation hidden behind"):
                violations.append(d)
                continue
            if d["reason"].startswith("quoted spec-string"):
                continue
            if d["label"] in version_allowlist:
                continue
            if "." not in d["label"]:
                continue
            violations.append(d)
        if violations:
            print(
                "ERROR: free-text 'W3C SCXML <n>' section cite(s) in enrolled "
                "comments. Citations must use the §scxml- form so "
                "validate-code-refs can gate them against the ledger:",
                file=sys.stderr,
            )
            for d in sorted(violations, key=lambda d: (d["file"], d["line"])):
                print(
                    f"  {d['file']}:{d['line']}  W3C SCXML {d['label']} "
                    f"-> §{d['id']}",
                    file=sys.stderr,
                )
            print(
                "\nMigrate with: python3 "
                "tools/mnemosyne-adoption/migrate_citations.py <path> --apply",
                file=sys.stderr,
            )
            return 1
        print(
            "citation-form check: OK — no free-text 'W3C SCXML <n>' section "
            "cites in enrolled comments."
        )
        return 0

    if args.json:
        json.dump(report, sys.stdout, indent=2, sort_keys=True)
        sys.stdout.write("\n")
    else:
        verb = "Rewrote" if args.apply else "Would rewrite"
        for d in report["migrations"]:
            print(f"  {d['file']}:{d['line']}  §{d['label']} -> §{d['id']}")
        if report["skipped"]:
            print("\n-- left unchanged (review) --")
            for d in report["skipped"]:
                print(f"  {d['file']}:{d['line']}  §{d['label']}  ({d['reason']})")
        print(
            f"\n{verb} {len(report['migrations'])} citation(s) in "
            f"{report['files_changed']} file(s); {len(report['skipped'])} left unchanged."
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
