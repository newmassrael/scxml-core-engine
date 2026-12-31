#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Which casefiles a mutation round judges, in which jobs, and the page that says
# when each was judged last (docs/adr/0251, D1, D3 and D4).
#
#   mutation_page.py jobs --selected FILE --into DIR [--most N] [--void]
#   mutation_page.py jobs --selected FILE --into DIR --page FILE [--minutes N]
#   mutation_page.py verdict --into DIR --casefile C --verdict V --cases N \
#                            --shard I/N --seconds S [--opened] [--left PATHS]
#   mutation_page.py fetch --workflow FILE --lane LANE --into DIR
#   mutation_page.py join --from DIR --corpus FILE [--minutes N] --into DIR \
#                         --unasked FILE SOURCE...
#   mutation_page.py missed --unasked FILE --selected DIR
#   mutation_page.py answered --asked N SOURCE...
#
# A ROW says one thing of one casefile, and the page is made of rows as every
# part of a run leaves them: the selection for what it chose, a round for what it
# judged. So the page of tonight is the page of last night with the rows of every
# run since laid over it, and nothing of a run is lost by when it ended.
#
# A NIGHT is the round the clock starts. It takes from the page what was asked for
# longest ago, until the minutes it is given are planned. What it finds red and no
# push had reached since it was green, the selection is asked about: a push that the
# change should have selected it for is a defect of what the casefile declares (D5).

from __future__ import annotations

import argparse
import csv
import dataclasses
import datetime
import json
import sys
from pathlib import Path

import kept_runs

# What a row says of a casefile. A round that ended in neither has no verdict
# (`none`). `void` is a push's word for what its change reached: whatever was
# said of the casefile before is of another tree, and when it was last asked for
# is as it was, so a night takes it no later for the push.
GREEN, RED, NONE, VOID = "green", "red", "none", "void"
NOTHING = "-"

# The runs of main that leave rows: a round is started by a push, by the clock
# or by hand.
OF_MAIN = ("push", "schedule", "workflow_dispatch")

# The most jobs GitHub expands from one matrix. Past that no job of it is ever
# created, and the run ends red with every job it has green.
MOST_JOBS = 256

# What a night is given. A night that has not ended when the next is due holds the
# runners the pushes of main wait for, and the nights behind it. So it is given half
# of a day, at the jobs the shared runners in fact gave a round at once, which is
# not the eight the lane allows itself: 5263 job minutes in 45.7 hours of run
# 51853826612 (2026-12-26). Measure that again before the hours are changed: a cycle
# that is too long is cut by cheaper rounds and not by longer nights.
NIGHT_HOURS = 12
JOBS_AT_ONCE = 1.9
NIGHT_MINUTES = round(NIGHT_HOURS * 60 * JOBS_AT_ONCE)

# How many casefiles of a runner have run before what they took says anything of
# one that has not, and what is taken until then: the minutes the jobs of the same
# run took, of the minutes the model says of them. A runner that is not here took
# too few for a word, and is priced by the model.
ENOUGH_ROUNDS = 8
FIRST_SHARE = {"cargo": (2760, 8105), "ctest": (2242, 4136), "go": (185, 1010)}


@dataclasses.dataclass(frozen=True)
class Row:
    casefile: str
    verdict: str
    # When the casefile was last asked for, whatever came of it, or first known of.
    at: str
    run: int
    commit: str
    # What the round took, 0 where nobody knows, over how many cases, and whether
    # it is of a job from its start, with the build before the first case in it.
    minutes: int
    cases: int
    opened: bool
    # Which slice of the casefile it is of. A row of the page is of the whole.
    shard: str
    # What was built otherwise after the last case of a round than before its first
    # one (docs/adr/0251, D2), or nothing: such a casefile is judged with a build
    # after each case until a push reaches it.
    left: str = NOTHING


@dataclasses.dataclass(frozen=True)
class Line:
    """What the gate says of a casefile it selected (`SCE_MUTATION_ROUNDS_DRY_RUN`
    in scripts/gates/mutation-rounds.sh): the jobs it is worth and its cases, how
    many cases a job of its runner holds, the suite that judges them, and what the
    cost model asks for the build before the first case and for one case."""

    casefile: str
    runner: str
    shards: int
    cases: int
    room: int
    suite: str
    setup: int
    per_case: int


