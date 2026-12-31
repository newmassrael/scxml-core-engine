# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Cases for ``cpp_rule_set.py``: what it makes of a query, and of an answer.

The gate's verdict is only as good as its reading of clang-query and
clang-tidy: a file that did not parse, a reader that finds nothing and one that
finds too much must each fail. Each is driven here with a stand-in that answers
what the program prints, so no case needs a C++ tool.

Run with ``python3 -m unittest discover -s tools/cpp-rule-set/tests``.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import cpp_rule_set as tool  # noqa: E402  (the path above is what finds it)
import rule_set_classes as classes  # noqa: E402

MATCHER = 'match unionDecl(isExpansionInMainFile()).bind("finding")'
CASES = "namespace cases {\nunion Either {  // finds\n    int number;\n};\n}\n"
FIELD = 'fieldDecl(isExpansionInMainFile(), hasParent(recordDecl().bind("outer")))'
OUTER = f'match {FIELD}.bind("finding")'
NAMED = f'named-as {FIELD}.bind("named")'


def bound(source: Path, line: int, name: str = "finding", column: int = 1) -> str:
    """What clang-query prints of one node a match bound."""
    return f'{source}:{line}:{column}: note: "{name}" binds here\n    1 | text\n      | ^\n'


def summary(count: int) -> str:
    return f"{count} match{'' if count == 1 else 'es'}.\n"


def answers(source: Path, *lines: int, code: int = 0, before: str = ""):
    """A runner that answers a finding on each of ``lines`` of ``source``."""
    printed = "".join(f"Match #{number}:\n\n{bound(source, line)}\n"
                      for number, line in enumerate(lines, start=1))
    return lambda argv, seconds: (code, before + printed + summary(len(lines)))


class ReadQuery(unittest.TestCase):
    def test_a_query_is_its_matchers_and_the_texts_that_leave_a_finding_out(self):
        query = tool.read_query("union", f"# No union.\n\nunless-text \\)\\s*&\n{MATCHER}\n")
        self.assertEqual(query.matchers, (MATCHER,))
        self.assertEqual(query.named_as, ())
        self.assertTrue(query.unless_text[0].search("value() &"))

    def test_a_name_to_share_is_asked_for_as_a_matcher_of_its_own(self):
        query = tool.read_query("name-hiding", f"{OUTER}\n{NAMED}\n")
        self.assertEqual(query.named_as, ("match " + NAMED[len("named-as "):],))

    def test_a_query_that_asks_nothing_is_refused(self):
        with self.assertRaisesRegex(ValueError, "holds no matcher"):
            tool.read_query("union", "# No union.\n")

    def test_a_line_that_binds_no_finding_or_asks_of_every_file_is_refused(self):
        for line in (MATCHER.replace("finding", "root"),
                     MATCHER.replace("isExpansionInMainFile()", "")):
            with self.subTest(line), self.assertRaisesRegex(ValueError, "line 1 of its query"):
                tool.read_query("union", line)

    def test_a_name_to_share_where_the_findings_have_no_outer_is_refused(self):
        with self.assertRaisesRegex(ValueError, 'bind no "outer"'):
            tool.read_query("name-hiding", f"{MATCHER}\n{NAMED}\n")


class TextAt(unittest.TestCase):
    LINES = ("[[nodiscard]] std::map<int, std::pair<int, int>> held_;  // the pairs",
             "int &value()  // the one it holds", "    const &", "{ return value_; }",
             "bool operator==(const Either &other) const;", "using Host = Outer::Host;",
             "std::array<int, 2> pair_{1, 2};", "std::function<void(int)> told;")

    def test_a_declaration_runs_from_its_first_character_to_a_brace_or_semicolon(self):
        self.assertEqual(tool.declaration_at(self.LINES, tool.Place("a.h", 2, 6)),
                         "value()  \n    const &\n{ return value_; }")

    def test_the_name_is_what_is_declared_and_an_operator_has_none(self):
        names = [tool.name_at(self.LINES, tool.Place("a.h", line, 1))
                 for line in (1, 2, 5, 6, 7, 8)]
        self.assertEqual(names, ["held_", "value", "", "Host", "pair_", "told"])


