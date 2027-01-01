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


class GuardOf(unittest.TestCase):
    def test_a_guard_is_the_words_of_the_path_below_its_include_directory(self):
        for path, guard in (
                ("sce/include/types.h", "SCE_CPP_TYPES_H"),
                ("sce/include/core/AOTEventQueue.h", "SCE_CPP_CORE_AOT_EVENT_QUEUE_H"),
                ("sce/include/mesh/third_party/AuthClassifier.h",
                 "SCE_CPP_MESH_THIRD_PARTY_AUTH_CLASSIFIER_H"),
                ("backends/cpp/forge-runtime/include/sce/forge/queue_rings.h",
                 "SCE_CPP_SCE_FORGE_QUEUE_RINGS_H")):
            with self.subTest(path):
                self.assertEqual(tool.guard_of(path), guard)

    def test_a_header_the_generator_writes_is_guarded_as_it_names_it(self):
        self.assertIsNone(tool.guard_of("sce/include/generated/error_reason.h"))
        self.assertIsNone(tool.guard_of("tests/forge/expected/a.h"))

    def test_no_two_headers_of_the_tree_have_one_guard(self):
        named: dict = {}
        for path in tool.tracked_files(tool.ROOT):
            if path.startswith(tool.INCLUDE_ROOTS) and path.endswith(tool.HEADER_SUFFIXES):
                named.setdefault(tool.guard_of(path), []).append(path)
        named.pop(None, None)
        self.assertGreater(len(named), 300)
        self.assertEqual({guard: paths for guard, paths in named.items() if len(paths) > 1}, {})

    def test_no_printer_writes_a_name_that_begins_as_a_guard_of_a_path_does(self):
        # A document names what the generator guards, so a guard it could print
        # is one a document can take from a header of the runtime.
        self.assertEqual([path for path in tool.tracked_files(tool.ROOT)
                          if path.startswith(tool.PRINTERS) and tool.GUARD_PREFIX
                          in (tool.ROOT / path).read_text(encoding="utf-8", errors="replace")],
                         [])


class WithGuard(unittest.TestCase):
    def test_it_stands_in_place_of_the_pragma_and_ends_the_file(self):
        text = "// The licence.\n\n#pragma once\n\n#include <a>\n\nint a;"
        guarded = tool.with_guard(text, "SCE_CPP_A_H")
        self.assertEqual(guarded, "// The licence.\n\n#ifndef SCE_CPP_A_H\n#define SCE_CPP_A_H\n\n"
                                  "#include <a>\n\nint a;\n\n#endif  // SCE_CPP_A_H\n")
        self.assertEqual(tool.findings_in(guarded, "SCE_CPP_A_H"), [])
        self.assertEqual(tool.with_guard(guarded, "SCE_CPP_A_H"), guarded)

    def test_a_guard_by_another_name_is_found_and_takes_the_name_of_the_path(self):
        text = GUARDED.format("int a;")
        self.assertEqual([(finding.line, finding.name, finding.text)
                          for finding in tool.findings_in(text, "SCE_CPP_A_H")],
                         [(2, "no-include-guard",
                           "#ifndef SCE_A_H, and its path names it SCE_CPP_A_H")])
        self.assertEqual(tool.with_guard(text, "SCE_CPP_A_H"),
                         text.replace("SCE_A_H", "SCE_CPP_A_H"))

    def test_a_header_that_begins_with_neither_is_refused(self):
        for text in ("int a;\n", "#include <a>\n#pragma once\n", ""):
            with self.subTest(text), self.assertRaisesRegex(ValueError, "no guard and no #pragma"):
                tool.with_guard(text, "SCE_CPP_A_H")


