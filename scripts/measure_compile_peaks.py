#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What memory the compiles of the gate workspace-compiles need, which of them
# stand together at the peak, and what the gate's time goes into.
#
#   python3 scripts/measure_compile_peaks.py [--then-again] [--then-a-line-in <file>]...
#   python3 scripts/measure_compile_peaks.py --self-test
#
# WHY. The memory the gate workspace-compiles needs is that of the compiles that
# stand together at its peak (scripts/gates/workspace-compiles.sh). Which of one
# command do is a matter of how long each takes, on how many cores, and no total
# says it: two different pairs explained the total of the command equally well
# (docs/adr/0196, the amendments of 2026-12-26 on this gate). So this names what
# stands at the peak. A unit that uses two of the nine cores it was given is as
# silent: the time is that of the longest chain of
# compiles and build scripts that wait for one another, and no total names it
# either. So this names the chain, and what each build script took of the cores.
#
# WHAT IT RUNS. The cargo commands of the gate's own script, one after another,
# with the flags the gate library gives cargo, in one target directory of their
# own below target/ that starts empty and is removed at the end. It takes tens of
# minutes and as much memory as the gate's unit, so it is run where that unit
# would be. A compile cache of the run is left in place: where the cache answers
# for the generator's build, the report says that the run was not a cold one.
#
# WHAT A CHANGE COSTS. With `--then-a-line-in <file>`, once for each file, it puts
# a comment before the first line of that file when all commands have run, and runs
# them again in the same target directory: what they compile then is what a change
# there makes the workspace compile again. The line comes first and not last, since
# it moves every place in the file, which a crate gives on to those that depend on
# it, as a change of code does. The files keep their lines until the end, so that
# each round holds one change, and are then what they were.
#
# WHAT A COMPILE CACHE ANSWERS. With `--then-again`, before any such line, it
# empties the target directory and runs the commands once more with nothing
# changed, at the same path: a build script names its directory in what it writes,
# so elsewhere those crates would be others. Every compiler seen in that round, but
# for one that lists the files of a crate, is one that no cache answered.
#
# ON HOW MANY CORES. It sets none. Cargo takes its slots from the jobserver of its
# environment where there is one, whatever CARGO_BUILD_JOBS says, and a run on
# fewer cores than the gate's unit has orders the compiles otherwise. So the
# report says how many compilers ran at once, and each one's start, peak and end.
#
# WHAT IT READS, every half second. Of the cgroup the run is in, what it NEEDS:
# all that is charged to it but the clean pages of files not in use and the slab
# the kernel can take back, the figure bx reserves by (bx RFC 0010, 4.2.3). Of each
# compiler its anonymous memory, and beside it the most resident memory the
# kernel saw of it, which counts the files it has mapped too. Of each build script
# its processor time and that of the runs it started and waited for. After each
# command it reads the page cargo writes for `--timings`: when every unit started
# and ended, and whose end let it start. At the end it says what the processor time
# of all of them went into, by crate and by what was made of it, and which crate was
# compiled in one form more than once.
#
# It ends 3, before any compile, where it cannot read the cgroup it is in: Linux
# with cgroup v2 only.

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

GATE = "scripts/gates/workspace-compiles.sh"
FEATURES = "scripts/lib/workspace_features.sh"
# Where the sources of the generator are, whose crates are the largest compiles.
GENERATOR = "sce-build/"
# The page `cargo --timings` writes, below its target directory.
TIMINGS = "cargo-timings/cargo-timing.html"
EVERY_S = 0.5
# How many of what the processor time went into are named.
TOLD = 25
MB = 1024 * 1024


class CannotMeasure(Exception):
    """Nothing could be measured here, for the reason it carries."""


def text_of(path: Path) -> str:
    """The file at `path`, or nothing where it cannot be read: a process ends
    between the listing of /proc and the reading of its files."""
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def number_of(text: str, key: str) -> int:
    """The number a line of `text` gives `key` (`key 12`, `Key:   12 kB`)."""
    found = re.search(rf"^{re.escape(key)}:?\s+(\d+)", text, re.M)
    return int(found.group(1)) if found else 0


def needed(current: int, stat: str) -> tuple[int, int]:
    """`(what it needs, its anonymous memory)`, in bytes, of a cgroup whose
    memory.current is `current` and whose memory.stat is `stat`."""
    idle = number_of(stat, "inactive_file")
    unwritten = min(number_of(stat, "file_dirty") + number_of(stat, "file_writeback"), idle)
    need = current - (idle - unwritten) - number_of(stat, "slab_reclaimable")
    return max(0, need), number_of(stat, "anon") + number_of(stat, "shmem")


