#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Hold the consumer migration record to its shape and name the entries a change adds.

A landing a consumer follows adds an entry, one file of `docs/migration/`
(docs/adr/0078, section 1): one file each, so that no two commits that add an
entry write the same file. `docs/migration/README.md` says what an entry holds.

The change is read from where it left its base, so a landing that is several
commits is judged whole. A staged change adds no section its HEAD holds already:
where `origin/main` stands behind HEAD's own history (a clone fetches its commits
by another name, as a landing queue's does), what landed since is no change of
the commit being made. Refused are:

- an entry that is not of the form: one title, `# `, on its first line, then the
  parts `## Who it concerns` and `## What to do`, in this order and each with
  text under it. The title says what lands and text under it may say more;
- an entry whose file is not named by its title (`path_of`): a name says what is
  in the file, and two commits meet in one only where they give one title;
- an entry that landed and is gone, since other records link to it. Its text may
  be corrected (docs/adr/0078, section 4), which adds no entry;
- a section added to `docs/SCE_CODEC_CONSUMER_MIGRATION.md`, which held every
  entry before the directory did, or one that is gone or titled anew, since its
  title is the anchor other records link to. Its text may be corrected too.

What is left is printed: the path of each entry the change adds, one a line,
which `consumer-guide-gate.sh` asks for where a consumer meets the change.

Usage: migration_entry.py <base>..<head> | --staged
"""

import re
import subprocess
import sys
from typing import NamedTuple, Optional

ENTRIES = "docs/migration"
README = f"{ENTRIES}/README.md"
CLOSED = "docs/SCE_CODEC_CONSUMER_MIGRATION.md"
PARTS = ("Who it concerns", "What to do")

FENCE = re.compile(r" {0,3}(`{3,}|~{3,})")


class Heading(NamedTuple):
    level: int
    title: str
    line: str
    # Everything from the line under the heading to the next heading.
    body: str


def headings(text: str) -> list[Heading]:
    """The `# ` and `## ` headings of `text`. A line of a code block is none."""
    found: list[list] = []
    fence = ""
    for line in text.splitlines(keepends=True):
        mark = FENCE.match(line)
        if fence:
            if mark and mark[1].startswith(fence) and not line.strip(" \n" + fence[0]):
                fence = ""
        elif mark:
            fence = mark[1]
        elif line.startswith(("# ", "## ")):
            marks, title = line.split(" ", 1)
            found.append([len(marks), title.strip(), line, []])
            continue
        if found:
            found[-1][3].append(line)
    return [Heading(level, title, line, "".join(body)) for level, title, line, body in found]


def path_of(title: str) -> str:
    """The file of the entry titled `title`, named as the files of `docs/adr` are."""
    words = re.sub(r"[^a-z0-9]+", "-", title.lower().replace("c++", "cpp").replace("'", ""))
    return f"{ENTRIES}/{words.strip('-')}.md"


def defects(path: str, text: str) -> list[str]:
    """What keeps `text` from being the entry of `path`."""
    found = []
    titles = [h.title for h in headings(text) if h.level == 1]
    parts = [h for h in headings(text) if h.level == 2]
    if len(titles) != 1 or not text.startswith("# "):
        found.append("its first line is not its one title, `# <what lands>`")
    elif path != path_of(titles[0]):
        found.append(f"its title names the file {path_of(titles[0])}")
    if tuple(h.title for h in parts) != PARTS:
        found.append("its parts are not " + " and ".join(f"`## {p}`" for p in PARTS))
    found.extend(f"nothing is written under `## {h.title}`" for h in parts if not h.body.strip())
    return found


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, encoding="utf-8"
    ).stdout


def answer(*args: str) -> Optional[str]:
    """What git answers, or None where it says there is no such thing."""
    ran = subprocess.run(["git", *args], capture_output=True, encoding="utf-8")
    return ran.stdout if ran.returncode == 0 else None


def forked(one: str, other: str) -> Optional[str]:
    """The commit `one` and `other` have in common, or None where they have none."""
    common = answer("merge-base", one, other)
    return common.strip() if common else None


def judge(asked: str) -> tuple[list[str], list[str]]:
    """The entries the change `asked` names adds, and why the record is refused."""
    if asked == "--staged":
        # A repository's first commit has no HEAD to be compared with.
        head = "HEAD" if answer("rev-parse", "-q", "--verify", "HEAD") else None
        base = head and (forked(head, "origin/main") or head)
        base = base or git("hash-object", "-t", "tree", "/dev/null").strip()
        over, side = ["--cached", base], ""
    else:
        start, side = asked.split("..", 1)
        base = forked(start, side) or start
        over = [base, side]

    added, refused = [], []
    rows = git("diff", "--name-status", "--no-renames", "-z", *over, "--", f"{ENTRIES}/")
    fields = rows.split("\0")[:-1]
    for status, path in zip(fields[::2], fields[1::2]):
        if path == README:
            continue
        if status == "D":
            refused.append(f"{path}: an entry that landed is not removed or renamed")
            continue
        refused.extend(f"{path}: {why}" for why in defects(path, git("show", f"{side}:{path}")))
        if status == "A":
            added.append(path)

    before, after, head_has = (
        [h.title for h in headings(answer("show", f"{at}:{CLOSED}") or "") if h.level == 2]
        for at in (base, side, "HEAD" if asked == "--staged" else base)
    )
    refused.extend(
        f'{CLOSED}: "{title}" is added to a closed record: its file is {path_of(title)}'
        for title in after
        if title not in before and title not in head_has
    )
    refused.extend(
        f'{CLOSED}: "{title}" is gone, and other records link to its title'
        for title in before
        if title not in after
    )
    return added, refused


def main() -> int:
    if len(sys.argv) != 2 or (".." not in sys.argv[1] and sys.argv[1] != "--staged"):
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    added, refused = judge(sys.argv[1])
    if refused:
        print(
            "\nERROR consumer-guide: the migration record is not kept as docs/adr/0078 says:",
            *(f"  {why}" for why in refused),
            f"{README} says what an entry holds and how its file is named.",
            "The sections a branch added to the closed record are moved to entries by",
            "tools/git-hooks/move_migration_sections.py.",
            sep="\n",
            file=sys.stderr,
        )
        return 1
    for path in added:
        print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
