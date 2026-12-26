#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Name the generated formal modules of a commit that its own semantics did not write.

A module `sce-codegen model` writes names in its head the digest of the modules
of the semantics it was written from (docs/adr/0211, D6). One that names another
digest than the commit's own modules have is one the generator of that commit
writes again, and the landing queue would, in the one commit it derives
(docs/adr/0097). This script answers for a commit, with git and a hash and no
build: it prints each such module of `docs/formal`, one per line, and nothing
where there is none. A commit with no module there answers nothing.

The rule is the generator's, `written_against_problem` of
sce-build/crates/formal/src/formal/mod.rs, and what it goes by is not written here a second
time: which modules the digest is of and in what order, the word that opens the
line, and the words that say who wrote a module are read out of SEMANTICS as the
commit has it. The Rust test
`the_hook_refuses_the_formal_modules_the_judge_refuses` holds this script to the
judge's answer.

Usage: formal_modules.py <commit>
"""

import hashlib
import itertools
import json
import re
import subprocess
import sys

DIRECTORY = "docs/formal"
SEMANTICS = "sce-build/crates/formal/src/formal/semantics.rs"
# How much of a digest is printed, as the generator prints one.
SHORT = 12


class Unreadable(Exception):
    """The commit does not hold what the answer is read from."""


def git(*words: str, given: bytes = b"") -> bytes:
    ran = subprocess.run(["git", *words], input=given, capture_output=True)
    if ran.returncode != 0:
        raise Unreadable(f"git {words[0]}: {ran.stderr.decode('utf-8', 'replace').strip()}")
    return ran.stdout


def modules_of(commit: str) -> list[str]:
    """The modules of DIRECTORY in the commit, by path; none where it has none."""
    listed = git("ls-tree", "-z", "--name-only", "--full-tree", commit, "--",
                 f"{DIRECTORY}/")
    return sorted(path for path in listed.decode("utf-8").split("\0")
                  if path.endswith(".tla"))


def contents(commit: str, paths: list[str]) -> dict[str, bytes]:
    """The bytes of each file of the commit, read by one git."""
    out = git("cat-file", "--batch",
              given="".join(f"{commit}:{path}\n" for path in paths).encode("utf-8"))
    held, at = {}, 0
    for path in paths:
        end = out.index(b"\n", at)
        answer = out[at:end].split()
        if len(answer) != 3 or answer[1] != b"blob":
            raise Unreadable(f"{path} is no file of {commit}")
        start, size = end + 1, int(answer[2])
        held[path] = out[start:start + size]
        at = start + size + 1
    return held


def constant(source: str, name: str) -> str:
    """The string a constant of SEMANTICS holds."""
    found = re.search(rf'^[a-z()]* ?const {name}: &str = ("(?:[^"\\]|\\.)*");$', source, re.M)
    if not found:
        raise Unreadable(f"{SEMANTICS} gives {name} no string on a line of its own")
    return json.loads(found.group(1))


def semantics_modules(source: str) -> list[tuple[str, str]]:
    """The modules of the semantics, each by its name and its file, in the order
    SEMANTICS lists them."""
    block = re.search(r"^semantics_modules! \{\n(.+?)^\}$", source, re.M | re.S)
    if not block:
        raise Unreadable(f"{SEMANTICS} lists no modules of the semantics")
    listed = []
    for line in block.group(1).splitlines():
        entry = re.fullmatch(r'    "(\w+)" => "([\w./-]+)",', line)
        if not entry:
            raise Unreadable(f"{SEMANTICS} lists {line.strip()!r}, which is no entry "
                             f'"Name" => "path",')
        listed.append((entry.group(1), entry.group(2)))
    return listed


def digest_of(modules: list[tuple[str, str]], held: dict[str, bytes]) -> str:
    """`semantics_digest` of SEMANTICS over the files the commit holds."""
    folded = hashlib.sha256()
    for name, path in modules:
        folded.update(name.encode("utf-8") + b"\0" + held[path] + b"\0")
    return folded.hexdigest()


def head_of(text: str) -> list[str]:
    """The comment lines a module opens with, after the line that names it."""
    after = itertools.dropwhile(lambda line: "MODULE" not in line, text.split("\n"))
    return list(itertools.takewhile(lambda line: line.startswith("\\*"),
                                    itertools.islice(after, 1, None)))


def stale_modules(commit: str) -> list[str]:
    """What the commit's modules were written from, a line for each that its own
    semantics did not write."""
    paths = modules_of(commit)
    if not paths:
        return []
    source = contents(commit, [SEMANTICS])[SEMANTICS].decode("utf-8")
    mark, written_by, never_edited = (constant(source, name) for name in (
        "SEMANTICS_MARK", "WRITTEN_BY_MODEL", "NEVER_EDITED"))
    modules = semantics_modules(source)
    held = contents(commit, sorted({*paths, *(path for _, path in modules)}))
    digest = digest_of(modules, held)
    own = f"and the semantics of the commit are {digest[:SHORT]}"
    stale = []
    for path in paths:
        head = head_of(held[path].decode("utf-8", "replace"))
        named = next((line[len(mark):].strip() for line in head if line.startswith(mark)),
                     None)
        if named == digest:
            continue
        if named is not None:
            stale.append(f"{path} names {named[:SHORT]}, {own}")
            continue
        said = " ".join(re.sub(r"^(?:\\\*)+", "", line).strip() for line in head)
        if written_by in said and never_edited in said:
            stale.append(f"{path} names no semantics, {own}")
    return stale


def main() -> int:
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    try:
        stale = stale_modules(sys.argv[1])
    except (Unreadable, UnicodeDecodeError) as why:
        print(f"formal_modules.py: {why}", file=sys.stderr)
        return 2
    for line in stale:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
