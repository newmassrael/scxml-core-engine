#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
"""Filter a clang AST JSON dump into a public-symbol manifest line stream.

Stdin: output of `clang++-19 -Xclang -ast-dump=json -fsyntax-only <header>`,
read as C++, or as C11 for a header that is C11's alone, whose scan names the
headers to record after the include dir.
Stdout: one JSON object per line (compact, sort_keys=True) for each public
declaration whose defining file lives inside the include dir passed as argv.

Invoked once per header by scripts/emit_embed_manifest.sh. The caller
merges, deduplicates, sorts, and wraps the result into embed/MANIFEST.json.

Recognised declarations (everything else is silently skipped):
  * CXXRecordDecl with `completeDefinition` — class/struct body, public
    members only (access="public" in classes; unmarked in structs).
  * FunctionDecl at namespace scope — free function, full qualType.
  * EnumDecl — scoped or unscoped enum, enumerator names only (values are
    omitted to avoid spurious drift on renumbered internals).
  * TypedefDecl / TypeAliasDecl — aliased qualType.

Class templates and function templates are unwrapped one level deep and
reported with a `<T>` suffix on the qualified name so template drift is
visible without exploding the manifest with instantiations.

The dump is read one declaration of the translation unit at a time, and only
those that name the include dir are parsed (`_top_level`): almost all of a
header's dump is the standard library's. Loaded whole, the dump of
static/StaticExecutionEngine.h, 932 MB of text, took this program 3.1 GB and as
long as clang took to write it, and the number of headers scanned at once was
bounded by that memory and not by the processors.
"""
from __future__ import annotations

import json
import os
import re
import sys


WANTED_TOP = (
    "CXXRecordDecl",
    "FunctionDecl",
    "EnumDecl",
    "TypedefDecl",
    "TypeAliasDecl",
    "ClassTemplateDecl",
    "FunctionTemplateDecl",
)


def _qualified(path, name):
    parts = [p for p in path if p]
    if name:
        parts.append(name)
    return "::".join(parts)


def _public_members(record_node):
    tag = record_node.get("tagUsed", "class")
    default_access = "public" if tag == "struct" else "private"
    members = []
    for child in record_node.get("inner", []) or []:
        kind = child.get("kind")
        if kind in (None, "AccessSpecDecl", "CXXRecordDecl"):
            # AccessSpecDecl mutations are reflected in each FieldDecl/MethodDecl
            # via child["access"]; the bare decl itself carries no signal.
            continue
        if child.get("isImplicit"):
            # A special member the compiler declared, not the header: clang
            # declares one only where a use in the translation unit asks for
            # it, and works out its exception specification lazily, so whether
            # it appears, and whether it is `noexcept`, differs between clang
            # builds (19.1.1 and 19.1.7 disagreed on `SCE::Forge::Cbor::Head`'s
            # default constructor). It follows from the fields, which are
            # recorded; an explicitly defaulted member is written and stays.
            continue
        access = child.get("access", default_access)
        if access != "public":
            continue
        name = child.get("name") or ""
        qtype = (child.get("type") or {}).get("qualType", "")
        if kind == "FieldDecl":
            members.append(f"field {qtype} {name}".strip())
        elif kind in ("CXXMethodDecl", "CXXConstructorDecl", "CXXDestructorDecl"):
            members.append(f"method {qtype} {name}".strip())
        elif kind == "EnumDecl":
            members.append(f"enum {name}")
        elif kind in ("TypedefDecl", "TypeAliasDecl"):
            members.append(f"using {name} = {qtype}")
        elif kind in ("FriendDecl", "StaticAssertDecl"):
            # Not part of the public API surface.
            continue
        elif kind in ("FunctionTemplateDecl", "ClassTemplateDecl"):
            members.append(f"template {kind} {name}")
    return sorted(set(members))


def _extract_function(node, qualified_name, header):
    qtype = (node.get("type") or {}).get("qualType", "")
    # clang qualType for a function looks like "ReturnType (P1, P2)".
    # Splice the qualified name in so the manifest reads as a signature.
    if "(" in qtype:
        ret, rest = qtype.split("(", 1)
        signature = f"{ret.rstrip()} {qualified_name}({rest}"
    else:
        signature = f"{qtype} {qualified_name}".strip()
    return {
        "kind": "function",
        "name": qualified_name,
        "header": header,
        "signature": signature,
    }


def _extract_record(node, qualified_name, header):
    return {
        "kind": node.get("tagUsed", "class"),
        "name": qualified_name,
        "header": header,
        "members": _public_members(node),
    }


def _extract_enum(node, qualified_name, header):
    values = []
    for child in node.get("inner", []) or []:
        if child.get("kind") == "EnumConstantDecl" and child.get("name"):
            values.append(child["name"])
    return {
        "kind": "enum",
        "name": qualified_name,
        "header": header,
        "values": values,
    }


def _extract_typedef(node, qualified_name, header):
    return {
        "kind": "typedef",
        "name": qualified_name,
        "header": header,
        "type": (node.get("type") or {}).get("qualType", ""),
    }


def _portable(value, include_dir):
    """`value` with the include dir taken off every path clang wrote into it.

    clang names a lambda's type by where it is written, `(lambda at
    <absolute path>:<line>:<column>)`, and the include dir is a scratch copy
    whose absolute path differs on every emit, so a signature that carries
    one would make the manifest a function of where it was emitted.
    """
    if isinstance(value, str):
        return value.replace(include_dir, "")
    if isinstance(value, list):
        return [_portable(v, include_dir) for v in value]
    if isinstance(value, dict):
        return {k: _portable(v, include_dir) for k, v in value.items()}
    return value


