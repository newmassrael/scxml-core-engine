#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Write a branch again with the sections it added to the closed migration record as entries.

`docs/SCE_CODEC_CONSUMER_MIGRATION.md` is closed: an entry is a file of
`docs/migration/` (docs/adr/0078, section 1). A branch that left main before that
adds its sections to the closed file, and every commit that does is refused. This
writes the commits of the branch again, the same but for the record, and prints
the range of the new ones, so that a branch is taken in one line:

    git cherry-pick $(python3 tools/git-hooks/move_migration_sections.py origin/main..<branch>)

A commit keeps its author, its dates and its message, its Change-Id with it. The
branch, the checkout and the index stay as they are.

A section becomes the entry its title names, as it stands at each commit: its
first paragraph, less the words that said which commit it was of, goes under
`## Who it concerns` and the rest under `## What to do`. The sections had that
habit and no rule held them to it, so stderr names each entry, to be read, with
what is left to write in it. Where a commit corrects a section that landed, the
closed record keeps the correction.

Usage: move_migration_sections.py <base>..<branch>
"""

import os
import re
import subprocess
import sys
import tempfile
from typing import Optional

from migration_entry import CLOSED, PARTS, answer, defects, forked, git, headings, path_of

# "Landing: the commit that adds this section." and its variants. What follows a
# comma or a semicolon there is the section's own.
LANDING = re.compile(r"Landings?: (the )?commits? that [^.,;]*[.,;]?\s*")


def sections(record: str) -> dict[str, str]:
    """The text under each title of the closed record."""
    return {h.title: h.body for h in headings(record) if h.level == 2}


def entry(title: str, section: str) -> str:
    """The entry that `section`, the text under `title` in the closed record, becomes."""
    text = LANDING.sub("", section.strip(), count=1)
    lead = re.match(r"(?:(?!- ).+\n?)*", text)[0].strip()
    rest = text[len(lead) :].strip()
    blocks = [f"# {title}"]
    for part, body in zip(PARTS, (lead[:1].upper() + lead[1:], rest)):
        blocks += [f"## {part}", body]
    return "\n\n".join(block for block in blocks if block) + "\n"


def corrected(record: str, now: dict[str, str]) -> str:
    """`record` with the text `now` has under each of its titles."""
    out = []
    for heading in headings(record):
        old, new = heading.body, now.get(heading.title, heading.body)
        if heading.level == 2 and new.strip() != old.strip():
            # The blank lines about the text are the record's own: a line merge
            # of two branches may have dropped or doubled them.
            blank = len(old) - len(old.lstrip("\n"))
            old = old[:blank] + new.strip("\n") + old[len(old.rstrip("\n")) :]
        out.append(heading.line + old)
    return "".join(out)


def ask(*args: str, given: bytes = b"", index: Optional[str] = None) -> bytes:
    """The bytes git answers, with the index `index` where one is named."""
    env = {**os.environ, "GIT_INDEX_FILE": index} if index else None
    ran = subprocess.run(["git", *args], input=given, env=env, check=True, stdout=subprocess.PIPE)
    return ran.stdout


def rewritten(commit: str, parent: str, files: dict[str, str]) -> str:
    """`commit` on `parent`, with `files` written over its own: itself where nothing differs."""
    with tempfile.TemporaryDirectory() as scratch:
        index = os.path.join(scratch, "index")
        ask("read-tree", commit, index=index)
        for path, text in files.items():
            blob = ask("hash-object", "-w", "--stdin", given=text.encode("utf-8")).decode().strip()
            ask("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}", index=index)
        tree = ask("write-tree", index=index).decode().strip()
    if git("rev-parse", f"{commit}^{{tree}}", f"{commit}^").split() == [tree, parent]:
        return commit
    head, _, message = ask("cat-file", "commit", commit).partition(b"\n\n")
    kept = re.sub(rb"(?m)^(?:tree|parent) .*\n", b"", head + b"\n")
    new = f"tree {tree}\nparent {parent}\n".encode() + kept + b"\n" + message
    return ask("hash-object", "-t", "commit", "-w", "--stdin", given=new).decode().strip()


def main() -> int:
    if len(sys.argv) != 2 or ".." not in sys.argv[1]:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    start, branch = sys.argv[1].split("..", 1)
    base = forked(start, branch)
    if base is None or git("rev-list", "--merges", f"{base}..{branch}"):
        why = f"{branch} is no line of commits from {start}: pick its commits by hand"
        print(why, file=sys.stderr)
        return 1

    record = git("show", f"{base}:{CLOSED}")
    landed = sections(record)
    # A section that landed since the branch left is in the record there, whoever
    # brought it: the branch holds a commit another one landed.
    since = sections(answer("show", f"{start}:{CLOSED}") or "")
    tip, now, entries = base, landed, {}
    for commit in git("rev-list", "--reverse", f"{base}..{branch}").split():
        now = sections(git("show", f"{commit}:{CLOSED}"))
        entries = {
            path_of(title): entry(title, body)
            for title, body in now.items()
            if title not in landed and title not in since
        }
        tip = rewritten(commit, tip, {CLOSED: corrected(record, now), **entries})

    for title in landed:
        if title not in now:
            print(f'{CLOSED}: "{title}" is gone in {branch}, and kept here', file=sys.stderr)
    for title, body in now.items():
        if title not in landed and since.get(title, body).strip() != body.strip():
            print(f'{CLOSED}: "{title}" landed with another text, and is left so', file=sys.stderr)
    for path, text in entries.items():
        print("; ".join([f"{path}: moved, read it", *defects(path, text)]), file=sys.stderr)
    print(f"{base}..{tip}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
