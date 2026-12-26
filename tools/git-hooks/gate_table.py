#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The gate table as the run of a gate reads it: one entry per gate, each a
# file of its own under `tools/git-hooks/gates/`, read by its slug, and the
# derivations the runner asks of the gates it runs (their dependency closure
# and order, where each runs, the part a shard runs).
#
# ── One file per gate ─────────────────────────────────────────────
#
# bx keeps a unit's verdict under the trace of what its run read (bx RFC 0084),
# so a file the run reads whole is a file whose every change starts the unit
# again. Until this file existed the runner answered each of those questions
# by loading `gate_registry.py` whole: the closure and the order, the
# placement and the submodule preflight each ran it, and every unit read
# 9257 lines of selection, plan, self-test and cost bookkeeping to learn a few
# fields of its own gate (traced 2026-11-25 with Python's audit hook, three
# gates: every step of every unit opened the registry and listed its
# directory or the root). bx measured the registry changing in 20 of 231
# landings, so no unit could keep a verdict across more than 91% of them
# whatever its gate reads; 97 of the 121 commits that touched the registry
# from 2026-10-25 to 2026-11-25 changed an entry, nearly always one.
#
# So the entries are data, apart from the code. A gate's entry is
# `tools/git-hooks/gates/<slug>.py`: one Python literal, a dict, with the
# reasons for its values as comments beside them. It is read by
# `read_entry`, which evaluates literals and the names in
# `ENTRY_NAMES` and refuses anything else, so an entry runs no code and
# names nothing this file does not define. A unit's run reads the runner,
# this file and the entries of the gates it runs;
# `a-gate-run-reads-its-own-entries` in the registry's self-test traces it
# doing so. The selection of the gates a change
# reaches, the plan, the self-test and the measured costs' bookkeeping stay in
# `gate_registry.py`, which the hooks and a run that chooses its gates or
# plans them ask, and which loads every entry through `load_table`.
#
# The runner asks (`scripts/gate`):
#   gate_table.py order <slug>...        the named gates and what they depend
#                                        on, in run order
#   gate_table.py placement <slug>...    where each gate of a run in that
#                                        order runs, 'host <slug>' or
#                                        'container <slug> <containerfile>'
#   gate_table.py shard-env <slug>       the variable the gate reads its part
#                                        from, or nothing
#   gate_table.py container-env <slug>   the variables a gate in an image is
#                                        handed from its lane, one a line
#   gate_table.py container-options <slug>
#                                        what the image is started with beyond
#                                        what every gate's is, one argument of
#                                        `docker run` a line
#   gate_table.py uses <slug>            the actions of bx.toml whose products a
#                                        unit of the gate is given, one a line
#
# A gate's own script asks (`sce_gate_requires_subject` in scripts/gates/lib.sh):
#   gate_table.py nothing-to-judge <slug>
#                                        why the gate has nothing to judge in
#                                        this environment, or nothing
#
# The push hook asks (`run_gates` in prepush-gates.sh):
#   gate_table.py given                  the variables of this environment that
#                                        name what some gate judges and that its
#                                        unit is given, one a line
#
# Run with `python3 -I`: no directory goes on `sys.path`, so the
# interpreter lists neither this directory nor the working one to import the
# standard library, and the run reads the files named above and no others.

from __future__ import annotations

import ast
import functools
import os
import re
import sys
import types
from collections.abc import Mapping
from pathlib import Path

# One module under one name, however it was started: as the runner's
# program (`__main__`), or loaded by the registry. `trigger_globs.py`
# imports from it by this name, and finds it here without reading a file.
sys.modules.setdefault("gate_table", sys.modules[__name__])

HERE = Path(__file__).resolve().parent

# Where the entries are, and the same directory as a repository path: the
# input a unit's key names for each gate it runs (`entry_input`).
ENTRIES = HERE / "gates"
ENTRIES_INPUT = "tools/git-hooks/gates"

# The shape of a slug, which is the name of the entry's file and of the
# gate's script. A name of any other shape names no entry, so a slug can
# never reach outside the entries' directory.
SLUG = re.compile(r"^[a-z0-9][a-z0-9-]*$")


