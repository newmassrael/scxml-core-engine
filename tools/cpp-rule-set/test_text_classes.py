# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Cases for ``text_classes.py`` and ``rule_set_classes.py``: what is read off
a header, which headers are read, and how a baseline is held.

The gate is only as good as its reading: a `#pragma` in a comment is none, one
that a macro makes is one, and a header the search does not come to is judged by
nobody. Each is driven here on a text or a small tree of texts, so a reader that
went blind fails a case instead of reporting clean headers.

It stands beside what it reads and not in ``tests/``: the gate is asked as an
item is submitted, and such a gate runs no module from another directory.

Run with ``python3 tools/cpp-rule-set/test_text_classes.py``.
"""

from __future__ import annotations

import unittest
from pathlib import Path

import rule_set_classes as classes
import text_classes as tool

GUARDED = "// The licence.\n#ifndef SCE_A_H\n#define SCE_A_H\n{}\n#endif  // SCE_A_H\n"


def named(text: str):
    """The findings of ``text``, each as its line and class."""
    return [(finding.line, finding.name) for finding in tool.findings_in(text)]


class FindingsIn(unittest.TestCase):
    def test_a_guarded_header_whose_includes_stand_first_has_none(self):
        self.assertEqual(named(GUARDED.format("#include <cstdint>\n\nnamespace SCE {}")), [])

    def test_a_pragma_is_one_finding_and_no_guard_another(self):
        self.assertEqual(named("// The licence.\n#pragma once\n#include <cstdint>\n"),
                         [(2, "no-include-guard"), (2, "pragma")])

    def test_a_pragma_a_macro_makes_is_one(self):
        self.assertEqual(named(GUARDED.format('#define QUIET \\\n    _Pragma("once")')),
                         [(4, "pragma")])

    def test_a_directive_inside_a_comment_or_a_raw_string_is_none(self):
        self.assertEqual(named(GUARDED.format(
            "/* Once:\n#pragma once\n*/\nauto a = R\"x(\n#pragma once\n)x\";\n"
            "// #pragma once")), [])

    def test_a_quote_in_a_character_and_a_digit_separator_start_no_string(self):
        self.assertEqual(named(GUARDED.format(
            "auto a = '\"';\nauto b = 1'000;\n#pragma pack(1)\nauto c = '\"';")),
            [(6, "pragma")])

    def test_an_include_after_a_declaration_is_one_and_after_a_directive_is_none(self):
        self.assertEqual(named(GUARDED.format(
            "#if SCE_X\n#include <a>\n#endif\n#include <b>\nint f();\n#include <c>")),
            [(9, "include-after-code")])


class IsOneGuard(unittest.TestCase):
    def guard(self, text: str) -> bool:
        return tool.is_one_guard(list(tool.lines_of(text)))

    def test_the_whole_file_stands_inside_it(self):
        self.assertTrue(self.guard(GUARDED.format("#if A\nint a;\n#else\nint b;\n#endif")))
        self.assertFalse(self.guard("#include <a>\n" + GUARDED.format("int a;")))
        self.assertFalse(self.guard(GUARDED.format("int a;") + "int b;\n"))

    def test_a_guard_that_ends_and_another_that_begins_are_not_one(self):
        self.assertFalse(self.guard(GUARDED.format("int a;") + "#if B\nint b;\n#endif\n"))

    def test_the_name_it_asks_is_the_name_it_defines(self):
        self.assertFalse(self.guard("#ifndef A_H\n#define B_H\n#endif\n"))
        self.assertFalse(self.guard("#ifndef A_H\n#define A_H 1\n#endif\n"))


class HeldHeaders(unittest.TestCase):
    TREE = {
        "tools/codegen/templates/machine.jinja2": '#include "static/Engine.h"\n{{ header }}',
        "sce-build/src/forge/names.rs": 'const BOUNDED: &str = "sce/forge/bounded.h"; // <core/Said.h>',
        "sce/include/static/Engine.h": '#if X\n#include "Beside.h"\n#endif\n#include <core/A.h>',
        "sce/include/static/Beside.h": "// #include <core/Commented.h>",
        "sce/include/core/A.h": '#include "static/Engine.h"',
        "sce/include/core/Said.h": "",
        "sce/include/core/Commented.h": "",
        "sce/include/runtime/Interpreter.h": '#include "core/A.h"',
        "backends/cpp/forge-runtime/include/sce/forge/bounded.h": "",
        "tests/forge/expected/a.h": "",
        "tests/forge/expected/a.c.h": "",
        "tests/forge/expected/deep/b.h": "",
        "backends/c/runtime/c.h": "",
    }

    def test_they_are_what_a_printer_names_and_what_that_includes(self):
        self.assertEqual(tool.held_headers(list(self.TREE), self.TREE.__getitem__), [
            "backends/cpp/forge-runtime/include/sce/forge/bounded.h",
            "sce/include/core/A.h",
            "sce/include/core/Said.h",
            "sce/include/static/Beside.h",
            "sce/include/static/Engine.h",
            "tests/forge/expected/a.h"])


class Baseline(unittest.TestCase):
    OWED = {("a.h", "pragma"): 1, ("b.h", "union"): 2}

    def test_what_is_written_is_what_is_read(self):
        self.assertEqual(classes.parse_baseline(classes.render_baseline(self.OWED)), self.OWED)

    def test_a_line_no_gate_would_write_is_refused(self):
        for line, says in (("a.h\tpragma", "is no file, class and count"),
                           ("a.h\tpragma\t0", "is no file, class and count"),
                           ("a.h\tnobodys\t1", "of a class no gate holds"),
                           ("a.h\tpragma\t1\na.h\tpragma\t1", "says again")):
            with self.subTest(line), self.assertRaisesRegex(classes.BaselineError, says):
                classes.parse_baseline(line)

    def test_a_gate_is_handed_the_lines_of_its_classes(self):
        self.assertEqual(classes.held_by(classes.TEXT_GATE, self.OWED), {("a.h", "pragma"): 1})
        self.assertEqual(classes.held_by(classes.CORPUS_GATE, self.OWED), {("b.h", "union"): 2})

    def test_it_is_held_both_ways(self):
        found, places = tool.read_all(["a.h"], {"a.h": GUARDED.format(
            "#pragma pack(1)\n#pragma pack()")}.__getitem__)
        self.assertEqual(classes.judge(found, {("a.h", "pragma"): 2}, places), [])
        self.assertEqual(classes.judge(found, {("a.h", "pragma"): 1}, places), [
            "a.h: pragma: 2 found and 1 owed",
            "  a.h:4: #pragma pack(1)", "  a.h:5: #pragma pack()"])
        self.assertEqual(classes.judge({}, {("a.h", "pragma"): 1}, {}), [
            "a.h: pragma: 0 found and 1 owed: the baseline shrinks in the commit that cleared "
            "them"])


class TheTable(unittest.TestCase):
    def test_each_class_the_text_is_read_for_is_the_text_gates(self):
        found = {name for text in ("int a;\n#include <a>\n#pragma once\n",)
                 for _, name in named(text)}
        self.assertEqual(found, set(classes.TEXT_CLASSES))

    def test_each_class_a_query_finds_has_its_query_and_each_query_its_class(self):
        held = {path.name for path in (Path(classes.__file__).parent / "queries").iterdir()
                if path.is_dir()}
        self.assertEqual(held, set(classes.QUERY_CLASSES))
        self.assertFalse(set(classes.TEXT_CLASSES) & set(classes.QUERY_CLASSES))


if __name__ == "__main__":
    unittest.main()
