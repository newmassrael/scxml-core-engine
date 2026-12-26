#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What memory the compiles of the gate workspace-compiles need, and which of them
# stand together at the peak.
#
#   python3 scripts/measure_compile_peaks.py
#   python3 scripts/measure_compile_peaks.py --self-test
#
# WHY. The gate compiles the workspace in three commands so that the largest
# compiles do not stand together (scripts/gates/workspace-compiles.sh). Whether
# those of one command do is a matter of how long each takes, on how many cores,
# and no total says it: two different pairs explained the total of the one
# command there was equally well (docs/adr/0196, the amendments of 2026-12-26 on
# this gate). So this names what stands at the peak.
#
# WHAT IT RUNS. The cargo commands of the gate's own script, one after another,
# with the flags the gate library gives cargo, in one target directory of their
# own below target/ that starts empty and is removed at the end. It takes tens of
# minutes and as much memory as the gate's unit, so it is run where that unit
# would be. A compile cache of the run is left in place: where the cache answers
# for the generator's build, the report says that the run was not a cold one.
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
# kernel saw of it, which counts the files it has mapped too.
#
# It ends 3, before any compile, where it cannot read the cgroup it is in: Linux
# with cgroup v2 only.

from __future__ import annotations

import argparse
import os
import re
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
EVERY_S = 0.5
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


def commands_of(root: Path) -> list[list[str]]:
    """The cargo commands of the gate's script, its features read in."""
    script = text_of(root / GATE).replace("\\\n", " ")
    features = re.search(r"^SCE_WORKSPACE_FEATURES=(\S+)$", text_of(root / FEATURES), re.M)
    found = re.findall(r"^sce_gate_tested -- (cargo check [^|\n]*?)\s*\|\|", script, re.M)
    if not found or not features:
        raise CannotMeasure(f"no cargo check and its features were read out of {GATE} and {FEATURES}")
    return [command.replace('"$SCE_WORKSPACE_FEATURES"', features.group(1)).split()
            for command in found]


class Sampler:
    """The compilers of the cgroup `name`, whose directory is `cgroup`, and what
    the cgroup needs, one sample at a time."""

    def __init__(self, name: str, cgroup: Path, checkout: str, proc: Path = Path("/proc")):
        self.name, self.cgroup, self.checkout, self.proc = name, cgroup, checkout, proc
        # By process id and start, since an id is given again.
        self.compilers: dict[tuple[str, str], dict | None] = {}
        self.at_once = 0
        self.peak: dict | None = None

    def is_ours(self, pid: str) -> bool:
        line = next((l for l in text_of(self.proc / pid / "cgroup").splitlines()
                     if l.startswith("0::")), "")
        return f"{line[len('0::'):]}/".startswith(f"{self.name}/")

    def sample(self, now: float) -> None:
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
                    "what": what[0], "source": what[1], "first": now, "anonymous": 0, "resident": 0}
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


def report(label: str, command: list[str], sampler: Sampler, status: int, wall: float,
           cpu: float, first: bool) -> str:
    """What one command needed, as it is printed."""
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
    if first and not any(one["what"].endswith(", built") and one["source"].startswith(GENERATOR)
                         and one["source"].endswith("/lib.rs") for one in seen):
        lines.append("  NOT A COLD RUN: no compiler was seen building the generator's library, "
                     "so what that needs is not in these figures")
    return "\n".join(lines)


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