def sibling(name: str) -> types.ModuleType:
    """The module `<name>.py` beside this file, compiled from its source.

    Not imported: an import looks for a cached compilation under
    `__pycache__/`, which no unit's inputs name, and writes one. Each
    module is loaded once per process and kept under its name, so a second
    caller and an `import` of it find the same one.
    """
    if name in sys.modules:
        return sys.modules[name]
    path = HERE / f"{name}.py"
    module = types.ModuleType(name)
    module.__file__ = str(path)
    sys.modules[name] = module
    try:
        exec(compile(path.read_text(encoding="utf-8"), str(path), "exec"),
             module.__dict__)
    except BaseException:
        del sys.modules[name]
        raise
    return module


# `parallelism` is how many processes one run of the gate's OWN script can keep
# busy; a unit asks bx for the largest figure among the gates it runs
# (`parallelism` on a plan line, bx RFC 0004 section 6, named `cores` before bx
# RFC 0081 4.8 renamed it). It is the upper end of the job slots a unit is
# given in its batch: its own jobserver and `BX_GRANT_CORES` (bx RFC 0062,
# 4.5), which `scripts/lib/sce_build_jobs.sh` hands to the builds. Admission
# counts no cores (bx RFC 0081): a busy machine shares its cores by weight, and
# the figure caps what the unit's builds start, not what it may take from
# another run. bx does not learn a unit's figure (bx RFC 0062, 7), so the figure
# here is the whole of what the unit is given. A unit that named none
# was given one slot. MEASURED 2026-11-21: in a landing whose units named
# none, a unit's run was given one core and used 1.3 on average, one unit was
# still running after 7547s, and the landing's judge reached its four-hour
# deadline three times without a verdict.
#
# Every figure is the one of its class, as `peak_gb`'s are until a run is
# read: `PARALLELISM_COMPILE` for a gate that compiles, `PARALLELISM_SCRIPT` for a script
# that runs built tools over the tree. Eight is the core count of the smallest
# build machines the fleet has: a compiling unit is given all of one of those
# and a share of a larger one. A tree build parallelises past eight, but a
# floor above a machine's cores is capped there, and on a busy machine the
# floor is a weight the kernel shares, not cores taken from another run.
PARALLELISM_COMPILE = 8
PARALLELISM_SCRIPT = 1

# The memory, in GiB, a build of the generator (`builds: ["sce-codegen"]`)
# takes at its peak when it compiles from a cold target, and so the `peak_gb`
# of every gate that runs one: `codegen-build`, and a gate whose own script
# builds it again. A unit asks bx for the largest `peak_gb` of the gates it
# runs (`unit_peak_gb` in gate_registry.py), so every gate that depends on
# `codegen-build` asks for at least this, whatever its own script takes. A
# cold target is no exception on a build machine: a gate in an image builds
# the generator again in a target of its own (`target/gate-containers/<slug>`,
# `gate_in_container` in scripts/gate), cold wherever that gate has not run.
# MEASURED (bx peaks.tsv, the unit `codegen-build` of the set `prepush`, eight
# job slots): 9.2 GiB committed (9.4 GiB memory.peak) on 2026-12-11 and 9.7
# GiB committed (10.4 GiB memory.peak) on 2026-12-21, each after a first run
# of the unit had ended at its own limit, at 8.0 and at 7.2 GiB. Twelve is the
# larger committed reading with the quarter bx asks above a measured peak (bx
# RFC 0010, 4.2). Until 2026-12-22 the figure was 5, read off one build of
# 2026-11-04 (4.98 GB), and in landing item 974 the units of
# `formal-isolation` and `formal-parse`, each asking for the 5 of the largest
# figure it runs, ran out of memory while the cold build in their image ran:
# the first reached its four-hour deadline, and the second was starved. Both
# readings are of `codegen-build`, which runs in no image. An image was not
# handed bx's build settings until 2026-12-25, and the build there took more:
# `formal-isolation` of landing item 1026 held 19.2 GiB of anonymous memory.
# With them (`BUILD_ENV` in scripts/gate) the two are one build.
PEAK_GENERATOR_BUILD = 12