def rows_in(path: Path) -> list[Row]:
    with path.open(encoding="utf-8", newline="") as text:
        return [Row(casefile=one["casefile"], verdict=one["verdict"], at=one["at"],
                    run=int(one["run"]), commit=one["commit"], minutes=int(one["minutes"]),
                    cases=int(one["cases"]), opened=one["opened"] == "yes", shard=one["shard"],
                    # A row of a run before the column was there has none.
                    left=one.get("left") or NOTHING)
                for one in csv.DictReader(text, delimiter="\t")]


def put_rows(path: Path, rows: list[Row]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    names = [field.name for field in dataclasses.fields(Row)]
    lines = ["\t".join(names)]
    for row in rows:
        told = dataclasses.asdict(row) | {"opened": "yes" if row.opened else "no"}
        lines.append("\t".join(str(told[name]) for name in names))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def lines_in(path: Path) -> list[Line]:
    found = []
    for text in path.read_text(encoding="utf-8").splitlines():
        casefile, runner, shards, cases, room, suite, setup, per_case = text.split("\t")
        found.append(Line(casefile, runner, int(shards), int(cases), int(room), suite,
                          int(setup), int(per_case)))
    return found


def here() -> tuple[int, str, str]:
    """The run this is, its commit and the time. A run on no platform is run 0."""
    made = kept_runs.made_here()
    now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    return int(made["run"]) if made["run"].isdigit() else 0, made["commit"], now


# ── The page ───────────────────────────────────────────────────────


def judged(rows: list[Row], held: Row | None) -> Row:
    """What one run says of one casefile. Its slices are judged together: one
    that is red makes it red, and one that is missing leaves it no verdict. One
    whose products differed keeps its place in the line besides, for it is judged
    again with a build after each case."""
    rounds = [row for row in rows if "/" in row.shard]
    differed = next((row.left for row in rounds if row.left != NOTHING), NOTHING)
    reached = any(row.verdict == VOID for row in rows)
    left = held.left if differed == NOTHING and held and not reached else differed
    if not rounds:
        said = max(rows, key=lambda row: row.at)
        if said.verdict != VOID:
            row = said
        else:
            row = dataclasses.replace(said, verdict=NONE, at=held.at if held else said.at)
        whole = False
    else:
        of = int(rounds[0].shard.partition("/")[2])
        whole = {row.shard for row in rounds} == {f"{one}/{of}" for one in range(1, of + 1)}
        said = {row.verdict for row in rounds}
        verdict = RED if RED in said else GREEN if whole and said == {GREEN} else NONE
        whole = whole and NONE not in said
        row = dataclasses.replace(
            rounds[0], verdict=verdict, at=max(row.at for row in rounds),
            minutes=sum(row.minutes for row in rounds), opened=all(row.opened for row in rounds))
    if not whole:
        # What it takes is what the last whole round of it took.
        row = dataclasses.replace(
            row, minutes=held.minutes if held else 0, cases=held.cases if held else 0,
            opened=held.opened if held else False)
    if differed != NOTHING and row.verdict == NONE and held:
        row = dataclasses.replace(row, at=held.at)
    return dataclasses.replace(row, shard="-", left=left)


def laid_over(page: dict[str, Row], rows: list[Row]) -> dict[str, Row]:
    """PAGE with what the runs of ROWS said, in the order the runs were started: a
    run started later is of a later commit, whichever of the two ended first."""
    said: dict[tuple[int, str], list[Row]] = {}
    for row in rows:
        said.setdefault((row.run, row.casefile), []).append(row)
    page = dict(page)
    for run, casefile in sorted(said):
        held = page.get(casefile)
        if held is None or held.run <= run:
            page[casefile] = judged(said[run, casefile], held)
    return page


# ── The jobs ───────────────────────────────────────────────────────


class Jobs:
    """The jobs of a round. A job holds a slice of one casefile, or casefiles of
    one suite whole up to the cases it is measured to finish: the build before the
    first case is one for all of them (docs/adr/0251, D1)."""

    def __init__(self) -> None:
        self.held: list[dict] = []

    def beside(self, line: Line) -> dict | None:
        """The first job LINE fits into beside casefiles of its suite."""
        if line.shards != 1:
            return None
        return next((job for job in self.held
                     if job["suite"] == line.suite and job["cases"] + line.cases <= line.room),
                    None)

    def take(self, line: Line, job: dict | None) -> None:
        if job is not None:
            job["casefiles"].append(line.casefile)
            job["cases"] += line.cases
            return
        for shard in range(1, line.shards + 1):
            self.held.append({
                "casefiles": [line.casefile], "runner": line.runner, "cases": line.cases,
                "shard": f"{shard}/{line.shards}",
                "suite": line.suite if line.shards == 1 else None})

    def matrix(self, after_each: set[str]) -> str:
        """As `fromJSON` in the lane reads it: one entry a job. The runner travels
        with it, for a job builds what its own round needs, and the slice, for a
        round is judged against the job it was scheduled as. So do those of its
        casefiles that are judged with a build after each case, AFTER_EACH."""
        entries = []
        for job in self.held:
            first, others = job["casefiles"][0], len(job["casefiles"]) - 1
            entries.append({
                "casefile": ",".join(job["casefiles"]), "runner": job["runner"],
                "shard": job["shard"],
                "after_each": ",".join(one for one in job["casefiles"] if one in after_each),
                "title": f"{first} and {others} more" if others else first})
        return json.dumps({"include": entries}, separators=(",", ":"))


def packed(lines: list[Line], most: int | None) -> tuple[Jobs, list[Line]]:
    """LINES in their order until the next would pass MOST jobs, the first always
    and each whole, and those that were left out. One that fits a job already
    taken costs none and is taken past it."""
    jobs, left = Jobs(), []
    for line in lines:
        job = jobs.beside(line)
        if (job is None and most is not None and jobs.held
                and len(jobs.held) + line.shards > most):
            left.append(line)
            continue
        jobs.take(line, job)
    return jobs, left


def model(line: Line) -> tuple[int, int]:
    """What the cost model says of LINE in a job of its own, and beside another
    casefile of its suite."""
    cases = line.cases * line.per_case
    return line.shards * line.setup + cases, cases


def took_last(line: Line, page: dict[str, Row]) -> Row | None:
    """The row of LINE where it says what the cases it holds now took."""
    row = page.get(line.casefile)
    return row if row and row.minutes and row.cases == line.cases else None


def prices(lines: list[Line], page: dict[str, Row]) -> dict[str, tuple[int, int]]:
    """The minutes each of LINES asks for in a job of its own, and beside another
    casefile of its suite: what it took last. Where nobody knows it is what the
    model says, by the share of the model that the rounds of its runner took, for
    the model is of the worst casefile of a runner and not of the most."""
    share = {}
    for runner in {line.runner for line in lines}:
        ran = [(row.minutes, model(line)[0 if row.opened else 1]) for line in lines
               if line.runner == runner and (row := took_last(line, page))]
        enough = len(ran) >= ENOUGH_ROUNDS
        share[runner] = tuple(map(sum, zip(*ran))) if enough else FIRST_SHARE.get(runner, (1, 1))
    asks = {}
    for line in lines:
        took, of = share[line.runner]
        alone, beside = (max(1, -(-minutes * took // of)) for minutes in model(line))
        row = took_last(line, page)
        if row:
            alone = row.minutes if row.opened else row.minutes + line.setup
            beside = min(row.minutes, beside) if row.opened else row.minutes
        asks[line.casefile] = alone, beside
    return asks


class Night:
    """What a night judges, of LINES by PAGE, in MINUTES.

    First the casefile that was asked for longest ago, whatever is known of it: so
    each is asked for within as many nights as there are casefiles, however many
    are red and however often a push voids the rest. Then those with no verdict
    and the red ones up to half of the minutes, then the green ones, then of the
    first what the green ones leave room for; the one that waited longest first in
    each. With a casefile go others of its suite while its job has room.

    None is judged beside another, and no green one again, that was asked for
    lately: it stands in the older half of the corpus. So a corpus most of which
    was never judged is not kept waiting by the first that were."""

    def __init__(self, lines: list[Line], page: dict[str, Row], minutes: int, now: str) -> None:
        self.minutes, self.jobs = minutes, Jobs()
        self.row = {line.casefile: page.get(line.casefile) for line in lines}
        self.asks = prices(lines, page)
        self.waits = sorted(lines, key=lambda line: (self.since(line, now), line.casefile))
        self.old = {line.casefile for line in self.waits[:(len(lines) + 1) // 2]}
        self.oldest = self.since(self.waits[0], now) if lines else now
        self.taken: dict[str, int] = {}
        self.owed = 0
        fits = [line for line in self.waits if self.asks[line.casefile][0] <= minutes]
        self.too_long = [line for line in self.waits if self.asks[line.casefile][0] > minutes]
        half = minutes // 2
        for line in fits[:1]:
            self.take_one(line, minutes)
            self.take_beside(line, half)
        for owed, most in ((True, half), (False, half), (True, minutes)):
            for line in fits:
                if (self.is_owed(line) == owed and (owed or line.casefile in self.old)
                        and self.take_one(line, most)):
                    self.take_beside(line, most)

    def since(self, line: Line, now: str) -> str:
        row = self.row[line.casefile]
        return row.at if row else now

    def is_owed(self, line: Line) -> bool:
        row = self.row[line.casefile]
        return row is None or row.verdict != GREEN

    def spent(self) -> int:
        return sum(self.taken.values())

    def take_beside(self, line: Line, owed: int) -> None:
        """Those of LINE's suite that waited long, while its job has room."""
        for other in self.waits:
            if (other.suite == line.suite and other.casefile in self.old
                    and self.jobs.beside(other) is not None):
                self.take_one(other, owed)

    def take_one(self, line: Line, owed: int) -> bool:
        """LINE, where the night has the minutes, and no more than OWED of them are
        for casefiles with no green verdict."""
        if line.casefile in self.taken:
            return False
        job = self.jobs.beside(line)
        asks = self.asks[line.casefile][0 if job is None else 1]
        is_owed = self.is_owed(line)
        if (self.spent() + asks > self.minutes or (is_owed and self.owed + asks > owed)
                or (job is None and len(self.jobs.held) + line.shards > MOST_JOBS)):
            return False
        self.jobs.take(line, job)
        self.taken[line.casefile] = asks
        self.owed += asks if is_owed else 0
        return True

    def says(self) -> str:
        verdicts = [row.verdict if row else NONE
                    for row in (self.row[casefile] for casefile in self.taken)]
        whole = sum(alone for alone, _ in self.asks.values())
        return (f"night: {len(self.taken)} of {len(self.asks)} casefile(s) in "
                f"{len(self.jobs.held)} job(s), {self.spent()} of {self.minutes} minutes: "
                f"{verdicts.count(NONE)} had no verdict, {verdicts.count(RED)} red, "
                f"{verdicts.count(GREEN)} green\n"
                f"night: the one that waited longest was last asked for {self.oldest}; the "
                f"corpus is {whole} minutes, {-(-whole // max(1, self.minutes))} nights of "
                f"{self.minutes}")


# ── What the lane starts ───────────────────────────────────────────


def jobs(args: argparse.Namespace) -> int:
    lines, into = lines_in(Path(args.selected)), Path(args.into)
    into.mkdir(parents=True, exist_ok=True)
    run, commit, now = here()
    left: list[Line] = []
    after_each: set[str] = set()
    if args.page is None:
        plan, left = packed(lines, args.most)
        asked = [line for line in lines if line not in left]
    else:
        page = {row.casefile: row for row in rows_in(Path(args.page))}
        night = Night(lines, page, args.minutes, now)
        plan, asked = night.jobs, [line for line in lines if line.casefile in night.taken]
        after_each = {row.casefile for row in page.values() if row.left != NOTHING}
        print(night.says())
    if len(plan.held) > MOST_JOBS:
        print(f"::error title=Mutation rounds past the matrix limit::{len(plan.held)} job(s) "
              f"selected, and GitHub expands at most {MOST_JOBS} from one matrix, so no round "
              "would start. Name fewer casefiles, or leave the casefiles of a dispatch empty "
              "for what a night would judge.")
        return 1
    # What the page is told of this run before any round of it has ended: a job
    # the platform cuts leaves no row of its own.
    said = VOID if args.void else NONE
    put_rows(into / "rows" / "selected.tsv", [
        Row(line.casefile, said, now, run, commit, 0, line.cases, False, "-")
        for line in (lines if args.void else asked)])
    (into / "matrix.json").write_text(plan.matrix(after_each) + "\n", encoding="utf-8")
    (into / "count").write_text(f"{len(asked)}\n", encoding="utf-8")
    (into / "deferred").write_text("".join(f"{line.casefile}\n" for line in left),
                                   encoding="utf-8")
    return 0


def verdict(args: argparse.Namespace) -> int:
    run, commit, now = here()
    name = f"{args.casefile}.{args.shard}.tsv".replace("/", "+")
    put_rows(Path(args.into) / name, [
        Row(args.casefile, args.verdict, now, run, commit, -(-args.seconds // 60), args.cases,
            args.opened, args.shard, " ".join(args.left.split()) or NOTHING)])
    return 0


def fetch(args: argparse.Namespace) -> int:
    """The newest page a run of main left, with the rows of every run it had not
    read laid over it."""
    into = Path(args.into)
    into.mkdir(parents=True, exist_ok=True)
    whole, parts = (name.format(lane=args.lane) for name in (kept_runs.JOINED, kept_runs.PART))
    runs = kept_runs.runs_of_main(args.workflow, OF_MAIN)
    page: dict[str, Row] = {}
    read: set[int] = set()
    left: dict[int, list[str]] = {}
    for run in runs:
        left[run] = kept_runs.left_by(run)
        if whole in left[run]:
            kept_runs.download(run, whole, into / "last")
            page = {row.casefile: row for row in rows_in(into / "last" / "page.tsv")}
            read = {int(one) for one in (into / "last" / "read").read_text().split()}
            print(f"mutation page: the page of run {run}, {len(page)} casefile(s)")
            break
    rows = []
    for run in runs:
        if run in read:
            continue
        there = left[run] if run in left else kept_runs.left_by(run)
        for name in there:
            if name.startswith(parts):
                kept_runs.download(run, name, into / "since" / f"{run}-{name}")
        found = [row for path in sorted((into / "since").glob(f"{run}-*/*.tsv"))
                 for row in rows_in(path)]
        if found:
            print(f"mutation page: {len(found)} row(s) of run {run}")
        rows += found
    page = laid_over(page, rows)
    put_rows(into / "page.tsv", [page[name] for name in sorted(page)])
    # What the platform no longer lists it never lists again.
    (into / "read").write_text("".join(f"{run}\n" for run in sorted(runs)), encoding="utf-8")
    if not page:
        print("mutation page: no run of main left a row: every casefile waits")
    return 0


def join(args: argparse.Namespace) -> int:
    """The page a night leaves, and what it says of the night in a few lines."""
    run, commit, now = here()
    before = {row.casefile: row for row in rows_in(Path(args.page_from) / "page.tsv")}
    rows = [row for source in args.sources for path in sorted(Path(source).glob("*.tsv"))
            for row in rows_in(path)]
    page = laid_over(before, rows)
    corpus = {line.casefile: line for line in lines_in(Path(args.corpus))}
    # A casefile of a commit after this run's is in no corpus of this run.
    page = {name: row for name, row in page.items() if name in corpus or row.run > run}
    for name, line in corpus.items():
        page.setdefault(name, Row(name, NONE, now, run, commit, 0, line.cases, False, "-"))
    into = Path(args.into)
    put_rows(into / "page.tsv", [page[name] for name in sorted(page)])
    read = {int(one) for one in (Path(args.page_from) / "read").read_text().split()} | {run}
    (into / "read").write_text("".join(f"{one}\n" for one in sorted(read)), encoding="utf-8")

    asked = sorted({row.casefile for row in rows})
    held = [page[name] for name in asked if name in page]
    count = {said: sum(row.verdict == said for row in page.values()) for said in (GREEN, RED, NONE)}
    print(f"### {len(held)} casefile(s) asked for, "
          f"{sum(row.minutes for row in held if row.run == run)} minutes\n")
    print(f"The page holds {len(page)}: {count[GREEN]} green, {count[RED]} red, "
          f"{count[NONE]} with no verdict. The one that waited longest was last asked for "
          f"{min((row.at for row in page.values()), default=now)}.\n")
    for title, said in (("Red", RED), ("Asked for and left with no verdict", NONE)):
        names = [row for row in held if row.verdict == said]
        if names:
            print(f"{title}:\n")
            for row in names:
                was = before.get(row.casefile)
                green = f", green at {was.commit[:10]} on {was.at[:10]}" \
                    if was and was.verdict == GREEN else ""
                print(f"- {row.casefile}{green}")
            print()
    after_each = [row for row in page.values() if row.left != NOTHING]
    if after_each:
        print("Judged with a build after each case until a push reaches them, for after the last "
              "case these were not built as before the first:\n")
        for row in sorted(after_each, key=lambda row: row.casefile):
            first, *others = row.left.split(" ")
            print(f"- {row.casefile}: {first}{f' and {len(others)} more' if others else ''}")
        print()
    asks = prices(list(corpus.values()), page)
    # A push that reaches a casefile voids it, so this one was green to the last push.
    unasked = [row for row in held if row.verdict == RED and row.run == run
               and row.casefile in before and before[row.casefile].verdict == GREEN]
    Path(args.unasked).write_text("".join(
        f"{before[row.casefile].commit}\t{row.casefile}\n" for row in unasked), encoding="utf-8")
    long = [name for name in corpus
            if asks[name][0] > args.minutes]
    if long:
        print(f"No night of {args.minutes} minutes holds these, so none judges them; cut each "
              "into casefiles that fit:\n")
        print("".join(f"- {name}\n" for name in long))
        return 1
    return 0


def missed(args: argparse.Namespace) -> int:
    """Of the casefiles a night found red and no push had reached since they were
    green, those the gate's own selection does not name for the paths since: one it
    names was left out by a push that ran no round of it, and the night did its work."""
    _, commit, _ = here()
    of_push, of_selection = [], []
    for line in Path(args.unasked).read_text(encoding="utf-8").splitlines():
        green, casefile = line.split("\t")
        reached = {one.casefile for one in lines_in(Path(args.selected) / green)}
        (of_push if casefile in reached else of_selection).append(
            f"- {casefile} ({green[:10]}..{commit[:10]})")
    if of_push:
        print("Red, and in the change set since they were green, so a push owed them a "
              "round and none was made:\n")
        print("\n".join(of_push) + "\n")
    if of_selection:
        print("Red, and no path that changed since they were green selects them: what they "
              "read is not what they declare they read. Declare the path that turned each "
              "red (`mutation_oracles`, `mutation_targets`):\n")
        print("\n".join(of_selection) + "\n")
    return 1 if of_selection else 0


def answered(args: argparse.Namespace) -> int:
    """Whether the rounds of a run judged what they were asked to, whatever they found.
    A round that could not run turns its job red as a mutant that lives does, so a run
    in which none could reads like a bad day of the corpus: from 2026-12-28 to 30 five
    runs of main did, 436 of their 437 red jobs, and each was taken for that."""
    rows = [row for source in args.sources for path in sorted(Path(source).glob("*.tsv"))
            for row in rows_in(path)]
    found = {row.casefile for row in rows if row.verdict in (GREEN, RED)}
    says = f"{len(found)} of the {args.asked} casefile(s) asked for have a verdict"
    if 2 * len(found) >= args.asked:
        print(says)
        return 0
    print(f"::error title=The mutation rounds judged {'almost ' if found else ''}nothing::{says}. "
          "What is broken is the lane and no casefile: any job of a round says why it could not run.")
    return 1


def main() -> int:
    parser = argparse.ArgumentParser(description="which casefiles a mutation round judges")
    verbs = parser.add_subparsers(dest="verb", required=True)

    verb = verbs.add_parser("jobs")
    verb.add_argument("--selected", required=True)
    verb.add_argument("--into", required=True)
    verb.add_argument("--most", type=int)
    verb.add_argument("--void", action="store_true")
    verb.add_argument("--page")
    verb.add_argument("--minutes", type=int, default=NIGHT_MINUTES)

    verb = verbs.add_parser("verdict")
    verb.add_argument("--into", required=True)
    verb.add_argument("--casefile", required=True)
    verb.add_argument("--verdict", choices=(GREEN, RED, NONE), required=True)
    verb.add_argument("--cases", type=int, required=True)
    verb.add_argument("--shard", required=True)
    verb.add_argument("--seconds", type=int, required=True)
    verb.add_argument("--opened", action="store_true")
    verb.add_argument("--left", default="")

    verb = verbs.add_parser("fetch")
    verb.add_argument("--workflow", required=True)
    verb.add_argument("--lane", required=True)
    verb.add_argument("--into", required=True)

    verb = verbs.add_parser("join")
    verb.add_argument("--from", dest="page_from", required=True)
    verb.add_argument("--corpus", required=True)
    verb.add_argument("--minutes", type=int, default=NIGHT_MINUTES)
    verb.add_argument("--into", required=True)
    verb.add_argument("--unasked", required=True)
    verb.add_argument("sources", nargs="*")

    verb = verbs.add_parser("missed")
    verb.add_argument("--unasked", required=True)
    verb.add_argument("--selected", required=True)

    verb = verbs.add_parser("answered")
    verb.add_argument("--asked", type=int, required=True)
    verb.add_argument("sources", nargs="*")

    args = parser.parse_args()
    return {"jobs": jobs, "verdict": verdict, "fetch": fetch, "join": join,
            "missed": missed, "answered": answered}[args.verb](args)


if __name__ == "__main__":
    sys.exit(main())
