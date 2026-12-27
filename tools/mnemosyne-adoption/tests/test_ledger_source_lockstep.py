#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""
Regression tests for ledger_source_lockstep.py and apply_source_headings.py: the
check that a design ledger holds the sections of its document, and the repair of
what it finds.

The committed ledgers are held by the gate `ledger-source-lockstep`, which runs
the check on them. Here it is run on small trees, where each way to disagree is
one edit of a document:

  * CheckTest      what the check says of a tree in lockstep, and of each kind of
                   difference; that its report names the command of the repair.
  * RepairTest     the repair, given a stand-in for the CLI that refuses what the
                   real one does. One case runs the pinned CLI where it is
                   installed, so the stand-in is not the only witness.
  * TableTest      no design ledger is missing from the table both read.

Run:  python3 -m unittest discover -s tools/mnemosyne-adoption/tests
"""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOL_DIR = HERE.parent
REPO_ROOT = TOOL_DIR.parent.parent
sys.path.insert(0, str(TOOL_DIR))
sys.path.insert(0, str(HERE))

import apply_source_headings as repair  # noqa: E402
import ledger_source_lockstep as lockstep  # noqa: E402
import sce_mesh_md_to_manifest  # noqa: E402
from _mnemosyne_bin import MNEMOSYNE_CLI, skip_reason  # noqa: E402

LEDGER = lockstep.Workspace(
    "ledger", "DESIGN.md", sce_mesh_md_to_manifest.convert, "mesh")

DOCUMENT = """# Design

## 1. First

### 1.1 Inside the First

## 2. Second
"""

# What the repair is asked to run, acting on the store beside it as the CLI does
# where these cases go: an import takes its manifest whole or not at all, and
# refuses one that names a section the store holds with anything more than the
# converter writes.
STAND_IN = '''#!/usr/bin/env python3
import json
import sys
from pathlib import Path

store = Path(".atomic/workspace.atomic.json")
held = json.loads(store.read_text(encoding="utf-8"))
sections = held["sections"]
command, *rest = sys.argv[1:]
if command == "import-sections":
    for entry in json.loads(Path(rest[1]).read_text(encoding="utf-8")):
        made = {k: v for k, v in entry.items() if k != "section_id"}
        made["decision_status"] = "active"
        if sections.setdefault(entry["section_id"], made) != made:
            sys.exit("already exists with DIVERGENT content")
else:
    section = sections[rest[1].removeprefix("\u00a7")]
    field = command.removeprefix("set-section-").replace("-", "_")
    if rest[2] == "--no-parent":
        del section[field]
    else:
        section[field] = rest[3].removeprefix("\u00a7")
store.write_text(json.dumps(held), encoding="utf-8")
'''


class SmallTree(unittest.TestCase):
    """A ledger in lockstep with its document, in a directory of its own."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.store = self.root / LEDGER.store
        self.store.parent.mkdir(parents=True)
        self.document(DOCUMENT)
        sections = {}
        for entry in LEDGER.convert(DOCUMENT, LEDGER.parent_doc):
            section = {k: v for k, v in entry.items() if k != "section_id"}
            sections[entry["section_id"]] = {**section, "decision_status": "active"}
        # A section in use: it holds what no converter writes.
        sections["mesh-1"]["intent"] = "say what comes first"
        self.store.write_text(json.dumps({"sections": sections}), encoding="utf-8")

    def document(self, text):
        (self.root / LEDGER.document).write_text(text, encoding="utf-8")

    def held(self):
        return json.loads(self.store.read_text(encoding="utf-8"))["sections"]

    def said(self, program, *arguments):
        """The exit status of `program` over the tree, and what it printed."""
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            status = program.main(*arguments, root=self.root, workspaces=[LEDGER])
        return status, out.getvalue()


class CheckTest(SmallTree):
    def test_a_ledger_in_lockstep_is_no_finding(self):
        self.assertEqual(
            self.said(lockstep),
            (0, "every ledger holds the sections of its document (1 compared)\n"))

    def test_a_new_heading_is_named_with_the_command_that_enters_it(self):
        self.document(DOCUMENT + "\n### 2.1 Inside the Second\n")
        status, said = self.said(lockstep)
        self.assertEqual(status, 1)
        self.assertIn("the store lacks mesh-2.1, 'Inside the Second'", said)
        self.assertIn("apply_source_headings.py --apply --cli <cli>", said)
        self.assertIn("scripts/install_mnemosyne_cli.sh", said)
        self.assertNotIn("remove-section", said)

    def test_a_reworded_heading_is_named_with_both_wordings(self):
        self.document(DOCUMENT.replace("2. Second", "2. The Second"))
        status, said = self.said(lockstep)
        self.assertEqual(status, 1)
        self.assertIn(
            "mesh-2.title: the document says 'The Second', the store 'Second'", said)
        self.assertIn("apply_source_headings.py --apply --cli <cli>", said)

    def test_a_removed_heading_is_named_with_the_removal_and_no_repair(self):
        self.document(DOCUMENT.replace("## 2. Second", ""))
        status, said = self.said(lockstep)
        self.assertEqual(status, 1)
        self.assertIn("the document has no heading for mesh-2", said)
        self.assertIn("remove-section --section", said)
        self.assertNotIn("--apply", said)

    def test_every_field_the_converter_writes_is_compared(self):
        written = {field for entry in LEDGER.convert(DOCUMENT, LEDGER.parent_doc)
                   for field in entry} - {"section_id"}
        self.assertEqual(written, set(lockstep.CARRIED_FIELDS))
        for field in sorted(written):
            with self.subTest(field=field):
                self.setUp()
                held = json.loads(self.store.read_text(encoding="utf-8"))
                held["sections"]["mesh-1.1"][field] = "another"
                self.store.write_text(json.dumps(held), encoding="utf-8")
                status, said = self.said(lockstep)
                self.assertEqual(status, 1)
                self.assertIn(f"mesh-1.1.{field}: ", said)