class Judged(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.source = Path(directory.name) / "cases.cpp"
        self.source.write_text(CASES, encoding="utf-8")


class JudgeQuery(Judged):
    def judge(self, run, text=MATCHER):
        return tool.judge_query(tool.read_query("union", text), "clang-query", self.source,
                                tool.PARSE_FLAGS, run)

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

    def test_a_line_of_code_that_says_error_is_no_error(self):
        self.assertEqual(self.judge(answers(
            self.source, 2, before='   12 |     fail("its error: none");\n')), [])

    def test_a_matcher_clang_query_refused_fails(self):
        problems = self.judge(answers(self.source, 2, code=1, before="1:1: Matcher not found\n"))
        self.assertIn("clang-query ended 1", problems[0])

    def test_an_answer_short_of_a_matcher_fails(self):
        self.assertEqual(self.judge(answers(self.source, 2), f"{MATCHER}\n{MATCHER}\n"),
                         ["clang-query answered 1 of 2 matcher(s)"])

    def test_a_run_past_its_time_fails(self):
        def run(argv, seconds):
            raise subprocess.TimeoutExpired(argv, seconds)
        self.assertEqual(self.judge(run), [f"clang-query took more than {tool.READER_TIMEOUT_S} s"])

    def test_a_finding_whose_declaration_holds_the_text_is_none(self):
        self.source.write_text("int &a() &;\nint &b();  // finds\n", encoding="utf-8")
        self.assertEqual(self.judge(answers(self.source, 1, 2),
                                    f"unless-text \\)\\s*&\n{MATCHER}\n"), [])

    def test_a_name_is_hidden_by_one_of_its_own_outer_class_alone(self):
        self.source.write_text("struct A {\nint same;  // finds\nint other;\nint same;\n};\n"
                               "struct B {\nint other;\n};\n", encoding="utf-8")

        def match(line, name, outer):
            return (f"Match #1:\n\n{bound(self.source, line, name)}"
                    f"{bound(self.source, outer, 'outer')}\n")
        printed = (match(2, "finding", 1) + match(3, "finding", 1) + summary(2)
                   + match(4, "named", 1) + match(7, "named", 6) + summary(2))
        self.assertEqual(self.judge(lambda argv, seconds: (0, printed), f"{OUTER}\n{NAMED}\n"), [])

    def test_cases_that_mark_nothing_or_everything_show_nothing(self):
        self.source.write_text("union Either {};\n", encoding="utf-8")
        self.assertEqual(self.judge(answers(self.source, 1)),
                         ["no line of its cases is marked `// finds`"])
        self.source.write_text("union Either {};  // finds\n", encoding="utf-8")
        self.assertIn("every line of its cases is marked", self.judge(answers(self.source, 1))[0])


class SeveralQueriesInOneRun(Judged):
    def test_each_query_is_answered_with_what_its_own_matchers_bound(self):
        queries = [tool.read_query("union", f"{MATCHER}\n{MATCHER}\n"),
                   tool.read_query("pair", MATCHER)]
        asked = []

        def run(argv, seconds):
            asked.append(argv)
            return 0, (f"Match #1:\n\n{bound(self.source, 2)}\n" + summary(1) + summary(0)
                       + f"Match #1:\n\n{bound(self.source, 3)}\n" + summary(1))
        answered, problems = tool.ask(queries, "clang-query", self.source, (), run, "inScope()", 7)
        self.assertEqual(problems, [])
        lines = [{place.line for place in tool.findings_of(query, bound_, lambda path: ["x"] * 5)}
                 for query, bound_ in zip(queries, answered)]
        self.assertEqual(lines, [{2}, {3}])
        self.assertIn(MATCHER.replace("isExpansionInMainFile()", "inScope()"), asked[0])


class JudgeCheck(Judged):
    CHECK = classes.Check("bugprone-branch-clone", "^repeated")

    def judge(self, output, code=0):
        self.asked = None

        def run(argv, seconds):
            self.asked = argv
            return code, output
        return tool.judge_check(self.CHECK, "clang-tidy", self.source, tool.PARSE_FLAGS, run)

    def warning(self, line, text="repeated branch", name="bugprone-branch-clone"):
        return f"{self.source}:{line}:1: warning: {text} [{name}]\n    2 | text\n"

    def test_a_check_is_asked_alone_and_with_the_options_of_the_table(self):
        self.assertEqual(self.judge(self.warning(2)), [])
        config = json.loads(next(part for part in self.asked if part.startswith("--config="))[9:])
        self.assertEqual(config["Checks"], "-*,bugprone-branch-clone")
        self.assertEqual(config["CheckOptions"], dict(classes.CHECK_OPTIONS))

    def test_the_first_finding_after_the_count_of_warnings_is_told_by_its_file(self):
        found = tool.diagnostics_in("6942 warnings generated.\n" + self.warning(2))
        self.assertEqual([one.place.path for one in found], [str(self.source)])
        self.assertEqual(self.judge("6942 warnings generated.\n" + self.warning(2)), [])

    def test_a_message_the_class_does_not_ask_for_is_no_finding(self):
        self.assertEqual(self.judge(self.warning(2) + self.warning(3, "switch has 2 branches")), [])

    def test_a_check_no_clang_tidy_knows_finds_nothing_and_fails(self):
        self.assertEqual(self.judge(""),
                         ["line 2 is marked and not found: union Either {  // finds"])

    def test_a_file_that_did_not_parse_fails_though_the_findings_agree(self):
        output = self.warning(2) + f"{self.source}:1:1: error: no type [clang-diagnostic-error]\n"
        self.assertIn("clang-tidy did not read the file whole", self.judge(output, code=1)[0])


class TheReadersOfTheTree(unittest.TestCase):
    def test_every_query_of_the_tree_is_read_and_has_its_cases(self):
        names = [query.name for query in tool.read_queries()]
        self.assertEqual(names, sorted(classes.QUERY_CLASSES))
        for name in names:
            with self.subTest(name):
                self.assertTrue((tool.QUERIES / name / "query").read_text(encoding="utf-8")
                                .startswith("# "), "a query says first what it holds")
                self.assertIn("// finds", (tool.QUERIES / name / "cases.cpp")
                              .read_text(encoding="utf-8"))

    def test_every_check_of_the_table_has_its_cases_and_no_other_has(self):
        self.assertEqual(tool.unpaired(tool.CHECKS, (check.name for check in classes.checks()),
                                       "check"), [])

    def test_a_reader_without_its_table_or_its_cases_is_named(self):
        with tempfile.TemporaryDirectory() as kept:
            (Path(kept) / "old").mkdir()
            self.assertEqual(tool.unpaired(Path(kept), ["new"], "check"),
                             [("old", ["the class table asks for no such check"]),
                              ("new", ["the check the class table asks for has no cases"])])


if __name__ == "__main__":
    unittest.main()
