#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The runs of a model checker a lane keeps, each by what its answer is a
# function of (docs/adr/0250).
#
#   kept_runs.py key  --tool NAME=VERSION@DIGEST... --argument A... --file NAME=PATH...
#   kept_runs.py read --store DIR --key K --output PATH
#   kept_runs.py keep --into DIR --key K --name N --status S --seconds S \
#                     --workers W --answer PATH --output PATH
#   kept_runs.py same --store DIR --key K --status S --answer PATH --into DIR
#   kept_runs.py plan --missing PATH --store DIR [--read PATH] --into DIR
#   kept_runs.py fetch --workflow FILE --lane LANE --into DIR
#   kept_runs.py join [--named PATH]... --into DIR SOURCE...
#   kept_runs.py says --named PATH... --store DIR [--missing PATH --judged PATH...]
#
# WHAT IS KEPT is one run of a pinned tool: how it ended, everything it wrote,
# and the run of the lane it was made at. Whether that is what was wanted is
# not kept. The lane reads the output again each time, so a repaired reader
# judges an old run anew.
#
# THE KEY names what the tool was given and nothing that wrote it: each tool by
# its version and the digest it is admitted by, the arguments, and every file by
# its name and its bytes. A name is the lane's, never a path of the machine.
#
# A UNIT is what a judge that makes its runs one after another out of what the one
# before answered is shared out by: which runs it lacks is not known before they
# are made. Such a lane names the unit in each record, and a line of what is
# missing names one with `-` where a run's key stands.
#
# WHAT IS READ is a record whole. One that was cut short, or whose output is not
# the bytes it was kept with, is no record, and its run is made again.

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

FORMAT = 1

# How long a part is given to hold, and into how many parts a lane is shared out
# at most (docs/adr/0250, D5).
PART_SECONDS = 1800
MOST_PARTS = 8

# What a part leaves beside its records where a run made again answered another
# thing than its record: the key does not hold everything, so no record of the
# store is to be believed.
UNSOUND = "unsound.json"

# What a join leaves beside the records: that there was one. The store it made
# is the lane's, an empty one too, so no older one is looked for behind it.
STORE = "store.json"

# A lane's artifacts: the store its last run of main joined, and what each part
# of a run made.
JOINED = "{lane}-kept"
PART = "{lane}-part-"

# The events of a run of main. A pull request's run is of the event
# `pull_request`, whatever its branch is called.
OF_MAIN = ("push", "workflow_dispatch")


