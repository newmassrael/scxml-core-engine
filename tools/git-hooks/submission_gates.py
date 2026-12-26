#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Ask the cheap text gates of a change where it is made: as it is committed, and as
the push that submits it as an item is made.

An item of the landing queue holds the queue while every gate its change reaches
is judged, and one whose text a search refuses in a fifth of a second holds it as
long as any other. The gates that say `at_submission` in their entries are cheap
and read text alone ("The gates asked as an item is submitted" in
gate_registry.py, which holds them to it), so this runs those the change reaches
here, in the checkout the push is made from, and refuses the push where one is
red. The queue judges the same gates on the candidate: this decides nothing
about the target, and where it cannot answer it says so and the push goes.

The submission is late to say it. On 2026-12-27 forty-seven commits of one stack
had spelled a port `http-endpoint-ssot` refuses, and the first who said so was the
submission, after a clippy of the workspace that then had to run again. So the
commit asks the same gates of what is staged (`--staged`, which `pre-commit`
runs), by the one list and in the one way, and the commit that does it is the one
refused.

As an item is submitted it reads the lines of the items a push publishes, as git
hands them to `pre-push`:
`<local ref> <commit> refs/bx-land/<branch>/items/<id> <remote id>`.

  * What is judged is the checkout, so the commit submitted must be HEAD and
    nothing in the checkout may differ from it, an untracked file included: a
    gate that lists a directory finds one.
  * The change is what the commit holds since it left the branch it would land
    on, as this checkout knows that branch. A file moved is a path removed and
    a path added: a gate either of them reaches is asked.

At a commit:

  * What is judged is the index, which is what the commit will hold. Where the
    checkout holds the same, with no file git does not know, it is the checkout;
    otherwise a copy written out of the index (`the_index`), so neither an edit
    nobody staged nor a file nobody added has a say.
  * The change is what the index holds other than HEAD.

And at both:

  * Every gate asked is run, the cheapest first, so one hook shows all that is
    wrong, and the seconds of each are printed. All of them together have
    `SUBMISSION_STAGE_S`; one that is not done by then is stopped, and what was
    not started is named.
  * Only a violation (status 1) refuses. A gate that could not run (3), that
    ended in another way or that ran out of time gave no verdict.

Usage, at the root of the checkout: submission_gates.py < lines
                                    submission_gates.py --staged
Exits 0, 1 where a gate is red, or 3 where the gates could not be asked.
"""

import contextlib
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import traceback
from collections.abc import Iterator, Mapping
from pathlib import Path
from typing import NamedTuple

ITEM = re.compile(r"refs/bx-land/(?P<branch>.+)/items/[^/]+")
VIOLATION, COULD_NOT_RUN = 1, 3
# How long a gate that is stopped has to end by itself.
STOP_S = 2
# What the commit hook asks this with. The hook reads this line to tell a tree
# whose copy of this file takes it.
STAGED = "--staged"


class Asker(NamedTuple):
    """Who asks: the hook, and who judges what is left without a verdict here."""

    hook: str
    later: str

    def say(self, line: str) -> None:
        print(f"{self.hook}: {line}", file=sys.stderr, flush=True)


PUSH = Asker("pre-push", "the queue")
COMMIT = Asker("pre-commit", "the push that submits it")


def git(*words: str) -> str | None:
    """What git answers, and None where it refuses."""
    ran = subprocess.run(["git", *words], stdin=subprocess.DEVNULL, check=False,
                         capture_output=True)
    return None if ran.returncode else ran.stdout.decode("utf-8", "surrogateescape")


def changed_paths(commit: str, branch: str) -> tuple[list[str], str]:
    """`(paths, why not)`: what `commit` changes since it left `branch`, and
    why these gates cannot be asked of it here, "" where they can."""
    if git("rev-parse", "HEAD") != f"{commit}\n":
        return [], f"{commit[:12]} is submitted from a checkout of another commit"
    differs = git("status", "--porcelain", "--untracked-files=normal")
    if differs is None or differs:
        first = differs.splitlines()[0][3:] if differs else "git could not say what"
        return [], f"the checkout differs from the commit submitted ({first})"
    base = git("merge-base", f"refs/remotes/origin/{branch}", commit)
    if base is None:
        return [], f"this checkout knows no commit {branch} shares with {commit[:12]}"
    paths = git("diff", "--name-only", "--no-renames", "-z", base.strip(), commit)
    if paths is None:
        return [], f"git could not say what {commit[:12]} changes"
    return [path for path in paths.split("\0") if path], ""


def the_registry():
    """The module gate_registry. Python would leave its cache in the checkout,
    where a gate that lists a directory finds it, and compiling the registry is
    most of what a commit that asks no gate would wait for. So the cache is kept in
    this checkout's git directory, and goes with it."""
    kept = git("rev-parse", "--absolute-git-dir")
    if kept is None:
        sys.dont_write_bytecode = True
    else:
        sys.pycache_prefix = os.path.join(kept.removesuffix("\n"), "sce-pycache")
    import gate_registry
    return gate_registry