# A gate whose entry says `"inputs": INPUTS_ARE_TRIGGERS` is keyed on its
# trigger globs (`gate_triggers`): the same derivation that decides whether a
# change selects the gate decides which changes its kept pass outlives (ADR
# 0120, D2). A gate a change does not select is one the change cannot affect,
# so a key over the same globs is that claim restated, and bx tests it: a run
# in the copy that reads outside the globs is "could not measure" (bx RFC 0020
# 5.2), which is also a file the selection was missing. A gate takes the value
# once `bx --checks prepush --learn <slug>` has shown its reads inside its
# triggers; until then it keeps `None` and costs nothing it did not cost.
# A gate that names a shared build (`builds`), or the script whose cargo
# commands it runs (`cargo_run_by`), is keyed as well on what cargo reads for
# those without compiling it (`gate_reads`, "What a build reads that does not
# select it"), which changes no verdict and so selects nothing.
INPUTS_ARE_TRIGGERS = "triggers"

# A gate whose entry says `"inputs": INPUTS_ARE_READS` is keyed on what its
# run reads as the registry derives it from the script or the program the
# entry names (`gate_reads`; "What a gate's own script reads" and "What a
# gate's program says it reads" in trigger_globs.py), with the listings in
# its `lists`, and not on its triggers. It is for a gate whose
# trigger is wider than what it reads: one its workflow starts on every push,
# whose catch-all as a key would be the whole tree. What is derived selects
# nothing, as what a build reads beside its sources selects nothing. A
# derivation that cannot be read, or that names nothing, is the whole tree: a
# key narrower than what the unit reads would let a pass outlive a change to
# the part left out, and bx would run the unit in a copy that lacks it.
INPUTS_ARE_READS = "reads"

# The names of an entry that say where a gate's reads are derived from
# (`reads_of` in trigger_globs.py, whose `READS_DERIVED_FROM` holds how each
# but `builds` is). A key is refused to a gate that has one and is given no
# reads (`gate_inputs`): it would leave out what they read.
NAMES_READS = ("builds", "searched_by", "reads_declared_by", "cargo_run_by",
               "oracles_written_by", "modules_followed_from")

# The names an entry may use for a value, and nothing else: each stands for
# a figure or a mark whose reason is written once, above.
ENTRY_NAMES = {
    "PARALLELISM_COMPILE": PARALLELISM_COMPILE,
    "PARALLELISM_SCRIPT": PARALLELISM_SCRIPT,
    "PEAK_GENERATOR_BUILD": PEAK_GENERATOR_BUILD,
    "INPUTS_ARE_TRIGGERS": INPUTS_ARE_TRIGGERS,
    "INPUTS_ARE_READS": INPUTS_ARE_READS,
}


class EntryError(ValueError):
    """An entry that is not data: a value other than a literal or a name of
    `ENTRY_NAMES`, or a file that holds no single dict."""


def entry_path(slug: str) -> Path:
    """The file of `slug`'s entry, whether or not it exists."""
    return ENTRIES / f"{slug}.py"


def entry_input(slug: str) -> str:
    """`slug`'s entry as a repository path, the way a unit's inputs name it."""
    return f"{ENTRIES_INPUT}/{slug}.py"


def _value(node: ast.AST, where: str):
    """The value an entry's expression `node` spells, or `EntryError`."""
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.Name) and node.id in ENTRY_NAMES:
        return ENTRY_NAMES[node.id]
    if isinstance(node, ast.List):
        return [_value(item, where) for item in node.elts]
    if isinstance(node, ast.Tuple):
        return tuple(_value(item, where) for item in node.elts)
    if isinstance(node, ast.Dict) and None not in node.keys:
        return {_value(k, where): _value(v, where)
                for k, v in zip(node.keys, node.values)}
    if (isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub)
            and isinstance(node.operand, ast.Constant)
            and isinstance(node.operand.value, (int, float))):
        return -node.operand.value
    raise EntryError(f"{where}, line {getattr(node, 'lineno', '?')}: "
                     f"{type(node).__name__} is not data; an entry holds "
                     f"literals and the names {sorted(ENTRY_NAMES)}")


def parse_entry(text: str, where: str) -> dict:
    """The entry `text` spells: one dict literal, comments allowed."""
    try:
        tree = ast.parse(text, filename=where, mode="eval")
    except SyntaxError as exc:
        raise EntryError(f"{where}: {exc}") from None
    if not isinstance(tree.body, ast.Dict):
        raise EntryError(f"{where}: an entry is one dict literal")
    entry = _value(tree.body, where)
    if not all(isinstance(key, str) for key in entry):
        raise EntryError(f"{where}: every key of an entry is a string")
    return entry


