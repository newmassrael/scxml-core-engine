#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The record of every upstream source an SCE build reads, for Python.

The record is third_party/dependencies.json (docs/adr/0176, D2), read here
as data. A tree's path is asked of cmake/SCEThirdParty.cmake in script mode,
the one implementation of fetching: it populates the store from the record
and answers where the tree is, so this reader spells no version, URL, hash
or store layout of its own. The store, and whether it may download, are the
module's settings (SCE_THIRD_PARTY_STORE, SCE_THIRD_PARTY_OFFLINE), which
pass through the environment.

Subcommands:
  tree NAME       the path of NAME's tree, populated if the store lacks it
  licenses NAME   the paths of NAME's licence files in that tree, one per line
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

#: The record, and the module that fetches what it names, relative to ROOT.
RECORD = "third_party/dependencies.json"
MODULE = "cmake/SCEThirdParty.cmake"


def entries(text: str | None = None) -> dict[str, dict]:
    """The record's dependencies by name: of `text`, the record as a
    snapshot of the tree holds it, or else of the working tree's."""
    if text is None:
        text = (ROOT / RECORD).read_text(encoding="utf-8")
    return {entry["name"]: entry for entry in json.loads(text)["dependencies"]}


def entry(name: str, text: str | None = None) -> dict:
    """The record's entry of `name`; an error naming it where it has none."""
    found = entries(text).get(name)
    if found is None:
        raise SystemExit(f"sce_third_party: {RECORD} names no dependency '{name}'")
    return found


def tree(name: str) -> Path:
    """The tree of `name`: the store's for a fetched dependency, populated
    if the store lacks it, and the committed directory for a committed one.
    The module's own error (an offline miss, a hash that does not match)
    reaches standard error as it wrote it."""
    result = subprocess.run(
        ["cmake", f"-DSCE_THIRD_PARTY={name}", "-P", str(ROOT / MODULE)],
        stdout=subprocess.PIPE,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"sce_third_party: {MODULE} could not populate {name}")
    for line in result.stdout.splitlines():
        got, tab, path = line.partition("\t")
        if tab and got == name:
            return Path(path)
    raise SystemExit(f"sce_third_party: {MODULE} printed no tree for {name}")


def licenses(name: str) -> list[Path]:
    """The paths of `name`'s licence files, as the record lists them, in
    its tree."""
    files = entry(name)["licenses"]
    if not files:
        return []
    base = tree(name)
    return [base / file for file in files]


def main() -> int:
    # Read by bash, which takes a CR as part of a path.
    sys.stdout.reconfigure(newline="\n")
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    for command in ("tree", "licenses"):
        sub.add_parser(command).add_argument("name")
    args = parser.parse_args()
    if args.command == "tree":
        print(tree(args.name))
    elif args.command == "licenses":
        for path in licenses(args.name):
            print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