def _walk(node, include_dir, path, current_file, out, only):
    loc = node.get("loc") or {}
    if "file" in loc:
        current_file = loc["file"]
    kind = node.get("kind")
    name = node.get("name", "")

    in_target = bool(current_file) and current_file.startswith(include_dir)

    if kind == "NamespaceDecl" and name:
        new_path = path + [name]
        for child in node.get("inner", []) or []:
            _walk(child, include_dir, new_path, current_file, out, only)
        return

    if in_target and kind in WANTED_TOP and name:
        qn = _qualified(path, name)
        rel_header = os.path.relpath(current_file, include_dir)
        if only and rel_header not in only:
            return
        emitted = None
        if kind == "FunctionDecl":
            emitted = _extract_function(node, qn, rel_header)
        elif kind == "CXXRecordDecl" and node.get("completeDefinition"):
            emitted = _extract_record(node, qn, rel_header)
        elif kind == "EnumDecl":
            emitted = _extract_enum(node, qn, rel_header)
        elif kind in ("TypedefDecl", "TypeAliasDecl"):
            emitted = _extract_typedef(node, qn, rel_header)
        elif kind == "ClassTemplateDecl":
            for child in node.get("inner", []) or []:
                if child.get("kind") == "CXXRecordDecl" and child.get("completeDefinition"):
                    emitted = _extract_record(child, qn + "<T>", rel_header)
                    break
        elif kind == "FunctionTemplateDecl":
            for child in node.get("inner", []) or []:
                if child.get("kind") == "FunctionDecl":
                    emitted = _extract_function(child, qn + "<T>", rel_header)
                    break
        if emitted is not None:
            emitted = _portable(emitted, include_dir)
            if "members" in emitted:
                emitted["members"] = sorted(set(emitted["members"]))
            out.write(json.dumps(emitted, sort_keys=True, ensure_ascii=False) + "\n")
        return

    for child in node.get("inner", []) or []:
        _walk(child, include_dir, path, current_file, out, only)


class NotADump(Exception):
    """What stdin holds is not a whole dump as clang prints one."""


#: How clang prints the translation unit: indented by two, so its declarations
#: are the elements at four, each from a line that opens it to the first line
#: that closes at the same column. A line inside one is indented further, and a
#: string in it holds no newline, since JSON escapes them.
_DECLARATIONS = b'\n  "inner": [\n'
_OPENS = b"    {\n"
_CLOSES = b"\n    }"
_BLOCK = 1 << 24


def _top_level(stream):
    """The JSON text of each declaration of the translation unit `stream`
    dumps, in order. A dump that is cut short, or laid out in any other way,
    is `NotADump`: read on, it would lose declarations and say nothing."""
    text = stream.read(_BLOCK)
    start = text.find(_DECLARATIONS)
    if not text.startswith(b"{\n") or start < 0:
        raise NotADump("it does not open a translation unit")
    at = start + len(_DECLARATIONS)
    while True:
        # Where the search for this element's end goes on from: a block read
        # later may complete a `_CLOSES` that the text so far ends inside.
        seen = at
        while (end := text.find(_CLOSES, seen)) < 0 or len(text) < end + len(_CLOSES) + 2:
            seen = max(at, len(text) - len(_CLOSES)) if end < 0 else end
            more = stream.read(max(_BLOCK, len(text) - at))
            if not more:
                raise NotADump("it ends inside a declaration")
            text, seen, at = text[at:] + more, seen - at, 0
        if not text.startswith(_OPENS, at):
            raise NotADump("a declaration does not begin where one should")
        end += len(_CLOSES)
        yield text[at:end]
        if text.startswith(b",\n", end):
            at = end + 2
        elif text.startswith(b"\n", end):
            break
        else:
            raise NotADump("a declaration is followed by neither another nor the end")
    if (text[end:] + stream.read()).split() != [b"]", b"}"]:
        raise NotADump("it does not close the translation unit")


def main(argv):
    if len(argv) < 2:
        print("usage: _embed_manifest_filter.py <embed-include-dir> [<header> ...]",
              file=sys.stderr)
        return 2
    # Headers, by their paths below the include dir, whose declarations alone
    # are recorded; none for a scan that records every header's.
    only = set(argv[2:])
    include_dir = os.path.abspath(argv[1]).rstrip("/") + "/"
    # A declaration is walked from the files its own text places nodes in
    # (`_walk`), so one that places none in the include dir records nothing.
    # Clang also names a file as the one a location's file is included from,
    # which places nothing there: those are taken off the count.
    placed = b'"file": ' + json.dumps(include_dir, ensure_ascii=False)[:-1].encode("utf-8")
    included_from = re.compile(rb'"includedFrom": \{\s*' + re.escape(placed))
    try:
        for declaration in _top_level(sys.stdin.buffer):
            named = declaration.count(placed)
            if named > sum(1 for _ in included_from.finditer(declaration)):
                _walk(json.loads(declaration), include_dir, path=[], current_file=None,
                      out=sys.stdout, only=only)
    except (NotADump, json.JSONDecodeError) as exc:
        print(f"ERROR: clang AST JSON parse failed: {exc}", file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