def read_entry(slug: str) -> dict:
    """The entry of `slug`; `KeyError` when no gate has that name."""
    path = entry_path(slug)
    if not SLUG.match(slug) or not path.is_file():
        raise KeyError(slug)
    return parse_entry(path.read_text(encoding="utf-8"), entry_input(slug))


def entry_source(slug: str) -> list[str]:
    """The lines of `slug`'s entry, for the registry's cases that read the
    reasons written beside the values."""
    return entry_path(slug).read_text(encoding="utf-8").splitlines()


def entry_slugs() -> list[str]:
    """Every gate, by the names of the entries' files, sorted."""
    return sorted(path.stem for path in ENTRIES.glob("*.py"))


def load_table() -> dict[str, dict]:
    """Every entry, keyed by slug and in slug order: the registry's table.

    A directory with no entry is refused, not read as a table of no gates:
    every selection over an empty table is "no gate applies", a pass, so a
    checkout that lost the directory would pass every push it judged.
    """
    slugs = entry_slugs()
    if not slugs:
        raise EntryError(f"no gate entry under {ENTRIES}, so there is no "
                         f"table to select from")
    return {slug: read_entry(slug) for slug in slugs}


class EntryTable(Mapping):
    """The table read an entry at a time: a gate's entry is read when it is
    asked for, and only then. What the runner hands the derivations below,
    so a run reads the entries of the gates it is about and no others.
    Iterating lists every entry, which the runner never does."""

    def __init__(self) -> None:
        self._read: dict[str, dict] = {}

    def __getitem__(self, slug: str) -> dict:
        if slug not in self._read:
            self._read[slug] = read_entry(slug)
        return self._read[slug]

    def __iter__(self):
        return iter(entry_slugs())

    def __len__(self) -> int:
        return len(entry_slugs())


def transitive_deps(slug: str, table) -> set[str]:
    """Every gate `slug` needs, directly or through another gate."""
    seen: set[str] = set()
    stack = list(table[slug].get("deps", []))
    while stack:
        d = stack.pop()
        if d in seen:
            continue
        seen.add(d)
        stack.extend(table[d].get("deps", []))
    return seen


def run_order(slugs, table) -> list[str]:
    """Order the given gates: dependencies first, then cheapest first.

    Two properties, in that priority. A gate never runs before something it
    executes the output of, and among gates that are free to move, the one
    that can fail soonest goes first. Nothing about the order is written
    down as an order — it falls out of `deps` and `cost_s`, so adding a gate
    cannot silently push a cheap check behind an expensive one the way the
    hand-placed sequence did.

    A gate with no measured cost sorts last among the gates available at
    that moment rather than being guessed at: an unmeasured gate should not
    claim a cheap slot it has not earned.

    One gate is taken at a time, not one dependency level at a time. Level
    order looks equivalent and is not: it puts every dependent behind every
    independent gate, so a 1s gate that only needs the 1s generator build
    would run after the 399s vendor smoke. Taking the cheapest currently
    available gate lets a dependency unlock cheap work that then goes
    straight to the front.
    """
    remaining = set(slugs)
    ordered: list[str] = []
    while remaining:
        ready = [s for s in remaining
                 if all(d not in remaining for d in table[s].get("deps", []))]
        if not ready:
            # A dependency cycle is a registry bug, not a runtime condition.
            raise ValueError(f"dependency cycle among {sorted(remaining)}")
        pick = min(ready, key=lambda s: (table[s].get("cost_s") is None,
                                         table[s].get("cost_s") or 0.0,
                                         s))
        ordered.append(pick)
        remaining.discard(pick)
    return ordered


def closure_order(slugs, table) -> list[str]:
    """The named gates and every gate they depend on, in run order.

    What a run of named gates runs: asking for `forge-cpp` alone must not
    run it against a generator that was never built. `KeyError` for a
    slug no gate has.
    """
    want = set(slugs)
    for slug in list(want):
        want |= transitive_deps(slug, table)
    return run_order(want, table)


