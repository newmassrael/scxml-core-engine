#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Ask the cheap text gates of an item's change as the push that submits it is made.

An item of the landing queue holds the queue while every gate its change reaches
is judged, and one whose text a search refuses in a fifth of a second holds it as
long as any other. The gates that say `at_submission` in their entries are cheap
and read text alone ("The gates asked as an item is submitted" in
gate_registry.py, which holds them to it), so this runs those the change reaches
here, in the checkout the push is made from, and refuses the push where one is
red. The queue judges the same gates on the candidate: this decides nothing
about the target, and where it cannot answer it says so and the push goes.

It reads the lines of the items a push publishes, as git hands them to
`pre-push`: `<local ref> <commit> refs/bx-land/<branch>/items/<id> <remote id>`.

  * What is judged is the checkout, so the commit submitted must be HEAD and
    nothing in the checkout may differ from it, an untracked file included: a
    gate that lists a directory finds one.
  * The change is what the commit holds since it left the branch it would land
    on, as this checkout knows that branch. A file moved is a path removed and
    a path added: a gate either of them reaches is asked.
  * Every gate asked is run, the cheapest first, so one push shows all that is
    wrong, and the seconds of each are printed. All of them together have
    `SUBMISSION_STAGE_S`; one that is not done by then is stopped, and what was
    not started is named.
  * Only a violation (status 1) refuses. A gate that could not run (3), that
    ended in another way or that ran out of time gave no verdict.

Usage, at the root of the checkout: submission_gates.py < lines
Exits 0, 1 where a gate is red, or 3 where the gates could not be asked.
"""

import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import traceback
from pathlib import Path

# Python would leave a cache of the registry's modules in the checkout.
sys.dont_write_bytecode = True

ITEM = re.compile(r"refs/bx-land/(?P<branch>.+)/items/[^/]+")
VIOLATION, COULD_NOT_RUN = 1, 3
# How long a gate that is stopped has to end by itself.
STOP_S = 2


def say(line: str) -> None:
    print(f"pre-push: {line}", file=sys.stderr, flush=True)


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


def judged(slug: str, seconds: float) -> tuple[int | None, str]:
    """`(status, what it said)` of the gate `slug`, run in this checkout: its
    status None where it was not done in `seconds`. It writes to a file and not
    to a pipe, which whatever it left behind would hold open."""
    with tempfile.TemporaryFile() as said:
        gate = subprocess.Popen(["scripts/gate", "--unit", slug],
                                stdin=subprocess.DEVNULL, stdout=said,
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


def main() -> int:
    began = time.monotonic()
    import gate_registry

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
    asked = gate_registry.submission_selection(Path.cwd(), sorted(changed))
    if not asked:
        say(f"no gate asked as an item is submitted reads any of its "
            f"{len(changed)} changed path(s)")
        return 0

    say(f"{len(asked)} gate(s) asked as an item is submitted, for its "
        f"{len(changed)} changed path(s)")
    red = []
    for at, slug in enumerate(asked):
        left = gate_registry.SUBMISSION_STAGE_S - (time.monotonic() - began)
        if left <= 0:
            say(f"left to the queue, the {gate_registry.SUBMISSION_STAGE_S} s these "
                f"gates have being over: {' '.join(asked[at:])}")
            break
        started = time.monotonic()
        status, said = judged(slug, left)
        verdict = {0: "passed", VIOLATION: "RED",
                   COULD_NOT_RUN: "could not run here, left to the queue",
                   None: "stopped, its time being over, left to the queue"}.get(
                       status, f"ended {status} with no verdict, left to the queue")
        say(f"  {slug}  {time.monotonic() - started:.1f} s  {verdict}")
        if status != 0 and said:
            print(said, file=sys.stderr, flush=True)
        if status == VIOLATION:
            red.append(slug)
    if not red:
        return 0
    print("", file=sys.stderr)
    say(f"not submitted: {' '.join(red)} refuses this change, and the landing queue")
    say("asks the same of the candidate. Repair it and submit again. Where what it")
    say("names is no change of yours, the branch this one stands on holds it: rebase.")
    return VIOLATION


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception:
        # A stage that fails to ask is not a verdict: the queue still judges.
        traceback.print_exc()
        sys.exit(COULD_NOT_RUN)