def compile_of(argv: list[str], checkout: str):
    """What the compiler called by `argv` compiles, `(what it is, its source)`, or
    `None` for a call that compiles nothing (`rustc -vV`)."""
    given = dict(zip(argv, argv[1:]))
    if "--crate-name" not in given:
        return None
    source = next((word for word in argv if word.endswith(".rs")), "")
    if source.startswith(checkout + "/"):
        source = source[len(checkout) + 1:]
    source = re.sub(r"^.*/registry/src/[^/]+/", "", source)
    emits = [word[len("--emit="):] for word in argv if word.startswith("--emit=")]
    emits = set(",".join(emits + [given.get("--emit", "")]).split(","))
    # A call that asks for neither lists the sources of a compile, which a
    # compile cache does before it looks one up.
    how = "built" if "link" in emits else "checked" if "metadata" in emits else "listed"
    if "--test" in argv:
        how += " with its tests"
    return f"{given['--crate-name']}, {how}", source


def features_of(argv: list[str]) -> frozenset[str]:
    """The features the compiler called by `argv` compiles its crate with."""
    return frozenset(after for word, after in zip(argv, argv[1:])
                     if word == "--cfg" and after.startswith("feature="))


def script_of(argv: list[str]):
    """The package whose build script `argv` runs, or `None`. A script that serves
    the generator's runs starts itself again with arguments
    (`serve_generator_runs`); cargo starts it with none."""
    found = re.search(r"/build/([^/]+?)(?:-[0-9a-f]{16})?/", argv[0]) if len(argv) == 1 else None
    return found and found.group(1)


def units_of(page: str) -> list[dict]:
    """The units on the page cargo writes for `--timings`, each a compile or the
    run of a build script; none where the page holds no such list."""
    found = re.search(r"UNIT_DATA = (\[.*?\]);", page, re.S)
    return json.loads(found.group(1)) if found else []


def steps_of(page: str) -> list[dict]:
    """How many units ran (`active`) and how many had all they needed and waited
    for a slot (`waiting`), from each time `t` on, as the same page says it."""
    found = re.search(r"CONCURRENCY_DATA = (\[.*?\]);", page, re.S)
    return json.loads(found.group(1)) if found else []


def mean_of(steps: list[dict], what: str, start: float, end: float) -> float:
    """`what` of `steps` on average between `start` and `end`."""
    total = 0.0
    for step, after in zip(steps, [step["t"] for step in steps[1:]] + [end]):
        total += step[what] * max(0.0, min(after, end) - max(step["t"], start))
    return total / max(end - start, 1e-9)


def long_pole(units: list[dict]) -> list[dict]:
    """The units the last of `units` waited for, and it, in the order they ran:
    each could start once the one before it had ended, or had its metadata
    written. Cargo names a unit under the one that was the last it needed."""
    freed_by = {freed: unit for unit in units
                for freed in unit["unblocked_units"] + unit["unblocked_rmeta_units"]}
    at = max(units, key=lambda unit: unit["start"] + unit["duration"], default=None)
    pole: list[dict] = []
    while at is not None:
        pole.insert(0, at)
        at = freed_by.get(at["i"])
    return pole


def commands_of(root: Path) -> list[list[str]]:
    """The cargo commands of the gate's script, its features read in."""
    script = text_of(root / GATE).replace("\\\n", " ")
    features = re.search(r"^SCE_WORKSPACE_FEATURES=(\S+)$", text_of(root / FEATURES), re.M)
    found = re.findall(r"^sce_gate_tested -- (cargo check [^|\n]*?)\s*\|\|", script, re.M)
    if not found or not features:
        raise CannotMeasure(f"no cargo check and its features were read out of {GATE} and {FEATURES}")
    return [shlex.split(command.replace('"$SCE_WORKSPACE_FEATURES"', features.group(1)))
            for command in found]