# ── What a gate has nothing to judge without ──────────────────────
#
# Some gates judge more than a tree: the commits a push publishes, the cache of
# a fleet. A run that is given none has nothing the gate could be right or wrong
# about, so the gate is no unit of a plan and no pass of a run. Until 2026-12-24
# only its script knew: `generated-deterministic`, which compares with a fleet
# cache no machine has yet, was planned in every landing with the memory of a
# generator build, waited 55 minutes for it once, and ended 0 after 0.34 s.
#
# So the entry says it as data. `nothing_to_judge_without` maps each variable
# that names something the gate judges to the words that end the sentence "it
# was given no <variable>, ...": what it names, and how a run comes by one. What
# selects gates leaves out one whose variable is not given and names it with
# those words (`split_lacking` in gate_registry.py), and the script of a gate
# named by hand skips with them (`sce_gate_requires_subject`), so the reason is
# written once. A tool or a host that is missing is no such thing: the gate has
# its subject and cannot read it here, which bx answers with another machine
# (`needs`, `packages`, a status 3).
#
# `caller_env` names the variables of its caller a unit of the gate is given
# (`env` of a plan line, bx RFC 0020, section 4.4), since a unit starts from none
# of them: those above, and any beside them that change what they mean.


def lacking(slug: str, table, given) -> str:
    """Why `slug` has nothing to judge in a run given the variables `given`,
    or "" when the run has every one its entry names."""
    return "; ".join(
        f"it was given no {name}, {why}" for name, why
        in table[slug].get("nothing_to_judge_without", {}).items()
        if name not in given)


def subject_names(table) -> set[str]:
    """Every variable an entry of `table` has nothing to judge without."""
    return {name for slug in table
            for name in table[slug].get("nothing_to_judge_without", {})}


def caller_subjects(table) -> set[str]:
    """Those of `subject_names` a unit takes from its caller (`caller_env`);
    any other is the runner's own to hand on, as the commits of a change are."""
    return {name for slug in table
            for name in table[slug].get("nothing_to_judge_without", {})
            if name in table[slug].get("caller_env", [])}


def set_here(names, environ=None) -> set[str]:
    """Those of `names` that `environ` (this process's environment unless
    given) sets, an empty value counting as none, as the programs that read
    them count it."""
    environ = os.environ if environ is None else environ
    return {name for name in names if environ.get(name)}


# ── What a unit is given ready made ───────────────────────────────
#
# An action of bx.toml can make files for the runs that name it (its `products`,
# bx RFC 0105), and a unit that names one is given them in the copy it runs in,
# made once however many units of a landing want them. `uses` maps each such
# action to the figures of the gate's OWN script that are smaller in a unit given
# what it makes: `cost_s`, `peak_gb` and `parallelism`, or none where the script
# does what it did. The generator is the one there is (`sce-codegen`), and
# `codegen-build`, which compiles it everywhere else, answers there with the one
# the unit was given.
#
# A unit is given what the gate it is planned for names, and not what a gate it
# depends on does: `codegen-build` is run by gates that find the generator in
# cargo's own place, and it goes on building it for them. The runner tells the
# scripts of a unit what it was given (`SCE_GATE_USES`, which it asks for here),
# since only a plan gives a unit anything: a run by hand and a hosted lane build
# what they need, as they always have.
USED_FIGURES = ("cost_s", "peak_gb", "parallelism")


def unit_entries(slug: str, closure, table) -> dict[str, dict]:
    """The entries of `closure`, the gates a unit of `slug` runs, with the
    figures each has in that unit: its own, less what `slug` is given."""
    given = table[slug].get("uses", {})
    return {s: {**table[s], **{key: value for action in given for key, value
                               in table[s].get("uses", {}).get(action, {}).items()}}
            for s in closure}


def container_placement(order, table) -> list[tuple[str, str, str]]:
    """Where each gate of a run in `order` runs: `(where, slug, containerfile)`.

    `where` is "host" (the machine the runner is on) or "container" (the
    image `containerfile` builds, where the runner runs the gate with its
    dependencies). A dependency that only gates in an image need is left out:
    it runs inside, with them. One that a gate on the host also needs stays,
    since that gate executes its output here. The order of `order` is kept.
    """
    in_image = [s for s in order if table[s].get("container")]
    inside: set[str] = set()
    for slug in in_image:
        inside |= transitive_deps(slug, table)
    host = {s for s in order if s not in in_image and s not in inside}
    for slug in list(host):
        host |= transitive_deps(slug, table) & set(order)
    placed = []
    for slug in order:
        if slug in in_image:
            placed.append(("container", slug, table[slug]["container"]))
        elif slug in host:
            placed.append(("host", slug, ""))
    return placed