def measure(root: Path) -> int:
    name, cgroup = own_cgroup()
    commands, environment = commands_of(root), gate_environment(root)

    def cpu() -> float:
        return number_of(text_of(cgroup / "cpu.stat"), "usage_usec") / 1e6

    place = root / environment.get("CARGO_TARGET_DIR", "target")
    place.mkdir(parents=True, exist_ok=True)
    target = tempfile.mkdtemp(prefix="compile-peaks-", dir=place)
    told, status = [], 0
    child: subprocess.Popen | None = None

    def ended(number, _frame):
        if child is not None:
            child.terminate()
        sys.exit(128 + number)

    signal.signal(signal.SIGTERM, ended)
    try:
        for at, command in enumerate(commands):
            label = "abcdefgh"[at]
            print(f"compile peaks: ({label}) starts", flush=True)
            sampler, before, started = Sampler(name, cgroup, str(root)), cpu(), time.monotonic()
            # Not closed: a jobserver may be handed on by its descriptors.
            child = subprocess.Popen([*command, "--target-dir", target], cwd=root,
                                     env=environment, close_fds=False)
            while True:
                sampler.sample(time.monotonic() - started)
                try:
                    status = child.wait(timeout=EVERY_S)
                    break
                except subprocess.TimeoutExpired:
                    continue
            told.append(report(label, command, sampler, status, time.monotonic() - started,
                               cpu() - before, at == 0))
            if status:
                told.append("  it failed, so no command after it was run")
                break
    finally:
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

    # The commands are the gate's own: its last asks for every target, and the
    # features stand in each as the library of the gate's features gives them.
    commands = commands_of(root)
    features = re.search(
        r"^SCE_WORKSPACE_FEATURES=(\S+)$", text_of(root / FEATURES), re.M).group(1)
    check("--all-targets" in commands[-1], commands)
    check(all(c[:3] == ["cargo", "check", "--workspace"] and c[c.index("--features") + 1] == features
              for c in commands), commands)

    with tempfile.TemporaryDirectory() as scratch:
        empty = Path(scratch, "empty")
        empty.mkdir()
        try:
            commands_of(empty)
        except CannotMeasure:
            check(True, "")
        else:
            check(False, "a script with no cargo command gave some")

        # The samples: a cgroup and a /proc written here.
        proc, cgroup = Path(scratch, "proc"), Path(scratch, "cgroup")
        cgroup.mkdir()

        def process(pid: int, name: str, held_mb: int, call=(), born=1, group="/run/leaf"):
            home = proc / str(pid)
            home.mkdir(parents=True, exist_ok=True)
            (home / "status").write_text(
                f"Name:\t{name}\nVmHWM:\t{(held_mb + 10) * 1024} kB\nRssAnon:\t{held_mb * 1024} kB\n")
            (home / "stat").write_text(f"{pid} ({name}) S " + " ".join(
                ["0"] * 10 + ["100", "50"] + ["0"] * 6 + [str(born)] + ["0"] * 5))
            (home / "cgroup").write_text(f"0::{group}\n")
            (home / "cmdline").write_text("".join(f"{word}\0" for word in call))

        def charged(mb: int):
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
        said = report("a", ["cargo", "check"], sampler, 0, 10.0, 15.0, True)
        check("needed at most 9130 MB, at 1 s" in said and "1.5 cores" in said, said)
        check("from     1 to     1 s, peak at     1" in said, said)
        check(said.count("serde, checked") == 2 and "NOT A COLD RUN" not in said, said)
        for one in sampler.compilers.values():
            if one and one["what"] == "sce_build, built":
                one["what"] = "sce_build, listed"
        check("NOT A COLD RUN" in report("a", ["cargo"], sampler, 0, 1.0, 1.0, True), "a cached build")
        check("NOT A COLD RUN" not in report("b", ["cargo"], sampler, 0, 1.0, 1.0, False),
              "only the first command builds it")
    print(f"measure_compile_peaks self-test: {checks} checks passed")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="What memory the compiles of the gate workspace-compiles need, and which "
                    "stand together at the peak.")
    parser.add_argument("--self-test", action="store_true", help="run its own cases and no compile")
    root = Path(__file__).resolve().parent.parent
    if parser.parse_args().self_test:
        return self_test(root)
    try:
        return measure(root)
    except CannotMeasure as why:
        print(f"compile peaks: nothing was measured, and no compile was started: {why}",
              file=sys.stderr)
        return 3


if __name__ == "__main__":
    sys.exit(main())