class Sampler:
    """The compilers of the cgroup `name`, whose directory is `cgroup`, and what
    the cgroup needs, one sample at a time."""

    def __init__(self, name: str, cgroup: Path, checkout: str, proc: Path = Path("/proc")):
        self.name, self.cgroup, self.checkout, self.proc = name, cgroup, checkout, proc
        # By process id and start, since an id is given again.
        self.compilers: dict[tuple[str, str], dict | None] = {}
        self.scripts: dict[tuple[str, str], dict | None] = {}
        self.at_once = 0
        self.peak: dict | None = None
        # The processor time of the cgroup, by the time of each sample.
        self.used: list[tuple[float, float]] = []

    def cores(self, start: float, end: float) -> float:
        """The cores used on average between the samples nearest to `start` and
        `end`."""
        (since, before), (until, after) = (
            min(self.used, key=lambda sample: abs(sample[0] - at)) for at in (start, end))
        return (after - before) / max(until - since, 1e-9)

    def is_ours(self, pid: str) -> bool:
        line = next((l for l in text_of(self.proc / pid / "cgroup").splitlines()
                     if l.startswith("0::")), "")
        return f"{line[len('0::'):]}/".startswith(f"{self.name}/")

    def sample(self, now: float) -> None:
        self.used.append((now, number_of(text_of(self.cgroup / "cpu.stat"), "usage_usec") / 1e6))
        need, anonymous = needed(int(text_of(self.cgroup / "memory.current") or 0),
                                 text_of(self.cgroup / "memory.stat"))
        standing: list[tuple[int, str]] = []
        others: dict[str, int] = {}
        for pid in filter(str.isdigit, os.listdir(self.proc)):
            status = text_of(self.proc / pid / "status")
            held = number_of(status, "RssAnon") * 1024
            stat = text_of(self.proc / pid / "stat").rpartition(")")[2].split()
            if not held or len(stat) < 20 or not self.is_ours(pid):
                continue
            named = re.search(r"^Name:\s+(.*)$", status, re.M)
            program, key = named.group(1) if named else "?", (pid, stat[19])
            if program == "rustc" and key not in self.compilers:
                call = text_of(self.proc / pid / "cmdline").split("\0")[:-1]
                what = compile_of(call, self.checkout)
                self.compilers[key] = what and {
                    "what": what[0], "source": what[1], "features": features_of(call), "first": now,
                    "anonymous": 0, "resident": 0}
            if program.startswith(("build-script", "build_script")):
                if key not in self.scripts:
                    package = script_of(text_of(self.proc / pid / "cmdline").split("\0")[:-1])
                    self.scripts[key] = package and {"package": package, "first": now}
                if script := self.scripts[key]:
                    script["last"] = now
                    # Its own and that of the children it waited for.
                    script["cpu"] = sum(map(int, stat[11:15])) / os.sysconf("SC_CLK_TCK")
            one = self.compilers.get(key)
            if one is None:
                others[program] = others.get(program, 0) + held
                continue
            one["last"] = now
            one["cpu"] = (int(stat[11]) + int(stat[12])) / os.sysconf("SC_CLK_TCK")
            one["resident"] = max(one["resident"], number_of(status, "VmHWM") * 1024)
            if held > one["anonymous"]:
                one["anonymous"], one["at"] = held, now
            standing.append((held, f"{one['what']} ({one['source']})"))
        self.at_once = max(self.at_once, len(standing))
        if self.peak is None or need > self.peak["need"]:
            self.peak = {"need": need, "anonymous": anonymous, "at": now,
                         "standing": sorted(standing, reverse=True),
                         "others": sorted(((held, name) for name, held in others.items()),
                                          reverse=True)[:4]}

    def largest(self) -> list[dict]:
        return sorted((one for one in self.compilers.values() if one),
                      key=lambda one: -one["anonymous"])

    def longest_scripts(self) -> list[dict]:
        return sorted((one for one in self.scripts.values() if one),
                      key=lambda one: one["first"] - one["last"])


