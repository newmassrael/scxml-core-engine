# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Cases for ``corpus.py``: what it reads of the corpus, and how it judges it.

Every program it starts is answered here by a stand-in that prints what the
program does, over a tree of three headers, so no case needs a C++ tool.

Run with ``python3 -m unittest discover -s tools/cpp-rule-set/tests``.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import corpus as tool  # noqa: E402  (the path above is what finds it)
import cpp_rule_set as readers  # noqa: E402
import rule_set_classes as classes  # noqa: E402

GUARDED = "#ifndef {0}\n#define {0}\nint {1};\n#endif  // {0}\n"
ENGINE = "sce/include/core/Engine.h"
# A machine with an action of its document, whose statement is line 5.
ACTION = """#ifndef SCE_ONE_H
#define SCE_ONE_H
inline unsigned one(int given) {
#line 12 "one.scxml"
    return given;
}
#endif  // SCE_ONE_H
"""
ACTION_LINE = 5


def told_by_a_compiler(path, line):
    """Where every C and C++ program says that `line` of `path` is: at the place
    the last line directive above it names, if there is one."""
    name, number = str(path), 0
    for text in Path(path).read_text(encoding="utf-8").splitlines()[:line]:
        directive = re.match(r'#line (\d+) "(.*)"', text)
        name, number = ((directive[2], int(directive[1]) - 1) if directive
                        else (name, number + 1))
    return f"{name}:{number}"