def gate_inputs(slug, table, triggers=None, reads=None):
    """What `slug`'s OWN script reads, as its key names it: `None` for the
    whole tracked tree, or a sorted list of patterns. A declared list is
    itself; `INPUTS_ARE_TRIGGERS` is the gate's trigger globs from
    `triggers` (`gate_triggers`), which a caller computes once per plan,
    the listing patterns in its `lists` (a directory the script lists,
    whose names bx keys and whose contents it does not: bx RFC 0020, 4.2),
    and what the builds, the scripts and the program it names read without
    selecting it, from `reads` (`gate_reads`). Neither a listing nor such a
    read is a trigger: a name new in such a directory is selected by the glob
    that matches it, or reads nothing the verdict depends on.
    `INPUTS_ARE_READS` is what `reads` derives for the gate and its `lists`,
    without its triggers.

    A gate keyed on its triggers that names what its reads are derived from
    (`NAMES_READS`) and is given no `reads` is refused, as one given no
    `triggers` is: its key would miss what they read. So is a gate keyed on
    its reads that is given none. What `reads` could not derive for a gate
    (`None` there), or derived as nothing for a gate keyed on it, is the
    whole tree."""
    own = table[slug].get("inputs")
    lists = list(table[slug].get("lists", []))
    if own == INPUTS_ARE_READS:
        if reads is None or slug not in reads:
            raise ValueError(f"{slug} is keyed on its reads and none were given")
        if not reads[slug]:
            return None
        return sorted(dict.fromkeys(list(reads[slug]) + lists))
    if own != INPUTS_ARE_TRIGGERS:
        return own
    if triggers is None:
        raise ValueError(f"{slug} is keyed on its triggers and none were given")
    named = [name for name in NAMES_READS if table[slug].get(name)]
    if named and (reads is None or slug not in reads):
        raise ValueError(f"{slug} is keyed on its triggers and its entry names "
                         f"what its reads are derived from "
                         f"({', '.join(named)}), and they were not given")
    beside = (reads or {}).get(slug, [])
    if beside is None:
        return None
    return sorted(dict.fromkeys(list(triggers[slug]) + lists + list(beside)))


@functools.cache
def glob_to_regex(glob: str) -> re.Pattern:
    """Translate a GitHub Actions path glob into an anchored regex.

    Each glob is translated once a process: the answer is a function of the
    glob alone, and the registry's self-test asks it of the same few thousand
    globs 1.8 million times, once for each selection it makes. That was four
    fifths of its time, and the landing queue plans every candidate through it.

    Handles the three shapes the workflows actually use — `dir/**`,
    `**/*.ext`, and literal paths — plus the single-segment `*` that
    `backends/*/forge-runtime/**` needs. `**` crosses separators, `*` does
    not, matching Actions' own semantics.
    """
    out = ["^"]
    i = 0
    while i < len(glob):
        c = glob[i]
        if glob.startswith("**/", i):
            out.append("(.*/)?")
            i += 3
        elif glob.startswith("**", i):
            out.append(".*")
            i += 2
        elif c == "*":
            out.append("[^/]*")
            i += 1
        else:
            out.append(re.escape(c))
            i += 1
    out.append("$")
    return re.compile("".join(out))


def runs_slug(body, slug):
    """Does this job body invoke `scripts/gate <slug>`?

    The trailing boundary is load-bearing: without it `w3c-python` matches
    the job running `scripts/gate w3c-python-bindings`, another gate's job.
    """
    return re.search(r"\bgate\s+" + re.escape(slug) + r"(?![\w.-])", body) is not None