def stop(gate: subprocess.Popen) -> None:
    """Ends the gate and everything it started, which is the group it leads."""
    for sent in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(gate.pid, sent)
            gate.wait(STOP_S)
        except ProcessLookupError:
            return
        except subprocess.TimeoutExpired:
            continue


@contextlib.contextmanager
def the_index() -> Iterator[tuple[Path, Mapping[str, str]]]:
    """A directory that holds what the index does, and the environment to run a
    gate there with.

    It is this checkout where git finds no tracked file that differs and none it
    does not track. Otherwise it is a copy written out of the index, which goes
    when the gates are done, and git is told that this is the work tree: the
    runner and the gates find their tree by asking it. The index is the one the
    commit is made from, which `git commit <path>` has beside the checkout's
    (`GIT_INDEX_FILE`)."""
    if git("diff", "--quiet") == "" \
            and git("ls-files", "--others", "--exclude-standard") == "":
        yield Path.cwd(), os.environ
        return
    held_by = git("rev-parse", "--absolute-git-dir")
    index = git("rev-parse", "--git-path", "index")
    with tempfile.TemporaryDirectory(prefix="sce-staged-") as made:
        copy = os.path.realpath(made)
        if held_by is None or index is None \
                or git("checkout-index", "--all", f"--prefix={copy}/") is None:
            raise OSError("git could not write out the index")
        yield Path(copy), {
            **os.environ, "GIT_DIR": held_by.removesuffix("\n"), "GIT_WORK_TREE": copy,
            "GIT_INDEX_FILE": os.path.abspath(index.removesuffix("\n"))}


def judged(slug: str, seconds: float, at: Path, environ: Mapping[str, str],
           ) -> tuple[int | None, str]:
    """`(status, what it said)` of the gate `slug`, run in the tree `at`: its
    status None where it was not done in `seconds`. It writes to a file and not
    to a pipe, which whatever it left behind would hold open."""
    with tempfile.TemporaryFile() as said:
        gate = subprocess.Popen([at / "scripts/gate", "--unit", slug], cwd=at,
                                env=environ, stdin=subprocess.DEVNULL, stdout=said,
                                stderr=subprocess.STDOUT, start_new_session=True)
        try:
            status = gate.wait(seconds)
        except BaseException as cut:
            stop(gate)
            if not isinstance(cut, subprocess.TimeoutExpired):
                raise
            status = None
        said.seek(0)
        return status, said.read().decode("utf-8", "replace").strip()