class RepairTest(SmallTree):
    # A chapter with a section inside it, and another wording of the section in use.
    EDITED = """# Design

## 1. The First

### 1.1 Inside the First

## 2. Second

## 3. Third

### 3.1 Inside the Third
"""

    def stand_in(self):
        path = self.root / "cli"
        path.write_text(STAND_IN, encoding="utf-8")
        path.chmod(0o755)
        return str(path)

    def carried(self, cli):
        self.document(self.EDITED)
        status, said = self.said(repair, ["--apply", "--cli", cli])
        self.assertEqual(status, 0, said)
        self.assertIn("ledger: imported 2 section(s), set 1 field(s)", said)
        held = self.held()
        self.assertEqual(held["mesh-1"]["title"], "The First")
        self.assertEqual(held["mesh-3.1"]["parent_section"], "mesh-3")
        return held

    def test_what_a_document_gained_and_reworded_is_carried(self):
        held = self.carried(self.stand_in())
        self.assertEqual(held["mesh-1"]["intent"], "say what comes first")

    @unittest.skipUnless(MNEMOSYNE_CLI, skip_reason())
    def test_the_pinned_cli_carries_the_same(self):
        (self.root / LEDGER.directory / "mnemosyne.toml").write_text(
            "[workspace]\n\n[atomic]\n"
            'sidecar_path = ".atomic/workspace.atomic.json"\n',
            encoding="utf-8")
        # The store is made by the CLI itself, whose schema a hand-written one lacks,
        # and the section in use by the command that sets an intent.
        self.store.unlink()
        repair.import_new(
            self.root / LEDGER.directory,
            LEDGER.convert(DOCUMENT, LEDGER.parent_doc), MNEMOSYNE_CLI)
        repair.run_cli(
            MNEMOSYNE_CLI,
            ["set-section-intent", "--section", "\u00a7mesh-1",
             "--intent", "say what comes first"],
            self.root / LEDGER.directory)
        self.carried(MNEMOSYNE_CLI)

    def test_a_parent_that_moved_is_set_and_a_top_level_section_has_none(self):
        held = json.loads(self.store.read_text(encoding="utf-8"))
        held["sections"]["mesh-1.1"]["parent_section"] = "mesh-2"
        held["sections"]["mesh-2"]["parent_section"] = "mesh-1"
        self.store.write_text(json.dumps(held), encoding="utf-8")
        status, said = self.said(repair, ["--apply", "--cli", self.stand_in()])
        self.assertEqual(status, 0, said)
        self.assertEqual(self.held()["mesh-1.1"]["parent_section"], "mesh-1")
        self.assertNotIn("parent_section", self.held()["mesh-2"])

    def test_without_apply_nothing_is_written(self):
        self.document(self.EDITED)
        before = self.store.read_bytes()
        status, said = self.said(repair, ["--cli", self.stand_in()])
        self.assertEqual(status, 1)
        self.assertIn("the store lacks mesh-3, 'Third'", said)
        self.assertEqual(self.store.read_bytes(), before)

    def test_a_removed_heading_is_left_and_the_run_is_no_success(self):
        self.document(DOCUMENT.replace("## 2. Second", ""))
        status, said = self.said(repair, ["--apply", "--cli", self.stand_in()])
        self.assertEqual(status, 1)
        self.assertIn("the document has no heading for mesh-2", said)
        self.assertIn("mesh-2", self.held())

    def test_a_cli_that_wrote_nothing_is_no_success(self):
        self.document(self.EDITED)
        status, said = self.said(repair, ["--apply", "--cli", "true"])
        self.assertEqual(status, 1)
        self.assertIn("the store lacks mesh-3, 'Third'", said)

    def test_a_cli_that_refuses_ends_the_run_with_its_words(self):
        self.document(self.EDITED)
        path = Path(self.stand_in())
        path.write_text("#!/bin/sh\necho no such section >&2\nexit 1\n", encoding="utf-8")
        with self.assertRaisesRegex(SystemExit, "no such section"):
            self.said(repair, ["--apply", "--cli", str(path)])


class TableTest(unittest.TestCase):
    def test_every_ledger_of_a_document_of_this_repository_is_in_the_table(self):
        # A ledger of a specification published elsewhere says where that is, in a
        # table of its configuration; every other one is made from a document here.
        ours = {
            config.parent.relative_to(REPO_ROOT).as_posix()
            for config in REPO_ROOT.glob("docs/*/*/mnemosyne.toml")
            if "[workspace.spec_source]"
            not in config.read_text(encoding="utf-8").splitlines()
        }
        self.assertEqual(ours, {w.directory for w in lockstep.WORKSPACES})

    def test_what_a_run_reads_is_there(self):
        self.assertEqual(len(lockstep.reads()), 2 * len(lockstep.WORKSPACES))
        for path in lockstep.reads():
            self.assertTrue((REPO_ROOT / path).is_file(), path)


if __name__ == "__main__":
    unittest.main()