def report(label: str, command: list[str], sampler: Sampler, status: int, wall: float,
           cpu: float, first: bool, page: str) -> str:
    """What one command needed and what its time went into, as it is printed."""
    peak, seen = sampler.peak, sampler.largest()

    def told(one: dict) -> str:
        return (f"    {one['anonymous'] // MB:6} MB (resident {one['resident'] // MB:6})  "
                f"from {one['first']:5.0f} to {one['last']:5.0f} s, peak at {one['at']:5.0f}, "
                f"CPU {one['cpu']:5.0f} s  {one['what']} ({one['source']})")

    lines = [f"({label}) {' '.join(command)}",
             f"  ended {status} after {wall:.0f} s; CPU {cpu:.0f} s, {cpu / max(wall, 1e-9):.1f} "
             f"cores on average",
             f"  the run needed at most {peak['need'] // MB} MB, at {peak['at']:.0f} s "
             f"(anonymous then {peak['anonymous'] // MB} MB)",
             f"  {len(seen)} compiles seen, at most {sampler.at_once} at once; standing at that moment:"]
    lines += [f"    {held // MB:6} MB  {what}" for held, what in peak["standing"]] or ["    no compile"]
    lines += [f"    {held // MB:6} MB  other: {name}" for held, name in peak["others"]]
    lines += ["  the largest compiles:"] + [told(one) for one in seen[:5]]
    lines += ["  the largest outside the generator:"]
    lines += [told(one) for one in seen if not one["source"].startswith(GENERATOR)][:5]
    steps = steps_of(page)
    if steps:
        lines += ["  each tenth of the time: units at once, units that waited for a slot, cores used:"]
        for tenth in range(10):
            start, end = wall * tenth / 10, wall * (tenth + 1) / 10
            lines += [f"    from {start:5.0f} to {end:5.0f} s  "
                      f"{mean_of(steps, 'active', start, end):5.1f} at once  "
                      f"{mean_of(steps, 'waiting', start, end):6.1f} waiting  "
                      f"{sampler.cores(start, end):5.1f} cores"]
    pole = long_pole(units_of(page))
    long = [unit for unit in pole if unit["duration"] >= 1]
    lines += [f"  the longest chain, each waiting for the one before it ({len(pole) - len(long)} "
              f"under a second left out):" if pole else
              "  it compiled nothing" if page else "  cargo left no page of its timings"]
    lines += [f"    from {unit['start']:5.0f} to {unit['start'] + unit['duration']:5.0f} s  "
              f"{unit['name']}{unit['target']}" for unit in long]
    lines += ["  the longest build scripts:"]
    lines += [f"    from {one['first']:5.0f} to {one['last']:5.0f} s, CPU {one['cpu']:5.0f} s with "
              f"what it started  {one['package']}" for one in sampler.longest_scripts()[:8]]
    if first and not any(one["what"].endswith(", built") and one["source"].startswith(GENERATOR)
                         and one["source"].endswith("/lib.rs") for one in seen):
        lines.append("  NOT A COLD RUN: no compiler was seen building the generator's library, "
                     "so what that needs is not in these figures")
    return "\n".join(lines)


def spent(samplers: list[Sampler], cpu: float) -> str:
    """What the processor time `cpu` of the commands `samplers` sampled went into,
    the largest of it: the compiles of a crate in one form together, and the runs
    of a build script. A crate compiled more than once in one form is compiled
    under several sets of features, or as a host's crate beside the target's, or
    again: how many times and under how many sets is said beside it."""
    into: dict[str, dict] = {}
    for sampler in samplers:
        for one in filter(None, sampler.compilers.values()):
            held = into.setdefault(f"{one['what']} ({one['source']})",
                                   {"cpu": 0.0, "times": 0, "features": set()})
            held["cpu"] += one["cpu"]
            held["times"] += 1
            held["features"].add(one["features"])
        for one in filter(None, sampler.scripts.values()):
            held = into.setdefault(f"{one['package']}, its build script with what it started",
                                   {"cpu": 0.0, "times": 0, "features": set()})
            held["cpu"] += one["cpu"]
            held["times"] += 1
    ranked = sorted(into.items(), key=lambda entry: (-entry[1]["cpu"], entry[0]))
    lines = [f"what {cpu:.0f} s of processor time went into, the {min(TOLD, len(ranked))} largest "
             f"of {len(ranked)}:"]
    for what, held in ranked[:TOLD]:
        sets = len(held["features"])
        lines.append(f"  {held['cpu']:6.0f} s  {what}"
                     + (f", {held['times']} times" if held["times"] > 1 else "")
                     + (f" under {sets} sets of features" if sets > 1 else ""))
    seen = sum(held["cpu"] for held in into.values())
    lines += [f"  {seen - sum(held['cpu'] for _, held in ranked[:TOLD]):6.0f} s  the others",
              f"  {max(0.0, cpu - seen):6.0f} s  in no sample: cargo, the compile cache and what ended "
              f"within {EVERY_S:g} s"]
    return "\n".join(lines)


class LinesAdded:
    """The files a line was put before the first of, given back at the end."""

    def __init__(self, root: Path):
        self.root, self.held = root, {}

    def add(self, file: str) -> None:
        text = (self.root / file).read_bytes()
        self.held.setdefault(file, text)
        (self.root / file).write_bytes(b"// One line more.\n" + text)

    def take_back(self) -> None:
        for file, text in self.held.items():
            (self.root / file).write_bytes(text)