def red_among(asker: Asker, asked: list[str], ends: float, seconds: int, at: Path,
              environ: Mapping[str, str]) -> list[str]:
    """The gates of `asked` that find the tree `at` wrong. Each is run in turn and
    said, in what is left until `ends` of the `seconds` all of them have."""
    red = []
    for turn, slug in enumerate(asked):
        left = ends - time.monotonic()
        if left <= 0:
            asker.say(f"left to {asker.later}, the {seconds} s these "
                      f"gates have being over: {' '.join(asked[turn:])}")
            break
        started = time.monotonic()
        status, said = judged(slug, left, at, environ)
        verdict = {0: "passed", VIOLATION: "RED",
                   COULD_NOT_RUN: f"could not run here, left to {asker.later}",
                   None: f"stopped, its time being over, left to {asker.later}"}.get(
                       status, f"ended {status} with no verdict, left to {asker.later}")
        asker.say(f"  {slug}  {time.monotonic() - started:.1f} s  {verdict}")
        if status != 0 and said:
            print(said, file=sys.stderr, flush=True)
        if status == VIOLATION:
            red.append(slug)
    return red


def committed(began: float) -> int:
    """Asks the gates of what is staged."""
    listed = git("diff", "--cached", "--name-only", "--no-renames", "-z")
    if listed is None:
        COMMIT.say("git could not say what is staged")
        return COULD_NOT_RUN
    staged = [path for path in listed.split("\0") if path]
    if not staged:
        return 0
    registry = the_registry()
    asked = registry.submission_selection(Path.cwd(), staged)
    if not asked:
        COMMIT.say(f"no gate asked as an item is submitted reads any of the "
                   f"{len(staged)} staged path(s)")
        return 0
    COMMIT.say(f"{len(asked)} gate(s) asked as an item is submitted, for the "
               f"{len(staged)} staged path(s)")
    with the_index() as (at, environ):
        if at != Path.cwd():
            COMMIT.say("  over a copy of the index: the checkout differs from it")
        red = red_among(COMMIT, asked, began + registry.SUBMISSION_STAGE_S,
                        registry.SUBMISSION_STAGE_S, at, environ)
    if not red:
        return 0
    print("", file=sys.stderr)
    COMMIT.say(f"not committed: {' '.join(red)} refuses what is staged, and the push")
    COMMIT.say("that submits it asks the same. Where what it names is no change of")
    COMMIT.say("yours, the branch this one stands on holds it.")
    return VIOLATION


def submitted(began: float) -> int:
    """Asks the gates of the items whose lines are on standard input."""
    say = PUSH.say
    items = [(line.split()[1], ITEM.fullmatch(line.split()[2]))
             for line in sys.stdin if line.strip()]
    changed: set[str] = set()
    for commit, ref in items:
        paths, why_not = changed_paths(commit, ref["branch"]) if ref else (
            [], f"{commit[:12]} is submitted to no branch this reads")
        if why_not:
            say(f"the gates asked as an item is submitted are left to the queue: "
                f"{why_not}")
        changed.update(paths)
    if not changed:
        return 0
    registry = the_registry()
    asked = registry.submission_selection(Path.cwd(), sorted(changed))
    if not asked:
        say(f"no gate asked as an item is submitted reads any of its "
            f"{len(changed)} changed path(s)")
        return 0

    say(f"{len(asked)} gate(s) asked as an item is submitted, for its "
        f"{len(changed)} changed path(s)")
    red = red_among(PUSH, asked, began + registry.SUBMISSION_STAGE_S,
                    registry.SUBMISSION_STAGE_S, Path.cwd(), os.environ)
    if not red:
        return 0
    print("", file=sys.stderr)
    say(f"not submitted: {' '.join(red)} refuses this change, and the landing queue")
    say("asks the same of the candidate. Repair it and submit again. Where what it")
    say("names is no change of yours, the branch this one stands on holds it: rebase.")
    return VIOLATION


def main(argv: list[str]) -> int:
    began = time.monotonic()
    if argv not in ([], [STAGED]):
        print(f"submission_gates.py takes {STAGED} or nothing, not {argv}",
              file=sys.stderr)
        return COULD_NOT_RUN
    return committed(began) if argv else submitted(began)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Exception:
        # A stage that fails to ask is not a verdict: the queue still judges.
        traceback.print_exc()
        sys.exit(COULD_NOT_RUN)
