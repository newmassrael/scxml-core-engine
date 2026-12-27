#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""Hold each design ledger to the sections of the document it is made from.

The markdown-carrier ledgers (mesh / wire / synth / bytesguard) take their
sections from a tracked document: a converter reads its headings, and
`mnemosyne-cli import-sections` enters them into the ledger's store. The store is
all that Mnemosyne's own validators read, so a heading added, removed, renumbered
or reworded in the document leaves every one of them green while the two tell
different stories. Two such drifts were found by hand: `mesh-8.3` kept a date its
heading had long dropped, and the five sections of a new chapter were cited by
nothing the citation gate could resolve until somebody entered them.

    python3 tools/mnemosyne-adoption/ledger_source_lockstep.py

ends 1 where a ledger and its document disagree, and names what differs and the
command that carries it over (`apply_source_headings.py`). It is what the gate
`ledger-source-lockstep` runs, at a commit, a submission and a landing, so it
reads files alone and starts no program: the repair, which runs the CLI, stands
in a file of its own.

`WORKSPACES` and `CARRIED_FIELDS` are here and nowhere else. The repair imports
them: a check and a repair with a table each would drift into watching a field
nobody can carry, or carrying one nobody watches.

The scxml and tosa ledgers are not here. Their sections come from vendored
specifications, which check_spec_drift.py and the ledgers' own content check hold.
"""

import json
import sys
from pathlib import Path
from typing import Callable, NamedTuple

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))

import bytesguard_rfc_to_manifest  # noqa: E402
import sce_mesh_md_to_manifest  # noqa: E402
import sce_wire_rfc_to_manifest  # noqa: E402
import synth_rfc_to_manifest  # noqa: E402

# The fields a converter derives from the document, each with the CLI command
# that sets it in a store. A field the converter emits is a field the document
# owns, so this is also what "in lockstep" means.
CARRIED_FIELDS = {
    "title": "set-section-title",
    "parent_doc": "set-section-parent-doc",
    "parent_section": "set-section-parent-section",
}


class Workspace(NamedTuple):
    """A ledger and the document its sections are of, by paths from the root."""

    directory: str
    document: str
    convert: Callable[[str, str], list]
    parent_doc: str

    @property
    def store(self):
        return f"{self.directory}/.atomic/workspace.atomic.json"


WORKSPACES = [
    Workspace(
        "docs/sce-ledger/mesh",
        "SCE_MESH.md",
        sce_mesh_md_to_manifest.convert,
        "mesh",
    ),
    Workspace(
        "docs/sce-ledger/wire",
        "docs/sce-ledger/wire/rfc-sce-diagnostic-wire-unification.md",
        sce_wire_rfc_to_manifest.convert,
        "wire",
    ),
    Workspace(
        "docs/spec/synth",
        "docs/spec/synth/rfc-sce-protocol-synthesis.md",
        synth_rfc_to_manifest.convert,
        "synth",
    ),
    Workspace(
        "docs/sce-ledger/bytesguard",
        "docs/sce-ledger/bytesguard/rfc-eventschema-bytes-guard.md",
        bytesguard_rfc_to_manifest.convert,
        "bytesguard",
    ),
]


class Differences(NamedTuple):
    """Where a ledger and its document disagree."""

    # The converter's entries of the sections the store lacks, in the order of the
    # document, in which a section stands before those inside it.
    new: list
    # The ids the store holds and the document has no heading for.
    gone: list
    # `(id, field, what the document says, what the store holds)`.
    changed: list

    def __bool__(self):
        return bool(self.new or self.gone or self.changed)


def reads():
    """What a run reads of the tree beside its own modules. The gate is keyed on
    these (`reads_declared_by` in its entry), so a ledger added to `WORKSPACES` is
    in its key."""
    return [path for workspace in WORKSPACES
            for path in (workspace.document, workspace.store)]


def differences(workspace, root=REPO_ROOT):
    """What `workspace` holds and what its document says, compared."""
    document = (root / workspace.document).read_text(encoding="utf-8")
    said = {entry["section_id"]: entry
            for entry in workspace.convert(document, workspace.parent_doc)}
    held = json.loads((root / workspace.store).read_text(encoding="utf-8"))["sections"]
    return Differences(
        new=[entry for sid, entry in said.items() if sid not in held],
        gone=sorted(set(held) - set(said)),
        changed=[(sid, field, entry.get(field), held[sid].get(field))
                 for sid, entry in said.items() if sid in held
                 for field in CARRIED_FIELDS
                 if entry.get(field) != held[sid].get(field)],
    )


PINNED_CLI = (
    "<cli> is the pinned mnemosyne-cli, which scripts/install_mnemosyne_cli.sh puts at\n"
    "~/.local/share/mnemosyne-rev/<revision>/bin/mnemosyne-cli: <revision> is the first\n"
    "eight digits of MNEMOSYNE_REV in .github/workflows/spec-citations.yml.")


def report(workspace, found):
    """The lines that say what of `workspace` differs, and what to run."""
    lines = [f"{workspace.directory}: its store and {workspace.document} disagree"]
    lines += [f"  the store lacks {entry['section_id']}, {entry['title']!r}"
              for entry in found.new]
    lines += [f"  {sid}.{field}: the document says {said!r}, the store {held!r}"
              for sid, field, said, held in found.changed]
    lines += [f"  the document has no heading for {sid}, which the store holds"
              for sid in found.gone]
    if found.new or found.changed:
        lines += [
            "  Carry the document into the store, from the root of the tree, and commit",
            "  the store with the document:",
            "    python3 tools/mnemosyne-adoption/apply_source_headings.py --apply --cli <cli>",
            "  It imports the new sections, in a manifest of them alone (`import-sections`",
            "  refuses one that also names a section the store has bindings of), and sets",
            "  each field that changed.",
        ]
    if found.gone:
        lines += [
            "  No command carries a removal, since code may cite the section. Move what",
            "  `git grep -n '§<id>'` finds to the section that says it now, and then, in",
            f"  {workspace.directory}:",
            "    <cli> remove-section --section '§<id>' --reason '<why>'",
        ]
    return lines


def main(root=REPO_ROOT, workspaces=None):
    workspaces = WORKSPACES if workspaces is None else workspaces
    disagree = False
    for workspace in workspaces:
        found = differences(workspace, root)
        if found:
            disagree = True
            print("\n".join(report(workspace, found)) + "\n")
    if disagree:
        print(PINNED_CLI)
        return 1
    print(f"every ledger holds the sections of its document ({len(workspaces)} compared)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
