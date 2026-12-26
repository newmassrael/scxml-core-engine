# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Cases for ``cpp_rule_set.py``: what it makes of a query, and of an answer.

The gate's verdict is only as good as its reading of clang-query: a query whose
file did not parse, a matcher that finds nothing and one that finds too much
must each fail. Each is driven here with a stand-in that answers what
clang-query prints, so no case needs a C++ tool.

Run with ``python3 -m unittest discover -s tools/cpp-rule-set/tests``.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import cpp_rule_set as tool  # noqa: E402  (the path above is what finds it)

MATCHER = 'match unionDecl().bind("finding")'
CASES = "namespace cases {\nunion Either {  // finds\n    int number;\n};\n}\n"


def answers(source: Path, *lines: int, code: int = 0, before: str = "", count: int = -1):
    """A runner that answers a finding on each of ``lines`` of ``source``."""
    printed = "".join(f'Match #1:\n\n{source}:{line}:1: note: "finding" binds here\n'
                      for line in lines)
    total = len(lines) if count < 0 else count
    summary = f"{total} match{'' if total == 1 else 'es'}.\n"
    return lambda argv: (code, before + printed + summary)


class ReadQuery(unittest.TestCase):
    def test_a_query_is_its_matchers_and_the_texts_that_leave_a_finding_out(self):
        query = tool.read_query("union", f"# No union.\n\nunless-text \\)\\s*&\n{MATCHER}\n")
        self.assertEqual(query.matchers, (MATCHER,))
        self.assertTrue(query.unless_text[0].search("value() &"))

    def test_a_query_that_asks_nothing_is_refused(self):
        with self.assertRaisesRegex(ValueError, "holds no matcher"):
            tool.read_query("union", "# No union.\n")

    def test_a_line_that_binds_no_finding_is_refused(self):
        with self.assertRaisesRegex(ValueError, "line 1 .* is no matcher"):
            tool.read_query("union", 'match unionDecl().bind("root")\n')


class DeclarationAt(unittest.TestCase):
    def test_a_declaration_ends_with_the_line_of_its_first_brace_or_semicolon(self):
        lines = ["int &value()  // the one it holds", "    const &", "{ return value_; }", "int a;"]
        self.assertEqual(tool.declaration_at(lines, 1),
                         "int &value()  \n    const &\n{ return value_; }")


class Judge(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.source = Path(directory.name) / "cases.cpp"
        self.source.write_text(CASES, encoding="utf-8")
        self.query = tool.read_query("union", MATCHER)

    def judge(self, run, query=None):
        return tool.judge(query or self.query, "clang-query", self.source, tool.PARSE_FLAGS, run)

    def test_a_query_that_finds_the_marked_line_and_no_other_holds(self):
        self.assertEqual(self.judge(answers(self.source, 2)), [])

    def test_a_marked_line_not_found_and_a_found_line_not_marked_are_named(self):
        self.assertEqual(self.judge(answers(self.source, 3)), [
            "line 2 is marked and not found: union Either {  // finds",
            "line 3 is found and not marked: int number;"])

    def test_a_matcher_that_finds_nothing_is_named(self):
        self.assertEqual(self.judge(answers(self.source)), [f"it finds nothing with: {MATCHER}"])

    def test_a_file_that_did_not_parse_fails_though_the_findings_agree(self):
        problems = self.judge(answers(
            self.source, 2, before=f"{self.source}:1:10: fatal error: 'x' file not found\n"))
        self.assertEqual(len(problems), 1)
        self.assertIn("did not read the file whole", problems[0])

    def test_a_matcher_clang_query_refused_fails(self):
        problems = self.judge(answers(self.source, 2, code=1, before="1:1: Matcher not found\n"))
        self.assertIn("clang-query ended 1", problems[0])

    def test_an_answer_short_of_a_matcher_fails(self):
        two = tool.read_query("union", f"{MATCHER}\n{MATCHER}\n")
        self.assertEqual(self.judge(answers(self.source, 2), two),
                         ["clang-query answered 1 of 2 matcher(s)"])

    def test_a_run_past_its_time_fails(self):
        def run(argv):
            raise subprocess.TimeoutExpired(argv, tool.QUERY_TIMEOUT_S)
        self.assertEqual(self.judge(run), [f"clang-query took more than {tool.QUERY_TIMEOUT_S} s"])

    def test_a_finding_whose_declaration_holds_the_text_is_none(self):
        self.source.write_text("int &a() &;\nint &b();  // finds\n", encoding="utf-8")
        query = tool.read_query("union", f"unless-text \\)\\s*&\n{MATCHER}\n")
        self.assertEqual(self.judge(answers(self.source, 1, 2), query), [])

    def test_cases_that_mark_nothing_or_everything_show_nothing(self):
        self.source.write_text("union Either {};\n", encoding="utf-8")
        self.assertEqual(self.judge(answers(self.source)),
                         ["no line of its cases is marked `// finds`"])
        self.source.write_text("union Either {};  // finds\n", encoding="utf-8")
        self.assertIn("every line of its cases is marked", self.judge(answers(self.source, 1))[0])


class TheQueriesOfTheTree(unittest.TestCase):
    def test_every_query_of_the_tree_is_read_and_has_its_cases(self):
        names = sorted(path.name for path in tool.QUERIES.iterdir() if path.is_dir())
        self.assertTrue(names)
        for name in names:
            with self.subTest(name):
                text = (tool.QUERIES / name / "query").read_text(encoding="utf-8")
                self.assertTrue(tool.read_query(name, text).matchers)
                self.assertTrue(text.startswith("# "), "a query says first what it holds")
                self.assertIn("// finds", (tool.QUERIES / name / "cases.cpp")
                              .read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