def own_cgroup() -> tuple[str, Path]:
    """The cgroup this run is in, by name and by directory."""
    line = next((l for l in text_of(Path("/proc/self/cgroup")).splitlines()
                 if l.startswith("0::")), "")
    name = line[len("0::"):].rstrip("/")
    directory = Path(f"/sys/fs/cgroup{name}")
    if not line or not all(text_of(directory / file) for file in
                           ("memory.current", "memory.stat", "cpu.stat")):
        raise CannotMeasure(f"the cgroup of this run ({line or 'none named'}) cannot be read")
    return name, directory


def gate_environment(root: Path) -> dict[str, str]:
    """This environment with the flags the gate library gives cargo."""
    sourced = subprocess.run(
        ["bash", "-c", "set -e; source scripts/lib/reproducible_paths.sh; "
         "source scripts/lib/rust_warnings.sh; exec env -0"],
        cwd=root, stdout=subprocess.PIPE, check=True).stdout.decode()
    return dict(entry.split("=", 1) for entry in sourced.split("\0") if "=" in entry)


def rounds_of(again: bool, changed: list[str]) -> list[tuple[str, str | None]]:
    """What a run measures, in order: for each round what is said of it, nothing
    of the first, and the file a line is put in before it. A round that is told of
    and names no file starts from an empty target directory."""
    return ([("", None)] + ([("AGAIN, FROM AN EMPTY TARGET DIRECTORY", None)] if again else [])
            + [(f"AFTER A LINE IN {file}", file) for file in changed])


def emptied(target: str) -> None:
    """The directory `target` with nothing in it."""
    shutil.rmtree(target)
    os.mkdir(target)


def measure(root: Path, changed: list[str], again: bool = False) -> int:
    name, cgroup = own_cgroup()
    commands, environment = commands_of(root), gate_environment(root)
    for file in changed:
        if not (file.endswith(".rs") and (root / file).is_file()):
            raise CannotMeasure(f"{file} is no Rust source of the checkout, so no line can be put in it")

    def cpu() -> float:
        return number_of(text_of(cgroup / "cpu.stat"), "usage_usec") / 1e6

    place = root / environment.get("CARGO_TARGET_DIR", "target")
    place.mkdir(parents=True, exist_ok=True)
    target = tempfile.mkdtemp(prefix="compile-peaks-", dir=place)
    told, status, lines = [], 0, LinesAdded(root)
    child: subprocess.Popen | None = None

    def ended(number, _frame):
        if child is not None:
            child.terminate()
        sys.exit(128 + number)

    signal.signal(signal.SIGTERM, ended)
    try:
        for heading, file in rounds_of(again, changed):
            samplers, began = [], cpu()
            if heading:
                told.append(heading)
            if file is not None:
                lines.add(file)
            elif heading:
                emptied(target)
                began = cpu()
            for at, command in enumerate(commands):
                label = "abcdefgh"[at]
                print(f"compile peaks: ({label}) starts" + (f": {heading}" if heading else ""),
                      flush=True)
                sampler, before, started = Sampler(name, cgroup, str(root)), cpu(), time.monotonic()
                samplers.append(sampler)
                # Not closed: a jobserver may be handed on by its descriptors.
                child = subprocess.Popen([*command, "--timings", "--target-dir", target], cwd=root,
                                         env=environment, close_fds=False)
                while True:
                    sampler.sample(time.monotonic() - started)
                    try:
                        status = child.wait(timeout=EVERY_S)
                        break
                    except subprocess.TimeoutExpired:
                        continue
                wall, page = time.monotonic() - started, Path(target, TIMINGS)
                told.append(report(label, command, sampler, status, wall, cpu() - before,
                                   not heading and at == 0, text_of(page)))
                # The next command writes its own, and one it did not write is not read as it.
                page.unlink(missing_ok=True)
                if status:
                    break
            told.append(spent(samplers, cpu() - began))
            if status:
                told.append("  the last command failed, so none after it was run")
                break
    finally:
        lines.take_back()
        shutil.rmtree(target, ignore_errors=True)
    print("\n" + "\n".join(told), flush=True)
    return 1 if status else 0