def digest_of(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def key_of(tools: dict[str, dict[str, str]], arguments: list[str], files: dict[str, str]) -> str:
    """The name of a run: the digest of what it was given, in one spelling."""
    given = {"format": FORMAT, "tools": tools, "arguments": arguments, "files": files}
    return hashlib.sha256(
        json.dumps(given, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def pair(text: str) -> tuple[str, str]:
    name, sep, value = text.partition("=")
    if not (name and sep and value):
        raise argparse.ArgumentTypeError(f"{text!r} is no NAME=VALUE")
    return name, value


def tool(text: str) -> tuple[str, dict[str, str]]:
    name, value = pair(text)
    version, sep, digest = value.rpartition("@")
    if not (version and sep and digest):
        raise argparse.ArgumentTypeError(
            f"{text!r} is no NAME=VERSION@DIGEST: a run is kept under the digest its tool "
            "is admitted by")
    return name, {"version": version, "digest": digest}


def held(store: Path, key: str) -> dict | None:
    """The record of KEY, or nothing where there is none or it is not whole."""
    path = store / f"{key}.json"
    try:
        record = json.loads(path.read_text(encoding="utf-8"))
        whole = (record["format"] == FORMAT and record["key"] == key
                 and hashlib.sha256(output_of(record)).hexdigest() == record["output_sha256"])
    except FileNotFoundError:
        return None
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        print(f"kept runs: {path.name} is not read, it is not whole: {error}", file=sys.stderr)
        return None
    if not whole:
        print(f"kept runs: {path.name} is not read, it is not the record its name says",
              file=sys.stderr)
        return None
    return record


def output_of(record: dict) -> bytes:
    """What the tool wrote, byte for byte: a byte that is no UTF-8 is kept as the
    lone surrogate Python reads it as."""
    return record["output"].encode("utf-8", "surrogateescape")


def origin(record: dict) -> str:
    made = record["made"]
    return f"run {made['run']}, {made['commit'][:10]}, {made['day']}"


def put(into: Path, name: str, value: dict) -> None:
    """Written whole or not at all: a lane that is cut leaves no half of a file."""
    into.mkdir(parents=True, exist_ok=True)
    beside = into / f".{name}.{os.getpid()}"
    beside.write_text(json.dumps(value, sort_keys=True) + "\n", encoding="utf-8")
    beside.replace(into / name)


def made_here() -> dict[str, str]:
    """The run of the lane this is, which the lane names in SCE_KEPT_RUNS_AT as
    `<run>,<commit>`: a gate in an image is handed what its lane sets and none of
    what the platform does."""
    run, _, commit = os.environ.get("SCE_KEPT_RUNS_AT", "local,none").partition(",")
    if not (run and commit):
        raise SystemExit("kept runs: SCE_KEPT_RUNS_AT is no <run>,<commit>")
    return {
        "run": run,
        "commit": commit,
        "day": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d"),
    }


# Stands where a run's key does in the line of a unit.
UNIT = "-"


def lines_of(path: str) -> list[tuple[str, str]]:
    """The runs a lane named, `<key> <name>` a line, in its order, and the units,
    `- <name>` a line."""
    found = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        key, _, name = line.partition(" ")
        if (len(key) != 64 and key != UNIT) or not name:
            raise SystemExit(f"kept runs: {path} holds {line!r}, which names no run")
        found.append((key, name))
    return found


def records_in(store: Path) -> dict[str, dict]:
    found = {}
    if store.is_dir():
        for path in sorted(store.glob("*.json")):
            if path.name in (UNSOUND, STORE):
                continue
            record = held(store, path.stem)
            if record is not None:
                found[path.stem] = record
    return found


def seconds_by_name(records: dict[str, dict]) -> dict[str, int]:
    """How long the run of each name took when it was made last."""
    last: dict[str, dict] = {}
    for record in records.values():
        before = last.get(record["name"])
        if before is None or before["made"]["day"] <= record["made"]["day"]:
            last[record["name"]] = record
    return {name: record["seconds"] for name, record in last.items()}


def seconds_by_unit(records: dict[str, dict]) -> dict[str, int]:
    """How long the runs of each unit took when each was made last."""
    units: dict[str, dict[str, dict]] = {}
    for key, record in records.items():
        if "unit" in record:
            units.setdefault(record["unit"], {})[key] = record
    return {unit: sum(seconds_by_name(runs).values()) for unit, runs in units.items()}


def shared_out(missing: list[tuple[str, str]], seconds: dict[str, int],
               part_seconds: int, most_parts: int) -> list[list[tuple[str, str]]]:
    """MISSING over the fewest parts that hold each to PART_SECONDS, the longest
    run first and each into the part that has the least. A run never timed counts
    as the longest there is, and as a whole part where none is."""
    if not missing:
        return []
    unknown = max(seconds.values(), default=part_seconds)
    cost = {name: max(1, seconds.get(name, unknown)) for _, name in missing}
    total = sum(cost.values())
    count = min(most_parts, len(missing), max(1, -(-total // part_seconds)))
    parts: list[list[tuple[str, str]]] = [[] for _ in range(count)]
    spent = [0] * count
    for run in sorted(missing, key=lambda run: (-cost[run[1]], run[1])):
        at = spent.index(min(spent))
        parts[at].append(run)
        spent[at] += cost[run[1]]
    return parts


def again_of(read: list[tuple[str, str]], records: dict[str, dict],
             room: int) -> tuple[str, str] | None:
    """The run to make again beside the missing ones: of those read, the one made
    longest ago that takes no longer than ROOM."""
    fits = [run for run in read if run[0] in records and records[run[0]]["seconds"] <= room]
    return min(fits, key=lambda run: (records[run[0]]["made"]["day"], run[1]), default=None)


def planned(args: argparse.Namespace) -> int:
    store = Path(args.store)
    into = Path(args.into)
    into.mkdir(parents=True, exist_ok=True)
    records = records_in(store)
    seconds = seconds_by_name(records) | seconds_by_unit(records)
    missing = lines_of(args.missing)
    read = lines_of(args.read) if args.read else []
    parts = shared_out(missing, seconds, args.part_seconds, args.most_parts)
    unknown = max(seconds.values(), default=args.part_seconds)
    spent = [sum(seconds.get(name, unknown) for _, name in part) for part in parts]
    lightest = spent.index(min(spent)) if parts else None
    again = again_of(read, records, args.part_seconds - (spent[lightest] if parts else 0))
    if again is not None and parts:
        record = records[again[0]]
        # A run of a unit is made again by judging the unit, which reads the rest.
        again = (UNIT, record["unit"]) if "unit" in record else again
        if again not in parts[lightest]:
            parts[lightest].append(again)
        put(into / "again", f"{record['key']}.json", record)
    for number, part in enumerate(parts, 1):
        (into / f"part-{number}").write_text(
            "".join(f"{key} {name}\n" for key, name in part), encoding="utf-8")
        print(f"kept runs: part {number} of {len(parts)} makes {len(part)} run(s), about "
              f"{sum(seconds.get(name, unknown) for _, name in part)} s by their last time")
    if again is not None and parts:
        print(f"kept runs: made again beside them: {record['name']} ({origin(record)})")
    (into / "parts.json").write_text(
        json.dumps(list(range(1, len(parts) + 1))) + "\n", encoding="utf-8")
    print(f"kept runs: {len(missing)} to make in {len(parts)} part(s), {len(read)} read")
    return 0


def joined(sources: list[Path], named: list[tuple[str, str]] | None) -> dict[str, dict]:
    """The records of SOURCES, oldest first, a later one in the place of an earlier
    of its key. Where the lane's runs are NAMED, those of them, and of any other
    name the one made last, which says how long it takes. Empty where a run made
    again contradicted its record."""
    if any((source / UNSOUND).is_file() for source in sources):
        return {}
    records: dict[str, dict] = {}
    for source in sources:
        records.update(records_in(source))
    if named is None:
        return records
    wanted = {key for key, _ in named}
    kept = {key: record for key, record in records.items() if key in wanted}
    has = {record["name"] for record in kept.values()}
    others: dict[str, tuple[str, dict]] = {}
    for key, record in records.items():
        if record["name"] in has:
            continue
        before = others.get(record["name"])
        if before is None or before[1]["made"]["day"] <= record["made"]["day"]:
            others[record["name"]] = (key, record)
    kept.update(others.values())
    return kept


def join(args: argparse.Namespace) -> int:
    sources = [Path(source) for source in args.sources]
    into = Path(args.into)
    into.mkdir(parents=True, exist_ok=True)
    named = [line for path in args.named for line in lines_of(path)] if args.named else None
    told = [json.loads((source / UNSOUND).read_text(encoding="utf-8"))
            for source in sources if (source / UNSOUND).is_file()]
    records = joined(sources, named)
    for key, record in records.items():
        put(into, f"{key}.json", record)
    put(into, STORE, {"format": FORMAT, "joined": made_here(), "records": len(records)})
    if told:
        for one in told:
            print(f"kept runs: {one['name']} answered otherwise than its record: {one['says']}")
        print("kept runs: the store is dropped whole: its key does not hold all an answer "
              "is a function of (docs/adr/0250, D6)")
        # The run that found it was red. One that reads its leavings starts from
        # nothing and is not red again for it.
        return 0 if named is None else 1
    print(f"kept runs: {len(records)} record(s) kept"
          + ("" if named is None else f", {len(set(named))} run(s) named"))
    return 0


def says(args: argparse.Namespace) -> int:
    """The last word of a lane: how many of its runs were made at this run of it,
    how many were read, and the day of the oldest. A run in two of the lists is one,
    and a unit that was missing and that no part judged to its end has no answer."""
    named = list(dict(line for path in args.named for line in lines_of(path)).items())
    records = records_in(Path(args.store))
    here = made_here()["run"]
    made = [key for key, _ in named if key in records and records[key]["made"]["run"] == here]
    read = [key for key, _ in named if key in records and records[key]["made"]["run"] != here]
    lacks = [name for key, name in named if key not in records]
    judged = {line for path in args.judged for line in lines_of(path)}
    missing = lines_of(args.missing) if args.missing else []
    lacks += [name for unit, name in missing if (unit, name) not in judged]
    line = f"kept runs: {len(made)} made, {len(read)} read"
    if read:
        line += f", the oldest made on {min(records[key]['made']['day'] for key in read)}"
    print(line)
    if lacks:
        print(f"kept runs: {len(lacks)} have no answer yet: {', '.join(lacks)}")
        return 1
    return 0


def asked(path: str) -> dict:
    out = subprocess.run(["gh", "api", path], check=True, capture_output=True, text=True)
    return json.loads(out.stdout)


def runs_of_main(workflow: str, events: tuple[str, ...] = OF_MAIN) -> list[int]:
    """The runs of WORKFLOW on main that ended, the newest first.

    A run is asked for by the platform's own account of it, one of EVENTS on main,
    and an artifact is taken from it by its number: what a pull request's run leaves
    under the same name is never listed."""
    repository = os.environ["GITHUB_REPOSITORY"]
    runs = asked(f"repos/{repository}/actions/workflows/{workflow}/runs"
                 "?branch=main&status=completed&per_page=100")["workflow_runs"]
    return sorted((run["id"] for run in runs
                   if run["event"] in events and run["head_branch"] == "main"
                   and run["head_repository"]["full_name"] == repository), reverse=True)


def left_by(run: int) -> list[str]:
    """The names of the artifacts RUN left and the platform still holds."""
    repository = os.environ["GITHUB_REPOSITORY"]
    artifacts = asked(f"repos/{repository}/actions/runs/{run}/artifacts?per_page=100")["artifacts"]
    return sorted(artifact["name"] for artifact in artifacts if not artifact["expired"])


def download(run: int, name: str, into: Path) -> None:
    subprocess.run(["gh", "run", "download", str(run), "--repo", os.environ["GITHUB_REPOSITORY"],
                    "--name", name, "--dir", str(into)], check=True)


def fetch(args: argparse.Namespace) -> int:
    """The store of the lane's last run of main, and beside it what the parts of
    each later one left, as `<into>/<place>`, the oldest first by name."""
    into = Path(args.into)
    into.mkdir(parents=True, exist_ok=True)
    whole, parts = JOINED.format(lane=args.lane), PART.format(lane=args.lane)
    taken: list[tuple[int, str]] = []
    for run in runs_of_main(args.workflow):
        there = left_by(run)
        if whole in there:
            taken.append((run, whole))
            break
        taken += [(run, name) for name in there if name.startswith(parts)]
    for place, (run, name) in enumerate(sorted(taken)):
        download(run, name, into / f"{place:03}")
        print(f"kept runs: {name} of run {run}")
    if not taken:
        print("kept runs: no run of main left any: every run is made")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="the runs a lane of a model checker keeps")
    verbs = parser.add_subparsers(dest="verb", required=True)

    verb = verbs.add_parser("key")
    verb.add_argument("--tool", type=tool, action="append", required=True)
    verb.add_argument("--argument", action="append", default=[])
    verb.add_argument("--file", type=pair, action="append", default=[])

    verb = verbs.add_parser("read")
    verb.add_argument("--store", required=True)
    verb.add_argument("--key", required=True)
    verb.add_argument("--output", required=True)

    verb = verbs.add_parser("keep")
    verb.add_argument("--into", required=True)
    verb.add_argument("--key", required=True)
    verb.add_argument("--name", required=True)
    verb.add_argument("--status", type=int, required=True)
    verb.add_argument("--seconds", type=int, required=True)
    verb.add_argument("--workers", type=int, required=True)
    verb.add_argument("--answer", required=True)
    verb.add_argument("--output", required=True)

    verb = verbs.add_parser("same")
    verb.add_argument("--store", required=True)
    verb.add_argument("--key", required=True)
    verb.add_argument("--status", type=int, required=True)
    verb.add_argument("--answer", required=True)
    verb.add_argument("--into", required=True)

    verb = verbs.add_parser("plan")
    verb.add_argument("--missing", required=True)
    verb.add_argument("--read")
    verb.add_argument("--store", required=True)
    verb.add_argument("--into", required=True)
    verb.add_argument("--part-seconds", type=int, default=PART_SECONDS)
    verb.add_argument("--most-parts", type=int, default=MOST_PARTS)

    verb = verbs.add_parser("fetch")
    verb.add_argument("--workflow", required=True)
    verb.add_argument("--lane", required=True)
    verb.add_argument("--into", required=True)

    verb = verbs.add_parser("join")
    verb.add_argument("--named", action="append", default=[])
    verb.add_argument("--into", required=True)
    verb.add_argument("sources", nargs="*")

    verb = verbs.add_parser("says")
    verb.add_argument("--named", action="append", required=True)
    verb.add_argument("--missing")
    verb.add_argument("--judged", action="append", default=[])
    verb.add_argument("--store", required=True)

    args = parser.parse_args()
    if args.verb == "key":
        print(key_of(dict(args.tool), args.argument,
                     {name: digest_of(Path(path)) for name, path in args.file}))
        return 0
    if args.verb == "read":
        record = held(Path(args.store), args.key)
        if record is None:
            return 1
        Path(args.output).write_bytes(output_of(record))
        print(f"{record['status']} {origin(record)}")
        return 0
    if args.verb == "keep":
        output = Path(args.output).read_bytes()
        put(Path(args.into), f"{args.key}.json", {
            "format": FORMAT, "key": args.key, "name": args.name, "status": args.status,
            "seconds": args.seconds, "workers": args.workers,
            "answer": Path(args.answer).read_text(encoding="utf-8"),
            "output": output.decode("utf-8", "surrogateescape"),
            "output_sha256": hashlib.sha256(output).hexdigest(), "made": made_here()})
        return 0
    if args.verb == "same":
        record = held(Path(args.store), args.key)
        if record is None:
            print(f"kept runs: {args.key} was to be made again and its record is gone")
            return 2
        now = (args.status, Path(args.answer).read_text(encoding="utf-8"))
        if now == (record["status"], record["answer"]):
            return 0
        said = (f"{origin(record)} ended with {record['status']} and said "
                f"{record['answer'].strip()!r}; run {made_here()['run']} ended with {now[0]} "
                f"and said {now[1].strip()!r}")
        put(Path(args.into), UNSOUND, {"name": record["name"], "key": args.key, "says": said})
        print(f"kept runs: {record['name']} answered otherwise than its record: {said}")
        return 1
    return {"plan": planned, "fetch": fetch, "join": join, "says": says}[args.verb](args)


if __name__ == "__main__":
    sys.exit(main())