class CppTemplates(unittest.TestCase):
    TREE = {
        "tools/codegen/templates/state_machine.jinja2": "{# It's one. #}\n#ifndef {{ guard }}\n",
        "tools/codegen/templates/mesh/cpp/transport.h.jinja2": "// A router.\n#pragma once\n",
        "tools/codegen/templates/forge/c/seam.h.jinja2": "#pragma once\n",
        "tools/codegen/templates/_macros/section.jinja2": '#define A _Pragma("b")\n',
    }

    def test_a_pragma_a_template_of_cpp_prints_is_found_and_nothing_else_is(self):
        templates = tool.cpp_templates(list(self.TREE))
        self.assertEqual(templates, ["tools/codegen/templates/mesh/cpp/transport.h.jinja2",
                                     "tools/codegen/templates/state_machine.jinja2"])
        found, _ = tool.read_all([], templates, self.TREE.__getitem__)
        self.assertEqual(found, {(templates[0], "pragma"): 1})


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

    def test_a_header_of_the_c11_runtime_is_reached_through_what_cpp_prints(self):
        tree = {
            "tools/codegen/templates/state_machine.jinja2": '#include "sce/engine/run.h"',
            "tools/codegen/templates/forge/c/seam.h.jinja2": '#include <sce/seam.h>',
            "sce/include/static/Engine.h": '#include <sce/store.h>',
            "sce-build/src/forge/names.rs": '"static/Engine.h" "sce/rust_named.h"',
            "backends/c/runtime/include/sce/engine/run.h": '#include <sce/tables.h>',
            "backends/c/runtime/include/sce/tables.h": "",
            "backends/c/runtime/include/sce/seam.h": "",
            "backends/c/runtime/include/sce/store.h": "",
            "backends/c/runtime/include/sce/rust_named.h": "",
        }
        self.assertEqual(tool.held_headers(list(tree), tree.__getitem__), [
            "backends/c/runtime/include/sce/engine/run.h",
            "backends/c/runtime/include/sce/store.h",
            "backends/c/runtime/include/sce/tables.h",
            "sce/include/static/Engine.h"])

    def test_a_header_of_the_c11_runtime_keeps_its_own_guard(self):
        self.assertIsNone(tool.guard_of("backends/c/runtime/include/sce/engine/tables.h"))

    def test_a_header_named_where_a_run_does_not_read_is_told_with_who_names_it(self):
        beside = {
            "sce-build/src/forge/late.rs": 'const LATE: &str = "events/Late.h"; // "static/Engine.h"',
            "sce/include/core/Reaches.h": '#include "Beside.h"\n#include <runtime/Deep.h>',
            "sce/include/core/Beside.h": "",
            "sce/src/events/Late.h": "",
            "sce/src/runtime/Deep.h": "",
            "sce/src/runtime/Unnamed.h": "",
            "sce/src/core/Beside.h": "",
            "sce/src/static/Engine.h": "",
            "backends/c/mcu/events/Late.h": "",
        }
        tree = {**self.TREE, **beside}
        self.assertEqual(tool.passed_over(list(self.TREE), self.TREE.__getitem__), [])
        self.assertEqual(tool.passed_over(list(tree), tree.__getitem__), [
            ("sce/src/events/Late.h", "sce-build/src/forge/late.rs"),
            ("sce/src/runtime/Deep.h", "sce/include/core/Reaches.h")])

    def test_what_a_run_can_open_stands_where_it_says_it_reads(self):
        said = tuple(f"{path.rstrip('/')}/" for path in tool.reads())
        self.assertEqual([path for path in self.TREE if tool.is_read(path)
                          and not path.startswith(said)], [])
        self.assertTrue(classes.BASELINE.relative_to(tool.ROOT).as_posix().startswith(said))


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
        found, places = tool.read_all(["a.h"], [], {"a.h": GUARDED.format(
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

    def test_no_class_is_found_by_nothing(self):
        self.assertEqual([name for name, held in classes.CLASSES.items()
                          if not (held.warnings or held.checks or held.query or held.run)], [])

    def test_a_warning_and_a_check_find_one_class(self):
        said = [name for held in classes.CLASSES.values()
                for name in (*held.warnings, *(check.name for check in held.checks))]
        self.assertEqual(len(said), len(set(said)))
        self.assertEqual(classes.class_of_warning("sign-conversion"), "implicit-conversion")
        self.assertEqual(classes.class_of_warning("shadow=compatible-local"), "name-hiding")
        self.assertIsNone(classes.class_of_warning("undef"))

    def test_a_check_finds_its_class_with_the_messages_of_the_class_alone(self):
        macro = "cppcoreguidelines-macro-usage"
        self.assertEqual(classes.class_of_check(macro, "function-like macro 'A' used; consider"),
                         "function-like-macro")
        self.assertIsNone(classes.class_of_check(macro, "macro 'A' used to declare a constant"))


if __name__ == "__main__":
    unittest.main()