def self_test(root: Path) -> int:
    checks = 0

    def check(held: bool, what: object) -> None:
        nonlocal checks
        checks += 1
        if not held:
            raise AssertionError(what)

    # What a cgroup needs: without the clean idle file pages and the slab the
    # kernel takes back, with the pages not written yet, which it does not.
    stat = "anon 500\nfile 400\nshmem 5\ninactive_file 300\nactive_file 100\n" \
           "file_dirty 50\nfile_writeback 20\nslab_reclaimable 10\n"
    check(needed(1000, stat) == (760, 505), needed(1000, stat))
    check(needed(1000, stat.replace("file_dirty 50", "file_dirty 9000"))[0] == 990,
          "more unwritten than idle pages")
    check(needed(100, stat)[0] == 0, "never under nothing")

    # What a compiler compiles, in each form of a crate.
    library = ["rustc", "--crate-name", "sce_build", "--edition=2021", "/w/sce-build/src/lib.rs",
               "--crate-type", "lib"]
    for more, what in (
            (["--emit=dep-info,metadata,link"], "sce_build, built"),
            (["--emit=dep-info,metadata"], "sce_build, checked"),
            (["--emit=dep-info,metadata", "--test"], "sce_build, checked with its tests"),
            (["--emit", "dep-info"], "sce_build, listed")):
        got = compile_of(library + more, "/w")
        check(got == (what, "sce-build/src/lib.rs"), got)
    check(compile_of(["rustc", "-vV"], "/w") is None, "a question compiles nothing")
    got = compile_of(["rustc", "--crate-name", "serde", "--emit=metadata",
                      "/h/.cargo/registry/src/index-1/serde-1.0.0/src/lib.rs"], "/w")
    check(got == ("serde, checked", "serde-1.0.0/src/lib.rs"), got)

    # What a build script is of: cargo's two places for one, and none for the
    # run of the generator a script starts itself again for.
    for argv, package in (
            (["/w/t/debug/build/sce-rust-tests-0123456789abcdef/build-script-build"], "sce-rust-tests"),
            (["/w/t/debug/build/sce-specs/0123456789abcdef/out/build-script-build"], "sce-specs"),
            (["/w/t/debug/build/sce-specs/0123456789abcdef/out/build-script-build", "generate"], None),
            ([], None)):
        check(script_of(argv) == package, (argv, script_of(argv)))

    # The chain: by whose end, or whose metadata, let a unit start, and not by
    # what is longest or merely ended before. `c` is no part of it.
    def unit(i: int, name: str, start: float, duration: float, freed=(), by_metadata=()) -> dict:
        return {"i": i, "name": name, "target": " (check)", "start": start, "duration": duration,
                "unblocked_units": list(freed), "unblocked_rmeta_units": list(by_metadata)}

    units = [unit(3, "c", 0.0, 90.0), unit(1, "a", 0.0, 5.0, by_metadata=[2]),
             unit(4, "d", 60.5, 40.0), unit(2, "b", 4.0, 56.0, freed=[4]), unit(5, "e", 0.0, 0.2, freed=[1])]
    steps = [{"t": 0.0, "active": 1, "waiting": 0}, {"t": 10.0, "active": 4, "waiting": 6},
             {"t": 30.0, "active": 2, "waiting": 0}]
    page = f"<script>\nconst UNIT_DATA = {json.dumps(units, indent=2)};\n" \
           f"const CONCURRENCY_DATA = {json.dumps(steps, indent=2)};\nconst CPU_USAGE = [];\n"
    check([one["name"] for one in long_pole(units_of(page))] == ["e", "a", "b", "d"], long_pole(units))
    check(units_of("no page") == steps_of("no page") == long_pole([]) == [],
          "a page that is not there names nothing")
    check([mean_of(steps_of(page), what, 5.0, 45.0) for what in ("active", "waiting")]
          == [(5 + 80 + 30) / 40, 120 / 40], "a mean is over the time each step held")

    # The commands are the gate's own: its first asks for every target and no other
    # does, and the features stand in each as the library of the gate's features
    # gives them.
    commands = commands_of(root)
    features = re.search(
        r"^SCE_WORKSPACE_FEATURES=(\S+)$", text_of(root / FEATURES), re.M).group(1)
    check(["--all-targets" in c for c in commands] == [True] + [False] * (len(commands) - 1), commands)
    check(all(c[:2] == ["cargo", "check"] and "--workspace" in c
              and c[c.index("--features") + 1] == features for c in commands), commands)

    with tempfile.TemporaryDirectory() as scratch:
        empty = Path(scratch, "empty")
        empty.mkdir()
        try:
            commands_of(empty)
        except CannotMeasure:
            check(True, "")
        else:
            check(False, "a script with no cargo command gave some")

        # What the shell quotes reaches cargo without its quotes.
        for file, text in ((GATE, "sce_gate_tested -- cargo check --config 'build.warnings=\"warn\"' || true\n"),
                           (FEATURES, "SCE_WORKSPACE_FEATURES=cli\n")):
            Path(empty, file).parent.mkdir(parents=True, exist_ok=True)
            Path(empty, file).write_text(text)
        check(commands_of(empty) == [["cargo", "check", "--config", 'build.warnings="warn"']],
              commands_of(empty))

        # A line before the first of a file, twice of one file, and each file back.
        for name in ("a.rs", "b.rs"):
            Path(scratch, name).write_text("//! text\n")
        lines = LinesAdded(Path(scratch))
        for name in ("a.rs", "b.rs", "a.rs"):
            lines.add(name)
        check(Path(scratch, "a.rs").read_text() == "// One line more.\n" * 2 + "//! text\n",
              "a line for each change")
        lines.take_back()
        check([Path(scratch, name).read_text() for name in ("a.rs", "b.rs")] == ["//! text\n"] * 2,
              "a file kept its line")

        # The rounds: nothing is said of the first, and the one that changes
        # nothing comes before every line, in a target directory emptied for it.
        check(rounds_of(False, []) == [("", None)], rounds_of(False, []))
        check([file for _, file in rounds_of(True, ["a.rs", "b.rs"])] == [None, None, "a.rs", "b.rs"]
              and rounds_of(True, [])[1][0].startswith("AGAIN"), rounds_of(True, ["a.rs"]))
        target = Path(scratch, "target")
        Path(target, "debug").mkdir(parents=True)
        Path(target, "debug", "made").write_text("before")
        emptied(str(target))
        check(target.is_dir() and not any(target.iterdir()), "a round began with what stood there")

        # The samples: a cgroup and a /proc written here.
        proc, cgroup = Path(scratch, "proc"), Path(scratch, "cgroup")
        cgroup.mkdir()

        def process(pid: int, name: str, held_mb: int, call=(), born=1, group="/run/leaf",
                    waited_for=0):
            home = proc / str(pid)
            home.mkdir(parents=True, exist_ok=True)
            (home / "status").write_text(
                f"Name:\t{name}\nVmHWM:\t{(held_mb + 10) * 1024} kB\nRssAnon:\t{held_mb * 1024} kB\n")
            (home / "stat").write_text(f"{pid} ({name}) S " + " ".join(
                ["0"] * 10 + ["100", "50", str(waited_for), "0"] + ["0"] * 4 + [str(born)]
                + ["0"] * 5))
            (home / "cgroup").write_text(f"0::{group}\n")
            (home / "cmdline").write_text("".join(f"{word}\0" for word in call))

        def charged(mb: int, used_s=0.0):
            (cgroup / "cpu.stat").write_text(f"usage_usec {int(used_s * 1e6)}\n")
            (cgroup / "memory.current").write_text(f"{mb * MB}\n")
            (cgroup / "memory.stat").write_text(f"anon {mb * MB}\n")

        sampler = Sampler("/run", cgroup, "/w", proc)
        built = library + ["--emit=dep-info,metadata,link"]
        checked = library + ["--emit=dep-info,metadata"]
        process(1, "cargo", 100)
        process(10, "rustc", 5000, built)
        process(11, "rustc", 4000, checked)
        process(12, "rustc", 900, checked, group="/runner/other")
        process(13, "rustc", 30, ["rustc", "-vV"])
        charged(9130)
        sampler.sample(1.0)
        # The check has ended, and its process id is given to another compile.
        process(10, "rustc", 8000, built)
        process(11, "rustc", 300, ["rustc", "--crate-name", "serde", "--emit=metadata",
                                   "/r/registry/src/i/serde-1.0.0/src/lib.rs"], born=2)
        charged(8430)
        sampler.sample(2.0)
        check(sampler.at_once == 2, f"another cgroup's compiler was counted: {sampler.at_once}")
        check(sampler.peak["need"] == 9130 * MB and sampler.peak["at"] == 1.0, sampler.peak)
        check([held // MB for held, _ in sampler.peak["standing"]] == [5000, 4000],
              f"what stands at the peak is what stood then: {sampler.peak['standing']}")
        check(sampler.peak["others"] == [(100 * MB, "cargo"), (30 * MB, "rustc")],
              sampler.peak["others"])
        largest = [(one["what"], one["anonymous"] // MB, one["at"]) for one in sampler.largest()]
        check(largest == [("sce_build, built", 8000, 2.0), ("sce_build, checked", 4000, 1.0),
                          ("serde, checked", 300, 2.0)], largest)

        # The report: what stood at the peak, the times by which two compiles
        # are seen to overlap, and a run whose largest build a cache answered.
        said = report("a", ["cargo", "check"], sampler, 0, 10.0, 15.0, True, "")
        check("needed at most 9130 MB, at 1 s" in said and "1.5 cores" in said, said)
        check("from     1 to     1 s, peak at     1" in said, said)
        check(said.count("serde, checked") == 2 and "NOT A COLD RUN" not in said, said)
        for one in sampler.compilers.values():
            if one and one["what"] == "sce_build, built":
                one["what"] = "sce_build, listed"
        check("NOT A COLD RUN" in report("a", ["cargo"], sampler, 0, 1.0, 1.0, True, ""),
              "a cached build")
        check("NOT A COLD RUN" not in report("b", ["cargo"], sampler, 0, 1.0, 1.0, False, ""),
              "only the first command builds it")

        # What the time went into: the chain without what took under a second, and
        # each build script with the processor time of the runs it waited for,
        # which are no build scripts of their own.
        hertz = os.sysconf("SC_CLK_TCK")
        script = "/w/t/debug/build/sce-specs-0123456789abcdef/build-script-build"
        process(20, "build-script-bu", 50, [script], waited_for=30 * hertz - 150)
        process(21, "build-script-bu", 90, [script, "--reads", "r", "generate"])
        charged(100, used_s=4.0)
        sampler.sample(3.0)
        charged(100, used_s=34.0)
        sampler.sample(9.0)
        check(sampler.cores(3.4, 60.0) == 5.0, sampler.used)
        said = report("c", ["cargo"], sampler, 0, 100.0, 1.0, False, page)
        check("    from    10 to    20 s    4.0 at once     6.0 waiting" in said, said)
        check("(1 under a second left out):\n    from     0 to     5 s  a (check)\n"
              "    from     4 to    60 s  b (check)\n    from    60 to   100 s  d (check)\n" in said, said)
        check("from     3 to     9 s, CPU    30 s with what it started  sce-specs" in said
              and said.count("sce-specs") == 1, said)
        # What it all went into: one form of a crate is one line whatever the
        # features it is compiled with, and what no sample saw is said apart.
        for pid, features in ((30, "a"), (31, "b")):
            process(pid, "rustc", 40, [*checked, "--cfg", f'feature="{features}"', "--cfg", "test"])
        other = Sampler("/run", cgroup, "/w", proc)
        other.sample(1.0)
        said = spent([other], 100.0)
        check(" s  sce_build, checked (sce-build/src/lib.rs), 2 times under 2 sets of features\n" in said,
              said)
        check("\n      30 s  sce-specs, its build script with what it started\n" in said, said)
        check(re.search(r"^ +\d+ s  in no sample: ", said, re.M) is not None, said)
        check(features_of(["rustc", "--cfg", 'feature="std"', "--cfg", "test"])
              == {'feature="std"'}, "a cfg that is no feature")
        check("cargo left no page of its timings" in report("c", ["cargo"], sampler, 0, 1.0, 1.0,
                                                            False, ""), "no page was read")
        idle = 'const UNIT_DATA = [];\nconst CONCURRENCY_DATA = [{"t": 0.0, "active": 0, "waiting": 0}];\n'
        check("it compiled nothing" in report("d", ["cargo"], sampler, 0, 1.0, 1.0, False, idle),
              "a command whose compiles were all kept")
    print(f"measure_compile_peaks self-test: {checks} checks passed")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="What memory the compiles of the gate workspace-compiles need, which stand "
                    "together at the peak, and what the gate's time goes into.")
    parser.add_argument("--self-test", action="store_true", help="run its own cases and no compile")
    parser.add_argument("--then-again", action="store_true",
                        help="when all commands have run, empty the target directory and run them "
                             "once more with nothing changed: what a compile cache does not answer")
    parser.add_argument("--then-a-line-in", action="append", default=[], metavar="FILE",
                        help="when all commands have run, put a line in FILE, a Rust source by its "
                             "path from the root, and run them again; once for each FILE, in order")
    root = Path(__file__).resolve().parent.parent
    given = parser.parse_args()
    if given.self_test:
        return self_test(root)
    try:
        return measure(root, given.then_a_line_in, given.then_again)
    except CannotMeasure as why:
        print(f"compile peaks: nothing was measured, and no compile was started: {why}",
              file=sys.stderr)
        return 3


if __name__ == "__main__":
    sys.exit(main())