# What a gate's image is started with when its entry sets
# `container_user_namespaces`: Docker's default seccomp profile and two rules
# more. The default lets `unshare` and `setns` (and `clone` with a namespace
# flag) through only for a process holding CAP_SYS_ADMIN, which the runner's
# unprivileged uid inside never holds, so a gate whose cases make their own
# user and network namespaces (tests/mesh/run_two_host_fixture.sh) could not
# run under it. The profile below is that default, as the pinned release of
# moby/profiles writes it (SECCOMP_BASE in gate_registry.py, kept beside it
# verbatim), with `unshare` allowed for flags that name no namespace but a
# user and a network one, and `setns` for a network namespace only. Nothing
# clones into a namespace: `unshare` and `nsenter` are run without --fork,
# and `clone3` keeps the default's ENOSYS, on which the C library falls back
# to `clone`.
USER_NAMESPACE_PROFILE = "tools/ci-images/seccomp/user-namespaces.json"

# What a gate's image is started with when its entry sets
# `container_fixed_address_layout`: the same default and one rule more,
# `personality` with PER_LINUX | ADDR_NO_RANDOMIZE, the persona
# `setarch "$(uname -m)" -R` sets. The default refuses it, so a gate in an
# image could not start ThreadSanitizer's programs with address randomisation
# off (`sce_gate_tsan_start` in scripts/gates/lib.sh), and on a kernel that
# randomises mmap with more bits than the runtime knows some of them would not
# start at all (ADDRESS_LAYOUT_SECCOMP_ADDITIONS in gate_registry.py says why
# this one persona and no other).
ADDRESS_LAYOUT_PROFILE = "tools/ci-images/seccomp/fixed-address-layout.json"

# The entry keys that start a gate's image with a seccomp profile of its own,
# each with that profile. The container's user, its capabilities and its
# AppArmor profile stay what they are for every gate, and an entry names one
# key at most, since an image starts with one profile;
# `a-gate-image-starts-with-the-seccomp-profile-its-entry-asks` holds each
# profile to the default and its key's rules.
SECCOMP_PROFILES = {
    "container_user_namespaces": USER_NAMESPACE_PROFILE,
    "container_fixed_address_layout": ADDRESS_LAYOUT_PROFILE,
}


def container_options(spec: Mapping) -> list[str]:
    """The arguments of `docker run` a gate's entry adds to every image's."""
    options: list[str] = []
    for key, profile in SECCOMP_PROFILES.items():
        if spec.get(key) is True:
            options.extend(("--security-opt",
                            f"seccomp={HERE.parent.parent / profile}"))
    return options


def main(argv: list[str]) -> int:
    """The runner's questions; see the header for each."""
    if not argv or argv[0] not in ("order", "placement", "shard-env",
                                   "container-env", "container-options",
                                   "uses", "nothing-to-judge", "given"):
        print("usage: gate_table.py order|placement|shard-env|container-env|"
              "container-options|uses|nothing-to-judge <slug>... | given",
              file=sys.stderr)
        return 2
    question, slugs = argv[0], argv[1:]
    table = EntryTable()
    if question == "given":
        try:
            names = caller_subjects(load_table())
        except EntryError as exc:
            print(f"gate: {exc}", file=sys.stderr)
            return 2
        for name in sorted(set_here(names)):
            print(name)
        return 0
    unknown = sorted(s for s in set(slugs) if s not in table)
    if unknown:
        # The runner's own words for a name it does not know: a hook, a lane
        # or a person reads them, and the status, before anything runs.
        print("gate: unknown slug(s): " + ", ".join(sorted(unknown)), file=sys.stderr)
        return 2
    if question == "order":
        print("\n".join(closure_order(slugs, table)))
    elif question == "placement":
        for where, slug, containerfile in container_placement(slugs, table):
            print(f"{where} {slug} {containerfile}".rstrip())
    elif len(slugs) != 1:
        print(f"gate: {question} takes one slug", file=sys.stderr)
        return 2
    elif question == "container-env":
        for name in table[slugs[0]].get("container_env", []):
            print(name)
    elif question == "container-options":
        for option in container_options(table[slugs[0]]):
            print(option)
    elif question == "uses":
        for action in sorted(table[slugs[0]].get("uses", {})):
            print(action)
    elif question == "nothing-to-judge":
        why = lacking(slugs[0], table, set_here(subject_names({
            slugs[0]: table[slugs[0]]})))
        if why:
            print(why)
    else:
        print(table[slugs[0]].get("shard_env", ""))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))