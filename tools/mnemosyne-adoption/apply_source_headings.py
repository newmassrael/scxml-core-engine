#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""Carry a markdown-carrier ledger's source document into its atomic store.

The markdown-carrier workspaces (mesh / wire / synth / bytesguard) derive their
sections from a tracked document. `ledger_source_lockstep.py` says where a store
and its document disagree; this is the repair of what it finds.

    python3 tools/mnemosyne-adoption/apply_source_headings.py            # report
    python3 tools/mnemosyne-adoption/apply_source_headings.py --apply --cli <cli>

Two commands of the CLI are needed, and neither does the other's half:

  * `import-sections` creates. It takes a manifest whole or not at all, and
    refuses one that names an existing section "with DIVERGENT content". Every
    section a binding was added to diverges from what a converter writes, so the
    converter's whole manifest is refused for a ledger in use. What is imported
    here is a manifest of the sections the store lacks and of no other.
  * `set-section-<field>` changes one field of a section that is there.

A section the document no longer has is reported and left: code may cite it, and
moving those cites is a decision. After `--apply` the stores are read again, and
the exit status is of what they hold then.
"""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import ledger_source_lockstep as lockstep  # noqa: E402


def run_cli(cli, arguments, directory):
    command = [cli, *arguments]
    out = subprocess.run(command, cwd=directory, capture_output=True, text=True)
    if out.returncode != 0:
        raise SystemExit(
            f"{directory}: {' '.join(command)} failed:\n{out.stderr or out.stdout}"
        )


def import_new(directory, entries, cli):
    """Create the sections `entries` in the store of the workspace `directory`."""
    with tempfile.TemporaryDirectory() as scratch:
        manifest = Path(scratch) / "new-sections.json"
        manifest.write_text(json.dumps(entries, ensure_ascii=False), encoding="utf-8")
        run_cli(cli, ["import-sections", "--manifest", str(manifest)], directory)


def carry(directory, sid, field, said, cli):
    """Set one field with its `set-section-<field>` command."""
    arguments = [lockstep.CARRIED_FIELDS[field], "--section", f"§{sid}"]
    if field == "parent_section":
        # A parent is named as a section reference, and "no parent" is its own
        # flag rather than an empty value: a top-level heading has to be
        # expressible.
        arguments += ["--no-parent"] if said is None else ["--parent", f"§{said}"]
    else:
        arguments += [f"--{field.replace('_', '-')}", said]
    run_cli(cli, arguments, directory)


def apply(workspace, found, cli, root):
    """Carry `found` into the store of `workspace`. The new sections go first,
    since one may be the parent another section moved to."""
    directory = root / workspace.directory
    if found.new:
        import_new(directory, found.new, cli)
    for sid, field, said, _ in found.changed:
        carry(directory, sid, field, said, cli)
    print(f"{workspace.directory}: imported {len(found.new)} section(s), "
          f"set {len(found.changed)} field(s)")


def main(argv=None, root=lockstep.REPO_ROOT, workspaces=None):
    workspaces = lockstep.WORKSPACES if workspaces is None else workspaces
    ap = argparse.ArgumentParser(
        description="Carry a design ledger's document into its store.")
    ap.add_argument("--apply", action="store_true", help="carry the differences")
    ap.add_argument(
        "--cli",
        default="mnemosyne-cli",
        help="mnemosyne-cli to invoke (default: PATH). Name the revision-pinned "
        "binary, so that no other revision writes a store than the one that "
        "validates it.",
    )
    args = ap.parse_args(argv)
    if args.apply:
        for workspace in workspaces:
            found = lockstep.differences(workspace, root)
            if found.new or found.changed:
                apply(workspace, found, args.cli, root)
    return lockstep.main(root, workspaces)


if __name__ == "__main__":
    raise SystemExit(main())