class OverATree(unittest.TestCase):
    """A machine, its saved unit and the engine header both include."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve() / "root"
        self.build = Path(directory.name).resolve() / "build"
        self.generated = self.build / tool.CORPUS
        self.machine = self.write(self.generated / "one_sm.h", "SCE_ONE_H", "one")
        self.saved = self.write(self.generated / "one_sm_saved.h", "SCE_ONE_SAVED_H", "saved")
        self.engine = self.write(self.root / ENGINE, "SCE_CPP_CORE_ENGINE_H", "engine")
        self.tree = tool.Tree(self.root, self.generated)
        tool.lines_of_file.cache_clear()

    def write(self, path, guard, name):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(GUARDED.format(guard, name), encoding="utf-8")
        return path


class Told(OverATree):
    def test_a_file_is_told_by_its_path_below_what_holds_it(self):
        self.assertEqual(self.tree.told(str(self.machine)), "generated/one_sm.h")
        self.assertEqual(self.tree.told(f"{self.root}/sce/include/common/../core/Engine.h"), ENGINE)

    def test_a_file_the_rule_set_does_not_hold_is_told_by_nothing(self):
        for path in ("/usr/include/stdio.h", f"{self.root}/backends/c/forge-runtime/include/sce_link.h",
                     f"{self.build}/tests/generated_elsewhere/a.h"):
            with self.subTest(path):
                self.assertIsNone(self.tree.told(path))


class Included(unittest.TestCase):
    def test_a_rule_of_prerequisites_is_its_files(self):
        self.assertEqual(tool.prerequisites_in("one.o: /a/one.cpp \\\n  /a/b\\ c.h \\\n  /d.h\n"),
                         ["/a/one.cpp", "/a/b c.h", "/d.h"])

    def test_the_widest_files_are_those_no_other_includes(self):
        self.assertEqual(tool.widest({"a": {"a", "b"}, "b": {"b"}, "c": {"c", "b"}}), ["a", "c"])


class Compiled(OverATree):
    def compiled(self, output, code=0):
        return tool.compiled(["g++-9"], Path("unit.cpp"), self.tree, lambda argv, s: (code, output))

    def test_a_warning_is_a_finding_of_its_class(self):
        reading = self.compiled(f"{self.engine}:3:5: warning: may change the sign "
                                "[-Wsign-conversion]\n")
        self.assertEqual(reading.problems, [])
        self.assertEqual(list(reading.found), [(ENGINE, "implicit-conversion")])
        self.assertEqual(list(reading.found[ENGINE, "implicit-conversion"]), ["3"])

    def test_a_warning_of_no_class_and_an_error_are_refused(self):
        reading = self.compiled(f"{self.engine}:3:5: warning: \"X\" is not defined [-Wundef]\n"
                                f"{self.engine}:4:5: error: expected ';'\n", code=1)
        self.assertEqual(reading.found, {})
        self.assertEqual(reading.problems, [
            f"{ENGINE}:3: g++-9: warning: \"X\" is not defined [-Wundef], which no class holds",
            f"{ENGINE}:4: g++-9: error: expected ';'"])

    def test_a_warning_of_a_header_the_rule_set_does_not_hold_is_none_of_its(self):
        elsewhere = self.write(self.root / "backends/c/forge-runtime/include/sce_link.h", "SCE_LINK_H",
                               "link")
        reading = self.compiled(f"{elsewhere}:3:5: warning: may change the sign "
                                "[-Wsign-conversion]\n")
        self.assertEqual((reading.found, reading.problems), ({}, []))

    def test_a_warning_at_a_file_that_is_not_there_is_not_dropped(self):
        said = "one.scxml:12:5: warning: may change the sign [-Wsign-conversion]\n"
        self.assertEqual(self.compiled(said).problems, [
            "one.scxml:12: g++-9: may change the sign [-Wsign-conversion], told at a file that is "
            "not there"])

    def test_a_compiler_that_ends_without_saying_why_is_told(self):
        self.assertIn("g++-9 ended 4: killed", self.compiled("killed\n", code=4).problems[0])

    def test_a_compiler_that_hangs_is_told(self):
        def run(argv, seconds):
            raise subprocess.TimeoutExpired(argv, seconds)
        reading = tool.compiled(["g++-9"], Path("unit.cpp"), self.tree, run)
        self.assertIn("it took more than", reading.problems[0])


class DefinedOnce(OverATree):
    def test_a_second_definition_is_a_finding_and_another_error_is_not(self):
        output = (f"{self.saved}:3:5: error: redefinition of 'one'\n"
                  f"{self.saved}:4:1: error: unknown type name 'two'\n")
        reading = tool.defined_once(["clang++-19"], Path("all.cpp"), self.tree,
                                    lambda argv, seconds: (1, output))
        self.assertEqual(list(reading.found),
                         [("generated/one_sm_saved.h", "duplicate-definition")])
        self.assertEqual(reading.problems, ["the unit of every generated file: "
                                            "generated/one_sm_saved.h:4: unknown type name 'two'"])


class ReadCorpus(OverATree):
    """The whole reading, each program answered by its name."""

    def setUp(self):
        super().setUp()
        # The files a program is handed stand for those the generator wrote.
        self.copied = self.build / "units" / tool.COPY
        # The line of the machine each program finds something on, in turn.
        self.action_line = None

    def in_the_action(self, argv):
        """What the program `argv` says of the action of the machine."""
        at = told_by_a_compiler(self.copied / "one_sm.h", self.action_line)
        if argv[0] == "clang-tidy-19":
            return f"{at}:5: warning: narrowing [cppcoreguidelines-narrowing-conversions]\n"
        return f"{at}:12: warning: may change the sign [-Wsign-conversion]\n"

    def run_program(self, argv, seconds):
        self.asked.append(argv)
        source = Path(next(part for part in argv if part.endswith(".cpp")))
        included = source.read_text(encoding="utf-8")
        if "-M" in argv:
            reached = ([self.copied / self.machine.name, self.engine]
                       + ([self.copied / self.saved.name] if "saved" in included else []))
            return 0, f"unit.o: {source} " + " ".join(map(str, reached)) + " /usr/include/a.h\n"
        if self.action_line is not None and argv[0] != "clang-query-19":
            return 0, self.in_the_action(argv) if "-w" not in argv else ""
        if argv[0] == "clang-tidy-19":
            return 0, (f"{self.engine}:3:1: warning: do not declare C-style arrays "
                       "[cppcoreguidelines-avoid-c-arrays]\n"
                       f"{self.engine}:3:1: warning: macro 'A' used to declare a constant "
                       "[cppcoreguidelines-macro-usage]\n")
        if argv[0] == "clang-query-19":
            asked = [part for part in argv if part.startswith("match ")]
            self.assertTrue(all("isExpansionInMainFile" not in part for part in asked))
            at = next(number for number, part in enumerate(asked) if "isStaticLocal" in part)
            place = told_by_a_compiler(self.copied / "one_sm.h", self.action_line or 3)
            return 0, "".join(
                f'Match #1:\n\n{place}:1: note: "finding" binds here\n\n1 match.\n'
                if number == at else "0 matches.\n" for number in range(len(asked)))
        return 0, ""

    def read(self):
        self.asked = []
        outputs = self.build / "outputs.txt"
        outputs.write_text("tests/generated/one_sm.h\ntests/generated/one_sm_saved.h\n"
                           "tests/generated/one.d\ntests/elsewhere/two_sm.h\n", encoding="utf-8")
        return tool.read_corpus(argparse.Namespace(
            root=self.root, build_dir=self.build, outputs=outputs, work=self.build / "units",
            clang="clang++-19 -stdlib=libc++", compiler=["g++-9"], clang_tidy="clang-tidy-19",
            clang_query="clang-query-19", jobs=2), self.run_program)

    def test_the_corpus_is_what_the_graph_generates_and_the_headers_it_reaches(self):
        # A header an earlier run left behind, which the graph no longer names.
        self.write(self.generated / "gone_sm.h", "SCE_GONE_H", "gone")
        whole, generated, headers = self.read()
        self.assertEqual(generated, ["generated/one_sm.h", "generated/one_sm_saved.h"])
        self.assertEqual(headers, [ENGINE])
        self.assertEqual(whole.problems, [])

    def test_every_file_is_compiled_by_each_compiler_and_the_widest_are_read(self):
        self.read()
        compiled = [argv for argv in self.asked if "-Wall" in argv]
        self.assertEqual(sorted(argv[0] for argv in compiled), ["clang++-19"] * 3 + ["g++-9"] * 3)
        for program in ("clang-tidy-19", "clang-query-19"):
            units = [part for argv in self.asked if argv[0] == program
                     for part in argv if part.endswith(".cpp")]
            self.assertEqual([Path(unit).stem for unit in units], ["generated_one_sm_saved_h"])

    def test_each_reader_finds_what_its_class_asks_for(self):
        whole, _, _ = self.read()
        self.assertEqual(sorted(whole.found),
                         [("generated/one_sm.h", "static-local"), (ENGINE, "c-array")])

    def test_what_an_action_holds_is_found_at_its_line_of_the_generated_file(self):
        # A line directive names the document above an action, and each program
        # tells what it finds there by the document, which no baseline holds.
        self.machine.write_text(ACTION, encoding="utf-8")
        self.assertEqual(told_by_a_compiler(self.machine, ACTION_LINE), "one.scxml:12")
        self.action_line = ACTION_LINE
        whole, _, _ = self.read()
        self.assertEqual(whole.problems, [])
        self.assertEqual(
            {key: list(places) for key, places in whole.found.items()},
            {("generated/one_sm.h", name): [str(ACTION_LINE)]
             for name in ("implicit-conversion", "static-local")})
        self.assertEqual(whole.found["generated/one_sm.h", "static-local"][str(ACTION_LINE)],
                         "return given;")
        self.assertEqual(self.machine.read_text(encoding="utf-8"), ACTION)

    def test_the_text_of_a_generated_file_is_read_and_no_baseline_holds_it(self):
        self.machine.write_text("#pragma once\n\nint one;\n", encoding="utf-8")
        whole, _, _ = self.read()
        self.assertEqual(sorted({problem.split(": ")[1] for problem in whole.problems}),
                         ["no-include-guard", "pragma"])


class Allocations(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        scenarios = self.root / tool.SCENARIOS
        scenarios.mkdir(parents=True)
        for name, machine in (("counts", "static_counter"), ("waits", "static_map"),
                              ("shares", "sce:std/shared/record_list")):
            (scenarios / f"{name}.json").write_text(json.dumps({"machine": machine}),
                                                    encoding="utf-8")

    def test_the_scenarios_of_the_corpus_are_those_of_its_machines(self):
        self.assertEqual(tool.scenarios_of(self.root, [
            "generated/static_counter_sm.h", "generated/record_list_sm.h"]), ["counts", "shares"])

    def test_a_step_that_allocates_is_a_finding_of_its_scenario(self):
        counts = tool.allocations_in("counts\tstart\t0\ncounts\t0\t3\ncounts\t1\t0\n")
        reading = tool.allocated(counts, ["counts"])
        self.assertEqual(reading.problems, [])
        self.assertEqual(reading.found, {
            (f"{tool.SCENARIOS}counts.json", "dynamic-allocation"): {"0": "3 allocation(s)"}})

    def test_a_scenario_that_was_not_counted_is_refused(self):
        self.assertIn("counts.json: its machine is generated, and no count",
                      tool.allocated({}, ["counts"]).problems[0])
        self.assertEqual(tool.allocated({}, []).problems,
                         ["no scenario's machine is among the generated files"])

    def test_a_line_the_replay_does_not_write_is_refused(self):
        for report, says in (("counts\t0\n", "is no scenario, step and count"),
                             ("counts\t0\tmany\n", "is no scenario, step and count"),
                             ("counts\t0\t1\ncounts\t0\t1\n", "counts step 0 of counts again")):
            with self.subTest(report), self.assertRaisesRegex(ValueError, says):
                tool.allocations_in(report)


class Judged(unittest.TestCase):
    FOUND = {(ENGINE, "static-local"): {"12": "static int a;", "7": "static int b;"}}

    def test_a_finding_is_a_line_and_is_held_both_ways(self):
        whole = tool.Reading(dict(self.FOUND))
        self.assertEqual(tool.judged(whole, {(ENGINE, "static-local"): 2}), [])
        self.assertEqual(tool.judged(whole, {(ENGINE, "static-local"): 1}), [
            f"{ENGINE}: static-local: 2 found and 1 owed",
            f"  {ENGINE}:7: static int b;", f"  {ENGINE}:12: static int a;"])
        self.assertIn("2 found and 3 owed", tool.judged(whole, {(ENGINE, "static-local"): 3})[0])

    def test_a_line_of_the_text_gate_is_not_this_gates(self):
        self.assertEqual(tool.judged(tool.Reading(), {(ENGINE, "pragma"): 1}), [])

    def test_what_was_not_read_is_wrong_whatever_was_found(self):
        self.assertEqual(tool.judged(tool.Reading({}, ["one"]), {}), ["one"])

    def told(self, argv, verdict):
        """What the tool says on stderr, which ends with `verdict`."""
        with contextlib.redirect_stderr(io.StringIO()) as said:
            self.assertEqual(tool.main(argv), verdict)
        return said.getvalue()

    def test_the_baseline_is_written_from_a_run_beside_the_text_gates_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            kept = Path(directory)
            baseline = kept / "baseline.tsv"
            baseline.write_text(classes.render_baseline(
                {("a.h", "pragma"): 1, ("a.h", "union"): 4}), encoding="utf-8")
            scenario = kept / tool.SCENARIOS / "counts.json"
            scenario.parent.mkdir(parents=True)
            scenario.write_text('{"machine": "static_counter"}', encoding="utf-8")
            (kept / "counted.tsv").write_text("counts\tstart\t2\n", encoding="utf-8")
            (kept / "found.json").write_text(json.dumps({
                "generated": ["generated/static_counter_sm.h"], "headers": [], "problems": [],
                "found": [[*key, places] for key, places in self.FOUND.items()]}),
                encoding="utf-8")
            argv = ["--root", str(kept), "judge", "--found", str(kept / "found.json"),
                    "--allocations", str(kept / "counted.tsv")]
            with mock.patch.object(classes, "BASELINE", baseline), \
                    mock.patch.object(classes, "read_baseline",
                                      lambda: classes.parse_baseline(
                                          baseline.read_text(encoding="utf-8"))), \
                    contextlib.redirect_stdout(io.StringIO()):
                # The lines are of classes the corpus gate holds, so it compares.
                self.assertNotIn("NOT COMPARED", self.told(argv, 1))
                # With none it fails, says that nothing was compared, and makes
                # the baseline that is owed, which changes no file of the tree.
                baseline.write_text(classes.render_baseline({("a.h", "pragma"): 1}),
                                    encoding="utf-8")
                made = kept / "made.tsv"
                self.assertIn("NOT COMPARED", self.told([*argv, "--made", str(made)], 1))
                self.assertNotEqual(made.read_text(encoding="utf-8"),
                                    baseline.read_text(encoding="utf-8"))
                self.assertEqual(self.told([*argv, "--write-baseline"], 0), "")
                self.assertEqual(made.read_text(encoding="utf-8"),
                                 baseline.read_text(encoding="utf-8"))
                self.assertEqual(self.told(argv, 0), "")
            self.assertEqual(classes.parse_baseline(baseline.read_text(encoding="utf-8")), {
                ("a.h", "pragma"): 1, (ENGINE, "static-local"): 2,
                (f"{tool.SCENARIOS}counts.json", "dynamic-allocation"): 1})


class TheCompilersAndTheReadersAgree(unittest.TestCase):
    def test_the_corpus_is_parsed_with_the_standard_the_cases_are(self):
        self.assertIn(tool.STANDARD, readers.PARSE_FLAGS)


if __name__ == "__main__":
    unittest.main()
