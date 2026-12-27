# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What selects a gate, derived: a gate's trigger globs from its entry, the
# workflows it mirrors, the builds it names (`builds`, "What a build reads"
# below) and the ledgers it names (`enrolled_by`); and what its run reads
# that does not select it: what its builds read beside their sources ("What a
# build reads that does not select it"), what the script it names searches
# and names (`searched_by`, "What a gate's own script reads"), what the
# program it names says it reads (`reads_declared_by`, "What a gate's
# program says it reads"), and what cargo reads for the commands of the script
# it names beside what changes their answers (`cargo_run_by`, "What a gate's
# cargo commands read"). What those commands read that does change their
# answers is derived beside it: the trigger of a gate whose verdict is that
# answer (`cargo_answered_by`), and what the registry's self-test holds the
# trigger of a narrowed gate to. A gate whose program follows the module trees of
# the crates in a directory is given its trigger the same way
# (`modules_followed_from`, "What a reader of the crates in a directory opens"), and
# one that asks the validator of one spec ledger takes both from that ledger
# (`ledger`, "A ledger, and what of the tree it speaks of").
#
# Apart from `gate_table.py` because a gate's run never asks it. The
# registry asks it for every gate, to choose what a change reaches and to key
# a gate on its triggers (`INPUTS_ARE_TRIGGERS`) or on what is derived for
# it to read (`INPUTS_ARE_READS`). Kept out of
# `gate_table.py`, which every unit reads, an edit to how a build's inputs
# are derived moves a unit's key only where it moves the triggers that key
# holds. Loaded by `gate_table.sibling`, never imported, for the
# reason that function gives.

from __future__ import annotations

import bisect
import contextlib
import functools
import importlib.util
import json
import posixpath
import re
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

from gate_table import SECCOMP_PROFILES, glob_to_regex


# ── One reading of the tree ───────────────────────────────────────
#
# Everything derived here is derived from the tree a caller names, and one
# process asks the same things of it over and over: each selection derives
# every gate's trigger, and the registry's self-test makes some four hundred
# of them. Until 2026-12-26 each asking went back to the files. The self-test
# read the 60 workflows 35185 times, started `git ls-files` 3184 times and
# looked for module declarations in 26557 readings of the Rust sources, and it
# runs before every plan the landing queue makes.
#
# So a process that asks about one tree says so (`one_reading`), and what is
# marked `read_once` is read of that tree once and handed out as a copy from
# then on. It rests on one thing: that nothing writes to the tree while the
# reading is open. A file written after it was read would be answered for as it
# was. So:
#   * a reading is of one root, and a question about any other goes back to the
#     files each time: a case of the self-test that writes a tree, asks, writes
#     again and asks again gets two answers;
#   * it ends with the `with` that opened it, and keeps nothing past it;
#   * no command of the registry writes to the tree it reads, and no case of the
#     self-test does. `one-reading-is-of-one-tree` holds the first two.
_READING: tuple[Path, dict] | None = None


@contextlib.contextmanager
def one_reading(repo_root: Path):
    """Reads the tree at `repo_root` once for as long as it is open, for the
    questions marked `read_once` ("One reading of the tree")."""
    global _READING
    outer, _READING = _READING, (repo_root, {})
    try:
        yield
    finally:
        _READING = outer


def _handed_out(answer):
    """`answer` as a caller may keep it and change it: a list of text, a dict
    of answers, or a value nothing can change."""
    if isinstance(answer, list):
        return list(answer)
    if isinstance(answer, dict):
        return {key: _handed_out(value) for key, value in answer.items()}
    return answer


def read_once(ask):
    """`ask(repo_root, ...)`, a question whose answer is a function of the tree
    at `repo_root` and its arguments, asked of the tree one reading is of once
    for each set of arguments ("One reading of the tree")."""
    @functools.wraps(ask)
    def asked(repo_root: Path, *args):
        if _READING is None or _READING[0] != repo_root:
            return ask(repo_root, *args)
        kept = _READING[1]
        key = (ask, *args)
        if key not in kept:
            kept[key] = ask(repo_root, *args)
        return _handed_out(kept[key])
    return asked


@read_once
def workflow_paths(repo_root: Path, name: str) -> list[str]:
    """The deduped ALLOW-side (`paths:`) globs a workflow declares under `on:`.

    A workflow with no `paths:` filter runs on every push, so it returns the
    catch-all — the honest translation of "CI always runs this".

    ⚠ Allow-side ONLY, and the asymmetry is deliberate rather than an
    oversight. A `paths-ignore:` workflow really does start on every push in
    this sense: there is no path list CI checks a change INTO. What it has is
    a list it checks changes OUT of, which is a different question with a
    different reader — `workflow_ignored_paths` below — because the two are
    consumed in different places. `narrows` asks this one ("is CI's trigger
    the catch-all, so the local table may state the real inputs instead?")
    and the answer stays yes. `ci_owed` asks the other ("will CI actually
    start for THIS change?"), and that is where a deny-list bites.

    Reading a deny-list as "unfiltered" here and stopping would have made the
    narrowing self-test pass by blindness the moment the first `paths-ignore`
    landed: `.github/workflows/cpp-suite.yml` acquired one on 2026-08-29 and
    every check in this file went on reporting the lane as unfiltered.
    `sce-build/tests/workflow_trigger_coverage.rs` already counted it
    ("`paths-ignore` counts: it is the same filter with the sense flipped"),
    so two readers of one file disagreed about whether it was filtered, and
    nothing held them in step. `both_filter_readers_agree` in the self-test
    below is now what does.
    """
    wf = repo_root / ".github" / "workflows" / name
    if not wf.is_file():
        # Missing workflow: refuse to guess. The caller turns an empty
        # trigger set into "always run", which is the safe direction.
        return ["**"]
    text = wf.read_text(encoding="utf-8")
    on_block = re.search(r"^on:\n(.*?)(?=^\S)", text, re.S | re.M)
    if not on_block:
        return ["**"]
    globs: list[str] = []
    for block in re.finditer(r"^(\s+)paths:\s*\n((?:\1\s+-.*\n|\s*#.*\n)*)",
                             on_block.group(1), re.M):
        for line in block.group(2).splitlines():
            line = line.strip()
            if line.startswith("- "):
                globs.append(line[2:].strip().strip("'\""))
    if not globs:
        return ["**"]
    return list(dict.fromkeys(globs))


# A pathspec that is a path and no pattern, spelled as git stores one.
_PLAIN_PATH = re.compile(
    r"(?!\.\.?(?:/|$))[A-Za-z0-9_.+@-]+(?:/(?!\.\.?(?:/|$))[A-Za-z0-9_.+@-]+)*")


@read_once
def tracked_paths(repo_root: Path, *pathspecs: str) -> list[str]:
    """Every path git tracks that matches one of `pathspecs` — every tracked
    path when there are none — repository-relative, as git stores it.

    `-z`, always. Without it git's default `core.quotePath` writes a path
    holding any byte outside printable ASCII as a quoted octal escape,
    which names no file on disk, and a caller splitting on whitespace also
    cuts a path with a space in two — either way the file is skipped in
    silence. A git that fails is an error, not an empty tree: an empty list
    here reads as "nothing to judge" to every caller.

    What git lists for a path that is no pattern is the file of that name and
    the files below it, so one is looked up in the list of them all, which git
    is asked for once a reading (`read_once`); a pattern is git's to read.
    """
    if len(pathspecs) == 1 and _PLAIN_PATH.fullmatch(pathspecs[0]):
        ordered = sorted(tracked_paths(repo_root))
        found = []
        for head in (pathspecs[0], f"{pathspecs[0]}/"):
            at = bisect.bisect_left(ordered, head)
            while at < len(ordered) and (
                    ordered[at] == head or (head[-1] == "/" and ordered[at].startswith(head))):
                found.append(ordered[at])
                at += 1
        return found
    proc = subprocess.run(
        ["git", "-C", str(repo_root), "ls-" + "files", "-z", "--", *pathspecs],
        capture_output=True, check=True,
    )
    return [p.decode("utf-8", "surrogateescape") for p in proc.stdout.split(b"\0") if p]


def enrolled_globs(repo_root: Path, configs: str):
    """The trees the ledgers matching `configs` enrol, as trigger globs.

    A ledger's `mnemosyne.toml` lists, under
    `[plugins.set_equality_validator]`, the paths whose citations it judges.
    They are read with the reader the citation gate itself uses
    (`paths_from_toml` in tools/mnemosyne-adoption/migrate_citations.py), so
    the two cannot parse the list differently. A directory becomes
    `<dir>/**` and a file stays itself; each ledger's own directory joins as
    well, since its config decides the set and its store is what the
    citations are judged against.

    `None` when the set cannot be read: no config matches, the reader cannot
    be loaded, or a config has no such list. The caller reads that as the
    catch-all, the safe direction, the same answer `workflow_paths` gives for
    a workflow it cannot find.

    Read once per process and root: `select` derives the triggers for every
    call, and the self-test calls it dozens of times.
    """
    key = (str(repo_root), configs)
    if key not in _ENROLLED:
        _ENROLLED[key] = _read_enrolled(repo_root, configs)
    cached = _ENROLLED[key]
    return None if cached is None else list(cached)


_ENROLLED: dict[tuple[str, str], list[str] | None] = {}


def _read_enrolled(repo_root: Path, configs: str):
    """`enrolled_globs` without the cache."""
    found = sorted(repo_root.glob(configs))
    loaded = (loaded_program(repo_root, "tools/mnemosyne-adoption/migrate_citations.py")
              if found else None)
    if loaded is None:
        return None
    module = loaded[0]
    try:
        globs: list[str] = []
        for config in found:
            # The ledger's own directory: the config, its store and the
            # document it is made from, which the ledger's tooling reads.
            globs.append(f"{config.parent.relative_to(repo_root).as_posix()}/**")
            for absolute in module.paths_from_toml(str(config)):
                rel = Path(absolute).relative_to(module.REPO_ROOT).as_posix()
                globs.append(f"{rel}/**" if (repo_root / rel).is_dir()
                             else rel)
    except (Exception, SystemExit):
        return None
    return list(dict.fromkeys(globs))


# ── A ledger, and what of the tree it speaks of: `ledger` ──────────
#
# A spec ledger of Mnemosyne names, for each of its sections, the files that
# implement it and the files that refer to it, and each of those cites the section
# in its text. The pinned validator holds the two to each other
# (`validate-code-refs`). A gate that asks it of one ledger names the ledger's
# directory in `ledger`, and both what selects the gate and what it reads come
# from there on every call:
#   * WHAT SELECTS IT (`ledger_touched`): the ledger's config, its store, and each
#     file the store binds as implementing a section or referring to one. A change
#     of any of them can break a claim the ledger makes. A file bound as verifying
#     a section is not among them: the validator does not open it (the catalogs
#     `spec-snapshot` compares speak for those). Neither is an enrolled file no
#     section binds: what a cite newly written there breaks is asked file by file
#     at the commit (`--staged` in scripts/gates/ledger-citations.sh).
#   * WHAT IT READS (`ledger_reads`): the ledger's directory and every tree the
#     ledger enrols (`enrolled_globs`), since a bound file that cites nothing and
#     a cite nobody bound are both found by reading all of them; and the pin, whose
#     revision is part of the answer, with the files that find the validator.
# What cannot be read is the catch-all, as everywhere here.
LEDGER_VALIDATOR = (".github/workflows/spec-citations.yml",
                    "scripts/lib/ledger_validator.sh",
                    "scripts/lib/mnemosyne_pin.sh")
_LEDGER_STORE = ".atomic/workspace.atomic.json"
_LEDGER_CITED_BY = ("implements", "references")


@read_once
def ledger_touched(repo_root: Path, ledger: str) -> list[str] | None:
    """The paths a change of which touches the ledger in the directory `ledger`
    ("A ledger, and what of the tree it speaks of"), sorted, or `None` where its
    store cannot be read."""
    try:
        sections = json.loads((repo_root / ledger / _LEDGER_STORE).read_text(
            encoding="utf-8"))["sections"].values()
        bound = {binding["file"] for section in sections
                 for binding in section.get("bindings", [])
                 if binding["kind"] in _LEDGER_CITED_BY}
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return None
    return sorted({f"{ledger}/mnemosyne.toml", f"{ledger}/{_LEDGER_STORE}", *bound})


def ledger_reads(repo_root: Path, ledger: str) -> list[str] | None:
    """What the validator reads to judge the ledger in the directory `ledger`, as
    input patterns, or `None` where its config cannot be read."""
    enrolled = enrolled_globs(repo_root, f"{ledger}/mnemosyne.toml")
    return None if enrolled is None else [*enrolled, *LEDGER_VALIDATOR]


# ── What a build reads: `builds` ──────────────────────────────────
#
# Eleven gates configure and build the main CMake tree, and every one of them
# compiles what the tree compiles whatever else it does: the engine, its
# runtimes, the upstream sources, and, since the ECMAScript frontend is linked into
# `sce_scripting` (sce/CMakeLists.txt, `sce_link_ecmascript_frontend`), the
# `sce-build` crate through cargo. Each gate used to write its own share of
# that into `extra`, and the shares had drifted: none named the root
# `Cargo.toml` or `Cargo.lock`, `w3c-python-bindings` and `visualizer-wasm`
# named no `sce/` at all (2026-11-16), so an edit to what they compile neither
# selected them nor moved the key of a unit kept for them.
#
# So what a shared build reads is written once, here, and a gate names it in
# `builds`; `gate_triggers` adds it to the gate's trigger, which is also the
# unit's input set (`unit_inputs`). The cargo half is DERIVED, from the files
# cargo and the crate itself declare, so a new path dependency, a new member
# or a new compiled-in file joins every such gate on the commit that adds it:
#   * the workspace: the root `Cargo.toml`, `Cargo.lock`, and every member's
#     manifest (`cargo_workspace_manifests`), which cargo reads to load the
#     workspace; a build from a crate outside it reads the root's and those
#     of the crates it builds;
#   * `.cargo/`, whose configuration every cargo run reads;
#   * each crate the build compiles: the crate named and its path
#     dependencies (`[dependencies]`, `[build-dependencies]` and their target
#     forms, never `[dev-dependencies]`), each as its `src/**`, its build
#     script and the roots its manifest declares (`cargo_build_targets`).
#     Not the whole directory: `tests/`, `benches/` and `examples/` are
#     compiled by `cargo test` or `--all-targets`, which a gate runs as its
#     own command and names its own trigger for. Taken whole, one integration
#     test of `sce-build` selected 39 gates of a landing (2026-11-24);
#   * every file the compile reads wherever it lies, found by walking the module
#     tree as rustc does (`rust_module_walk`): a `#[path]` module and those it
#     declares, and each `include_str!` / `include_bytes!` / `include!`
#     target. A module behind `#[cfg(test)]` is not walked, nor
#     one behind `#[cfg(verus_only)]`, which only Verus sets (the workspace
#     lints declare it), so a specification a proof includes by path is read
#     by the proofs gate and by no build;
#   * what the build script of each crate the build compiles reads ("What a
#     build script reads" below);
#   * what `sce-build`'s build script digests: the generator witness (its
#     WITNESS_FILES, WITNESS_TREES and RUN_TIME_TREE, in
#     sce-build/src/generator_witness.rs, which the script digests and embeds)
#     and the schemas it embeds beside the template tree (RUN_TIME_SCHEMAS of
#     the same file, the forge schema and the extension schema it imports). A
#     file compiled into the generator is an input of every build of it,
#     however it gets there. The script copies a schema and the library
#     compiles the copy in, so the module walk finds only a schema some source
#     also names by path: the extension schema selected these gates and the
#     forge schema was in no input at all, and `codegen-build`, run in a copy
#     of its inputs, gave no verdict and ran again in the whole tree (measured
#     2026-12-08 on the landing queue, bx 5122f731; the script has read the
#     schemas since 2026-11-29);
# `MAIN_TREE_CONFIGURE` is the CMake half: what the root CMakeLists.txt
# configures for every tree. A subdirectory a gate turns on with an option of
# its own (`tests/`, the examples, the Python bindings) stays in its `extra`.
#
# `every-tree-builder-names-what-it-builds` in the self-test finds the gates
# whose script configures the root tree and refuses one that does not name
# `main-tree`, and `ci-only-coverage` holds a filtered workflow's `paths:` to
# what its gate builds.
MAIN_TREE_CONFIGURE = (
    "CMakeLists.txt", "cmake/**", "sce/**", "third_party/**",
    "backends/cpp/forge-runtime/**", "backends/c/runtime/**",
    "tools/txml_converter/**",
)
# Each shared build: the CMake globs it configures, and the crates cargo
# builds for it.
# The third field says whether cargo builds the crates as members of this
# workspace (`cargo build -p`), which loads every member's manifest, or from a
# crate of the gate's own that names them as path dependencies, which reads
# their manifests and the root's (the fields they inherit) and no other.
BUILT_INPUTS: dict[str, tuple[tuple[str, ...], tuple[str, ...], bool]] = {
    "sce-codegen": ((), ("sce-build",), True),
    "main-tree": (MAIN_TREE_CONFIGURE, ("sce-build",), True),
    "codegen-wasm": ((), ("sce-build-wasm",), True),
    # The Rust forge runtime a generated Rust codec compiles against, built
    # by the codec gates in a crate of their own (scripts/check_*_codec.sh).
    # `bx --checks prepush --learn codec-clippy` (2026-11-24) read the root
    # manifest and the runtime's, and no other member's.
    "forge-runtime-rust": ((), ("backends/rust/forge-runtime",), False),
}
# The file whose constants name what `sce-build`'s build script reads.
GENERATOR_WITNESS = "sce-build/src/generator_witness.rs"

_CARGO_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?(?:dependencies|build-dependencies)"
    r"(?:\.[A-Za-z0-9_-]+)?\]\s*$")
# ...and the tables of what a crate's build script alone links.
_CARGO_BUILD_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?build-dependencies(?:\.[A-Za-z0-9_-]+)?\]\s*$")
# ...and the tables of what the crate itself links, on the machine it runs on.
_CARGO_LINKED_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?dependencies(?:\.[A-Za-z0-9_-]+)?\]\s*$")
_CARGO_PATH_VALUE = re.compile(r'\bpath\s*=\s*"([^"]+)"')
# A compiled-in file (`include_str!`, `include_bytes!`, `include!`) and a
# module whose file a `#[path]` names, each by a literal path relative to the
# source file that names it.
_RUST_INCLUDE = re.compile(r'include(?:_str|_bytes)?!\(\s*"([^"]+)"\s*\)')
# ...and a compiled-in file whose path `concat!` builds, by the parts of it: a
# literal, the crate's own directory, or anything else, whose value the part
# does not say (`rust_included`).
_RUST_INCLUDE_BUILT = re.compile(
    r'include(?:_str|_bytes)?!\(\s*concat!\('
    r'((?:[^()"]|"(?:[^"\\\n]|\\.)*"|\([^()]*\))*)\)')
_RUST_CONCAT_PART = re.compile(
    r'\s*(?:"(?P<literal>(?:[^"\\\n]|\\.)*)"'
    r'|(?P<crate>env!\(\s*"CARGO_MANIFEST_DIR"\s*\))|(?P<other>[^\s,][^,]*))\s*(?:,|$)')
# A string literal of a Rust source that could be a path or the end of one.
_RUST_PATH_LITERAL = re.compile(r'"([\w@+./-]{1,240})"')
_RUST_PATH_ATTR = re.compile(r'^\s*#\[path\s*=\s*"([^"]+)"\s*\]')
_RUST_MOD_DECL = re.compile(
    r'^(\s*)(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;')
# A module no build compiles: a test's, and one only Verus reads.
_RUST_NOT_BUILT = re.compile(r'^\s*#\[cfg\((?:test|verus_only)\)\]\s*$')
# What a test leaves out of its own module tree: only what Verus reads.
_RUST_NOT_IN_TEST = re.compile(r'^\s*#\[cfg\(verus_only\)\]\s*$')
_RUST_ATTRIBUTE = re.compile(r'^\s*(?:#\[|///|//!)')
_CARGO_TABLE = re.compile(r'^\[\[?\s*([A-Za-z0-9_.-]+)\s*\]\]?\s*$')
_CARGO_STRING_VALUE = re.compile(r'^\s*(path|build)\s*=\s*"([^"]+)"')
_CARGO_BUILD_OFF = re.compile(r'^\s*build\s*=\s*false\b')


@read_once
def cargo_path_deps(repo_root: Path, crate: str, tables=_CARGO_DEP_TABLE) -> list[str]:
    """The directories of the path dependencies `crate/Cargo.toml` builds, or
    of those the tables `tables` matches (`_CARGO_DEV_DEP_TABLE` for what a
    test of it builds besides, `_CARGO_BUILD_DEP_TABLE` for what its build
    script links).

    Read by its lines, as the registry reads every TOML file (see
    `fleet_platforms`): a table header opens a dependency table or closes
    one, and a `path = "..."` inside one names a directory relative to the
    crate. `[dev-dependencies]` is not a dependency table here: a build of
    the crate compiles none of it.
    """
    try:
        text = (repo_root / crate / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return []
    found: list[str] = []
    in_deps = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_deps = bool(tables.match(stripped))
            continue
        if in_deps and not stripped.startswith("#"):
            found.extend(posixpath.normpath(f"{crate}/{rel}")
                         for rel in _CARGO_PATH_VALUE.findall(stripped))
    return found


# The core of the generator. Every crate that generates links it, and what stands
# below it (the toolchain locator, the names of TTCN-3) generates nothing, so a
# build that compiles it is a build of the generator, whichever crate it asks for:
# a build script links the crate that writes what it wants (docs/adr/0245) and
# rarely `sce-build`, the program above them all.
GENERATOR_CORE = "sce-build/src"


def reaches_the_generators_core(closure) -> bool:
    """Whether a build of the crates `closure` (`cargo_build_closure`) compiles
    the generator: the one question of it, whatever asks."""
    return GENERATOR_CORE in closure


def generator_witness_globs(repo_root: Path) -> list[str]:
    """What `sce-build`'s build script reads: the generator witness and the
    run-time files it embeds beside it.

    `WITNESS_FILES` as paths, `WITNESS_TREES` and `RUN_TIME_TREE` as trees,
    and `RUN_TIME_SCHEMAS` as paths (`generator_run_time_schemas`), read out
    of GENERATOR_WITNESS, the one place they are written.
    """
    try:
        text = (repo_root / GENERATOR_WITNESS).read_text(encoding="utf-8")
    except OSError:
        return []
    globs: list[str] = []
    for name, tree in (("WITNESS_FILES", False), ("WITNESS_TREES", True)):
        found = re.search(r"pub const " + name + r": &\[&str\] = &\[(.*?)\];",
                          text, re.S)
        if found:
            globs.extend(f"{v}/**" if tree else v
                         for v in re.findall(r'"([^"]+)"', found.group(1)))
    found = re.search(r'pub const RUN_TIME_TREE: &str = "([^"]+)";', text)
    if found:
        globs.append(f"{found.group(1)}/**")
    globs.extend(generator_run_time_schemas(repo_root))
    return globs


_RUN_TIME_SCHEMAS = re.compile(
    r"pub const RUN_TIME_SCHEMAS:\s*&\[&str\]\s*=\s*&\[(.*?)\];", re.S)
# A member of a Rust list of strings: a literal, or the name of a constant.
_RUST_STR_OR_CONST = re.compile(r'"([^"]+)"|\b([A-Za-z_][A-Za-z0-9_]*)\b')
# The file an XML Schema document loads beside itself: the `schemaLocation`
# of an `import`, `include` or `redefine` element, relative to the document.
_SCHEMA_LOCATION = re.compile(
    r'<(?:[A-Za-z_][\w.-]*:)?(?:import|include|redefine)\b[^>]*?'
    r'\bschemaLocation\s*=\s*"([^"]+)"', re.S)


def generator_run_time_schemas(repo_root: Path) -> list[str]:
    """The schemas a run of the generator validates a document against, as
    paths: `RUN_TIME_SCHEMAS` of GENERATOR_WITNESS, the one place they are
    written. `sce-build`'s build script embeds each, and a run in this
    checkout reads each from it, so each is an input of every build of the
    generator (`generator_witness_globs`, "What a build reads").

    A member is written there as a path or as the name of a constant of the
    same file that holds one (`FORGE_SCHEMA`). A name no constant gives stays
    as it is written, which names no file, so the self-test's
    `a-gate-that-runs-the-generator-is-keyed-on-the-schemas-a-run-reads`
    refuses it and no member is lost in silence.
    """
    try:
        text = (repo_root / GENERATOR_WITNESS).read_text(encoding="utf-8")
    except OSError:
        return []
    found = _RUN_TIME_SCHEMAS.search(text)
    if not found:
        return []
    schemas: list[str] = []
    for literal, name in _RUST_STR_OR_CONST.findall(
            re.sub(r"//[^\n]*", "", found.group(1))):
        if literal:
            schemas.append(literal)
            continue
        value = re.search(r"\bconst\s+" + name + r'\s*:\s*&str\s*=\s*"([^"]+)"\s*;',
                          text)
        schemas.append(value.group(1) if value else name)
    return list(dict.fromkeys(schemas))


def schema_imports(repo_root: Path, schema: str) -> list[str]:
    """The files the XML Schema document `schema` loads beside itself, as
    paths from the repository root: each `schemaLocation` of an `import`,
    `include` or `redefine` it holds outside a comment, read against its
    directory as libxml2 reads it. A validator that reads `schema` reads
    these too. Empty for a document that cannot be read."""
    try:
        text = (repo_root / schema).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return []
    text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
    here = posixpath.dirname(schema)
    return list(dict.fromkeys(posixpath.normpath(posixpath.join(here, location))
                              for location in _SCHEMA_LOCATION.findall(text)))


def cargo_build_targets(repo_root: Path, crate: str):
    """`(build script or None, [lib and bin roots it declares])` of `crate`.

    Cargo's own target rules (the Cargo Book, "Target auto-discovery" and
    "Configuring a target"): the build script is `build.rs` unless
    `[package] build` names another file or turns it off, and a `[lib]` or
    `[[bin]]` table may name its root with `path`. The roots cargo finds by
    itself (`src/lib.rs`, `src/main.rs`, `src/bin/`) are not listed here.
    `[[test]]`, `[[bench]]` and `[[example]]` roots are never among these:
    `cargo build` compiles none of them, and `cargo test` or `--all-targets`
    is a gate's own command. Read by its lines, as the registry reads every
    TOML file. Paths are from the repository root.
    """
    lines = cargo_manifest_lines(repo_root, crate)
    if lines is None:
        return None, []
    script = "build.rs"
    declared: list[str] = []
    for table, line in lines:
        if table == "package" and _CARGO_BUILD_OFF.match(line):
            script = None
            continue
        value = _CARGO_STRING_VALUE.match(line)
        if not value:
            continue
        key, rel = value.groups()
        if table == "package" and key == "build":
            script = rel
        elif table in ("lib", "bin") and key == "path":
            declared.append(posixpath.normpath(f"{crate}/{rel}"))
    if script is not None:
        script = posixpath.normpath(f"{crate}/{script}")
        if not (repo_root / script).is_file():
            script = None
    return script, declared


def cargo_manifest_lines(repo_root: Path, crate: str):
    """Each line of the manifest of `crate` that heads no table, with the name of
    the table it is in, and `None` where the manifest cannot be read."""
    try:
        text = (repo_root / crate / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return None
    table = ""
    lines = []
    for line in text.splitlines():
        header = _CARGO_TABLE.match(line.strip())
        if header:
            table = header.group(1)
        else:
            lines.append((table, line))
    return lines


def cargo_test_root(repo_root: Path, crate: str, name: str):
    """The root file of the integration test target `name` of `crate`, from the
    repository root, by cargo's rules ("Configuring a target"): the `path` of the
    `[[test]]` table of that name, else `tests/<name>.rs` or
    `tests/<name>/main.rs`, which cargo takes for a target by itself unless
    `[package] autotests` is `false`: the files of such a package are modules of
    the targets it names (docs/adr/0245, the amendment of 2026-12-27 on the
    groups). `None` for a name that is no target."""
    named = path = None
    found_by_itself = True
    declared: dict[str, str] = {}
    for table, line in cargo_manifest_lines(repo_root, crate) or ():
        if table == "package" and re.match(r"autotests\s*=\s*false\b", line):
            found_by_itself = False
        value = _CARGO_TARGET_FIELD.match(line.strip())
        if table != "test" or not value:
            continue
        # A table holds each key once, so a key read again is the next table's.
        if value.group(1) == "name":
            named, path = value.group(2), path if named is None else None
        elif value.group(1) == "path":
            named, path = named if path is None else None, value.group(2)
        if named is not None and path is not None:
            declared[named] = path
            named = path = None
    if name in declared:
        return posixpath.normpath(f"{crate}/{declared[name]}")
    if found_by_itself:
        for root in (f"{crate}/tests/{name}.rs", f"{crate}/tests/{name}/main.rs"):
            if (repo_root / root).is_file():
                return root
    return None


def cargo_library_root(repo_root: Path, crate: str) -> str:
    """The root file of the library of `crate`: the `path` of its `[lib]` table,
    and `src/lib.rs`, where cargo looks for it, when the table names none."""
    for table, line in cargo_manifest_lines(repo_root, crate) or ():
        value = _CARGO_STRING_VALUE.match(line)
        if table == "lib" and value and value.group(1) == "path":
            return posixpath.normpath(f"{crate}/{value.group(2)}")
    return f"{crate}/src/lib.rs"


def rust_package_of(repo_root: Path, source: str) -> str:
    """The directory of the package that compiles `source`: the nearest one at
    or above it that holds a `Cargo.toml`, which is `CARGO_MANIFEST_DIR` to
    it."""
    here = posixpath.dirname(source)
    while here and not (repo_root / here / "Cargo.toml").is_file():
        here = posixpath.dirname(here)
    return here


def rust_included(repo_root: Path, source: str, text: str) -> list[str]:
    """The files the include macros of `text`, the Rust source at `source`,
    compile in, as paths from the repository root: a literal path, from the
    directory of `source`, and a path `concat!` builds, from there or from the
    package's own directory (`env!("CARGO_MANIFEST_DIR")`).

    A path a macro builds with an argument of its own (`concat!("scenarios/",
    $name, ".json")`) is said by no include: its values are where the macro is
    called, which for a macro no `#[macro_export]` names is the same source. So
    it stands for each string literal of `source` that completes it to a file,
    and, when none does, for every file under the directory its literal part
    names (`<dir>/**`). A path that starts with anything but a literal or the
    package's directory names no tracked file: `OUT_DIR`, where the build
    itself writes."""
    here = posixpath.dirname(source)
    paths = [posixpath.join(here, rel) for rel in _RUST_INCLUDE.findall(text)]
    for built in _RUST_INCLUDE_BUILT.findall(text):
        parts = [(m.group("literal"), m.group("crate"))
                 for m in _RUST_CONCAT_PART.finditer(built.strip())]
        base = here
        if parts and parts[0][1] is not None:
            base, parts = rust_package_of(repo_root, source), parts[1:]
        head = ""
        while parts and parts[0][0] is not None:
            head, parts = head + parts[0][0], parts[1:]
        if not head:
            continue
        head = posixpath.join(base, head.lstrip("/"))
        if not parts:
            paths.append(head)
            continue
        named: list[str] = []
        if all(literal is not None for literal, _ in parts[1:]):
            tail = "".join(literal for literal, _ in parts[1:])
            named = [path for value in dict.fromkeys(_RUST_PATH_LITERAL.findall(text))
                     if (repo_root / (path := posixpath.normpath(
                         head + value + tail))).is_file()]
        paths.extend(named or [f"{posixpath.dirname(head)}/**"])
    return list(dict.fromkeys(posixpath.normpath(path) for path in paths))


class _RustModule(NamedTuple):
    """One `mod <name>;` a Rust source declares (`_rust_source`)."""
    # Whether it is indented, which puts it in an inline module.
    inline: bool
    name: str
    # Whether an attribute of it says a build that is not a test leaves it out,
    # and whether one says a test does.
    not_built: bool
    not_in_test: bool
    # The file a `#[path]` names.
    path: str | None


class _RustSource(NamedTuple):
    """What a Rust source names, in its order (`_rust_source`)."""
    # The files its include macros compile in (`rust_included`).
    included: tuple[str, ...]
    # What it opens by its crate's directory, as it spells it
    # (`_MANIFEST_DIR_CONCAT`, `_MANIFEST_DIR_JOIN`).
    opened: tuple[str, ...]
    # The modules it declares in files of their own.
    modules: tuple[_RustModule, ...]


@read_once
def _rust_source(repo_root: Path, source: str):
    """What the Rust source at `source` names; `None` when it cannot be read."""
    try:
        text = (repo_root / source).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    modules = []
    lines = text.splitlines()
    for i, line in enumerate(lines):
        # The word first: a source is thousands of lines and declares a few.
        decl = _RUST_MOD_DECL.match(line) if "mod" in line else None
        if not decl:
            continue
        indent, name = decl.groups()
        above, not_built, not_in_test, path = i - 1, False, False, None
        while above >= 0 and _RUST_ATTRIBUTE.match(lines[above]):
            not_built |= bool(_RUST_NOT_BUILT.match(lines[above]))
            not_in_test |= bool(_RUST_NOT_IN_TEST.match(lines[above]))
            if (attr := _RUST_PATH_ATTR.match(lines[above])):
                path = attr.group(1)
            above -= 1
        modules.append(_RustModule(bool(indent), name, not_built, not_in_test, path))
    return _RustSource(*_rust_names(repo_root, source, text), tuple(modules))


def _rust_names(repo_root: Path, source: str, text: str):
    """`(included, opened)` of `text`, that of the Rust source at `source` or a
    part of it (`_RustSource`). Looked for over the whole of it: rustfmt breaks
    a long call over three lines."""
    return (tuple(rust_included(repo_root, source, text)),
            tuple(_MANIFEST_DIR_CONCAT.findall(text) + _MANIFEST_DIR_JOIN.findall(text)))


@read_once
def _rust_names_built(repo_root: Path, source: str):
    """`(included, opened)` of what a build that is not a test compiles of the
    Rust source at `source` (`without_test_modules`); `None` when it cannot be
    read."""
    try:
        text = (repo_root / source).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    return _rust_names(repo_root, source, without_test_modules(text))


def rust_module_walk(repo_root: Path, roots, test: bool = False,
                     texts: bool = True) -> tuple[list[str], list[str]]:
    """What a build that is not a test compiles from `roots`, by path.

    Walks the module tree the way rustc resolves it (the Rust Reference,
    "Modules"): `mod x;` in a crate root or a `mod.rs` is `x.rs` or
    `x/mod.rs` beside it, in any other file `f.rs` it is under `f/`, and a
    `#[path]` names the file relative to the directory of the file that
    declares it. A module whose attributes say `#[cfg(test)]` is not walked:
    a build that is not a test compiles none of it; nor one under
    `#[cfg(verus_only)]`, which only Verus sets. Every file walked is read
    for the paths of `include_str!`, `include_bytes!` and `include!`
    (`rust_included`). A declaration that is
    indented sits in an inline module, whose files this does not place, so
    the walk takes every source below the directory instead.

    A file a `#[path]` names finds its own modules beside itself, as a
    `mod.rs` does, and nothing else beside it is compiled: a build script that
    compiles three files of its crate's `src/` by path was read here as
    compiling all of it, and so as reading the whole tree (2026-12-26).

    Returns the files named by path (`#[path]` and include targets, which
    may lie outside `src/`; a directory as `<dir>/**` where a macro names a
    file of it), and every source the walk read, sorted, of which one may lie
    outside `src/` too, declared by a file a `#[path]` names. With `test` the
    roots are a test's, which compiles its `#[cfg(test)]` modules, so only
    `verus_only` leaves one out. Without `texts` what the include macros name
    is left out, as a reader that follows `mod` alone leaves it unopened.
    """
    root = repo_root.resolve()
    named: list[str] = []
    pending = [(r, [posixpath.dirname(r)]) for r in roots]
    seen: set[str] = set()

    def resolved(base, rel):
        try:
            return (repo_root / base).joinpath(rel).resolve() \
                .relative_to(root).as_posix()
        except ValueError:
            return None

    def sources_below(folder):
        return [p for p in tracked_paths(repo_root, folder) if p.endswith(".rs")]

    while pending:
        source, owns = pending.pop()
        if source in seen:
            continue
        seen.add(source)
        says = _rust_source(repo_root, source)
        if says is None:
            continue
        here = posixpath.dirname(source)
        for included in says.included if texts else ():
            if (path := resolved("", included)) is not None:
                named.append(path)
                if path.endswith(".rs"):
                    pending.append((path, owns))
        for module in says.modules:
            if module.not_in_test if test else module.not_built:
                continue
            if module.inline:
                for folder in owns:
                    pending.extend((p, [p[:-3]]) for p in sources_below(folder))
                continue
            if module.path is not None:
                if (path := resolved(here, module.path)) is None:
                    continue
                named.append(path)
                pending.append((path, [posixpath.dirname(path)]))
                continue
            for folder in owns:
                below = f"{folder}/{module.name}"
                if (repo_root / f"{below}.rs").is_file():
                    pending.append((f"{below}.rs", [below]))
                elif (repo_root / f"{below}/mod.rs").is_file():
                    pending.append((f"{below}/mod.rs", [below]))
    return named, sorted(seen)


# ── What a build script reads ─────────────────────────────────────
#
# A crate's build script writes Rust the crate compiles, so what it reads
# changes what a build of the crate answers as the crate's sources do. Cargo is
# told it by the script as it runs (`rerun-if-changed`), which is after the choice
# of what a change reaches, so here it is read off the script's own text and off
# what the text names (`build_script_reads`):
#   * a string of the script, or of a module of it, that is a tracked file, or
#     a directory that holds one (`<dir>/**`), from the crate's directory, where
#     cargo runs the script, or from the root. A string in a module no build
#     script compiles (`#[cfg(test)]`) names nothing, and neither does a run of
#     `..` alone that ends at the root, which is where a script's paths start. A
#     run that ends between the crate and the root is not read (below): the
#     directory above a crate that stands inside another one is that crate, and
#     read as a tree it made the key of every gate that builds the generator the
#     whole of it;
#   * a string that is the name of a tree (docs/adr/0097), whose manifest is
#     `tools/codegen/trees/<name>.toml`: every manifest, since the generator
#     reads them all to find one, and what each generation of the tree's own
#     names (`tree_reads`): the documents and directories its arguments, its
#     members (`each`) and its set give, a placeholder of a member read as
#     `*`, and what the generator's command reads without being told
#     (`GENERATOR_COMMAND_READS`);
#   * what a document among those names in its turn (`documents_named_by`): a
#     file it imports, a child, a deployment's machine, and what that names;
#   * what the library the script calls opens beside those
#     (`library_files_beside`). The script says what it hands over, and the
#     file read can be named by the library alone, by a path it joins to what
#     it was handed: `render_harness` of sce-build is given the directory
#     `tests/forge/resources` and reads `conformance/numerical_reference.json`
#     from the directory above it, and no string of the script holds that
#     name. So each relative path the script's build dependencies join by name
#     (`library_joined_paths`) is looked for from the directory of everything
#     above that is read, from the crate's own, and from every directory above
#     one of these, and a tracked file found there is read.
# What a run of the generator reads beside its documents (the templates, the
# schemas, the standard documents) is what `sce-build` embeds, which the build of
# each of these crates links: `generator_witness_globs` names it.
#
# A script that has a tree written and names none that has a manifest, one that
# goes up by `..` alone to a directory between its crate and the root (what it
# joins there is looked for from the crate and from the root, and stands in
# neither; `"../name"` in one string is read), and a generation none of whose
# words is a tracked path, are not read: the answer is the whole tree (`**`),
# the direction that runs a gate rather than losing it, and
# `every-build-script-of-the-workspace-is-read` in the registry's self-test
# refuses one by name. What the text cannot say at all, bx says: a
# unit runs in a copy of its inputs and a read outside them is "could not
# measure" (bx RFC 0020, 5.2), never a pass. That is a file whose path is
# computed from no string, and a directory a library names by a join and lists
# outside what it was handed: `tests` and `tools` are among the names
# sce-build joins, for its command line's own use, and taken as directories
# here they would make the key the tree.
#
# Measured 2026-12-25 against the action cache's own record of what each run of
# the generator read: 1538 runs for Rust, of 2026-11-12 to 2026-12-22, read 1288
# tracked files 102464 times, and what is derived here for the workspace gives
# every one. They are of the trees `rust-w3c`, `rust-integration` and
# `rust-static-datamodel`; the cache held no run of the others. A run of the
# gate `workspace-compiles` the same day, its reads followed, looked at 8204
# files and directories, and all but one were given: the oracle above, which
# the library names and which no rule here asked the library for.
TREE_MANIFESTS = "tools/codegen/trees"
# A string of `..` alone, and a run of them, each joined to the one before it, by
# which a script goes up (`.join("..").join("..")`).
_RUST_DOTS = r'"\.{1,2}(?:/\.{1,2})*/?"'
_RUST_CLIMB = re.compile(
    _RUST_DOTS + r"(?:\s*,?\s*\)\s*\.join\(\s*" + _RUST_DOTS + r")*")
# What a script calls to have trees written into its output directory
# (`sce_gen_commands::action::build_script`).
_WRITES_TREES = "materialize_trees("
# What a command of the generator reads that no argument of it names:
# `generate-w3c` finds the conformance registry and the documents under the
# checkout it is given (`W3C_REGISTRY_RELATIVE_PATH` in
# sce-build/crates/emit/src/w3c_registry.rs, and `resources` beside it, which
# `cmd_generate_w3c` joins to the root; `w3c_reads` there says it reads every
# file of the directory).
GENERATOR_COMMAND_READS = {
    "generate-w3c": ("tests/w3c/conformance/fixtures.json", "resources/**"),
}
# The keys of a generation whose strings say what it reads; `place` and `keep`
# say where what it writes goes.
_GENERATION_INPUT_KEYS = ("each", "arguments", "environment", "set")
_TOML_STRING_OR_COMMENT = re.compile(r'"([^"\n]*)"|\'([^\'\n]*)\'|#[^\n]*')
_TOML_ASSIGNMENT = re.compile(r"^([A-Za-z_][A-Za-z0-9_-]*)\s*=\s*(.*)$")
_MEMBERS_ARE_PATHS = re.compile(r"\b(?:paths|catalog)\s*=")
# What a document can name another file by, and the documents read for it: a
# path anywhere in one, and in a JSON file a whole string, which is how a
# catalog names a document. A standard document is `sce:std/<path>`, a file of
# stdlib/. Prose is named by a document's remarks and read by no generation.
_DOCUMENT_REFERENCE = re.compile(
    r"(?:sce:std/)?[\w@+.-]+(?:/[\w@+.-]+)*\.[A-Za-z][A-Za-z0-9]*")
_JSON_REFERENCE = re.compile(r'"((?:sce:std/)?[\w@+./-]{1,240}\.[A-Za-z][A-Za-z0-9]*)"')
_DOCUMENT_SUFFIXES = (".scxml", ".xml", ".yaml", ".yml", ".json")
_STANDARD_DOCUMENT = "sce:std/"


def tracked_directories(tracked) -> set[str]:
    """Every directory that holds a path of `tracked`, at any depth."""
    found: set[str] = set()
    for path in tracked:
        above = posixpath.dirname(path)
        while above and above not in found:
            found.add(above)
            above = posixpath.dirname(above)
    return found


def tree_generations(text: str) -> list[dict[str, str]]:
    """The generations a tree's manifest `text` declares, each the text of its
    values by key, in the order written. Read by its lines, as the registry
    reads every TOML file: a `[[generation]]` header opens one and any other
    header closes it, and a line that starts with a key opens that key's
    value."""
    generations: list[dict[str, str]] = []
    key = None
    for line in text.splitlines():
        if _CARGO_TABLE.match(line.strip()):
            key = None
            if line.strip() == "[[generation]]":
                generations.append({})
                key = ""
            continue
        if key is None:
            continue
        if assigned := _TOML_ASSIGNMENT.match(line):
            key, line = assigned.groups()
        if key:
            generations[-1][key] = generations[-1].get(key, "") + line + "\n"
    return generations


def toml_strings(value: str) -> list[str]:
    """The strings the TOML value `value` holds, in its order; one in a
    comment is none of it."""
    return [double or single for double, single
            in _TOML_STRING_OR_COMMENT.findall(value) if double or single]


def tree_reads(repo_root: Path, tree: str, tracked, directories):
    """What the generations of the tree `tree` are given to read, as input
    patterns, and the directories listed to find their members (`<dir>/`).
    A word is a path when it is one as written, a file or a directory, or when
    it holds a member's placeholder or a `*` below a directory; the output
    directory is none. `["**"]` for a manifest that declares no generation,
    or one with a generation none of whose words is a path (see "What a build
    script reads")."""
    try:
        text = (repo_root / TREE_MANIFESTS / f"{tree}.toml").read_text(encoding="utf-8")
    except OSError:
        return ["**"], []
    globs: list[str] = []
    listed: list[str] = []
    generations = tree_generations(text)
    for generation in generations:
        words = {key: toml_strings(generation.get(key, ""))
                 for key in _GENERATION_INPUT_KEYS}
        given = [path for command in words["arguments"][:1]
                 for path in GENERATOR_COMMAND_READS.get(command, ())]
        # A member that is itself a path makes a placeholder stand for more
        # than one component: one of `paths` or of a `catalog`, or of a `list`
        # written with one. One of `directories` or `files` is a name.
        deep = _MEMBERS_ARE_PATHS.search(generation.get("each", "")) is not None \
            or any("/" in word and "*" not in word for word in words["each"])
        for key in _GENERATION_INPUT_KEYS:
            for word in words[key]:
                if "{out}" in word:
                    continue
                if word.startswith(_STANDARD_DOCUMENT):
                    word = f"stdlib/{word[len(_STANDARD_DOCUMENT):]}"
                parts = word.split("/")
                wild = next((i for i, part in enumerate(parts)
                             if "*" in part or "{" in part), None)
                head = "/".join(parts[:wild])
                if wild is None:
                    if word in tracked:
                        given.append(word)
                    elif word in directories:
                        given.append(f"{word}/**")
                elif head in directories:
                    given.append(f"{head}/**" if deep and "{" in word
                                 else re.sub(r"\{[^{}]*\}", "*", word))
                    if key != "arguments":
                        listed.append(f"{head}/")
        if not given:
            return ["**"], []
        globs.extend(given)
    return (list(dict.fromkeys(globs)) if generations else ["**"],
            list(dict.fromkeys(listed)))


def paths_given(ordered: list[str], pattern: str) -> list[str]:
    """The paths of `ordered`, sorted, that the pattern `pattern` matches: looked
    for among those that start with what the pattern holds before its first
    `*`, so that a tree is asked no path outside it."""
    head = pattern.split("*", 1)[0]
    at = bisect.bisect_left(ordered, head)
    match = glob_to_regex(pattern).match
    found = []
    while at < len(ordered) and ordered[at].startswith(head):
        if match(ordered[at]):
            found.append(ordered[at])
        at += 1
    return found


def paths_given_by(ordered: list[str], patterns) -> set[str]:
    """The paths of `ordered`, sorted, that one of `patterns` matches
    (`paths_given`). What asks whether a pattern gives a path, of many paths
    and many patterns, asks it so: a pattern looks only where its paths are,
    where every path tried against every pattern is their product."""
    return {path for pattern in patterns for path in paths_given(ordered, pattern)}


_REFERENCES: dict[tuple[str, str], list[str]] = {}


def document_references(repo_root: Path, document: str, tracked) -> list[str]:
    """The tracked files the document at `document` names: each path its text
    holds outside a comment, from its own directory, or from the root's stdlib/
    for a standard document, and, for a fixture catalog
    (tests/forge/conformance/fixtures.json), from the `resources` directory
    beside its own, where its documents are. Read once a document and root."""
    key = (str(repo_root.resolve()), document)
    if key not in _REFERENCES:
        try:
            text = (repo_root / document).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            text = ""
        if document.endswith((".scxml", ".xml")):
            text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
        elif document.endswith((".yaml", ".yml")):
            text = shell_code(text)
        reference = _JSON_REFERENCE if document.endswith(".json") else _DOCUMENT_REFERENCE
        here = posixpath.dirname(document)
        bases = [here, posixpath.join(posixpath.dirname(here), "resources")]
        found: list[str] = []
        for word in dict.fromkeys(reference.findall(text)):
            if word.startswith(_STANDARD_DOCUMENT):
                named = [f"stdlib/{word[len(_STANDARD_DOCUMENT):]}"]
            else:
                named = [posixpath.normpath(posixpath.join(base, word))
                         for base in bases]
            found.extend(p for p in named if p in tracked and not p.endswith(".md"))
        _REFERENCES[key] = list(dict.fromkeys(found))
    return list(_REFERENCES[key])


def documents_named_by(repo_root: Path, globs, ordered: list[str], tracked) -> list[str]:
    """The files the documents `globs` give name, and those name in their turn
    (`document_references`), that `globs` does not give, sorted. `ordered` is
    `tracked`, every tracked path, sorted."""
    given = paths_given_by(ordered, globs)
    pending = [p for p in given if p.endswith(_DOCUMENT_SUFFIXES)]
    seen = set(pending)
    named: set[str] = set()
    while pending:
        for path in document_references(repo_root, pending.pop(), tracked):
            if path not in given:
                named.add(path)
            if path.endswith(_DOCUMENT_SUFFIXES) and path not in seen:
                seen.add(path)
                pending.append(path)
    return sorted(named)


# A path a Rust source builds by name: what starts one or is joined to one, and
# what is joined to that in turn, each a literal or a constant
# (`dir.join("conformance").join("deploy.yaml")`, `root.join(REGISTRY)`), over
# as many lines as rustfmt gives it.
_RUST_PATH_NAME = r'\(\s*&?(?:"[^"\\\n]*"|(?:\w+::)*[A-Z][A-Z0-9_]*)\s*,?\s*\)'
_RUST_JOINED_PATH = re.compile(
    r"(?:Path::new|PathBuf::from|\.join|\.with_file_name)" + _RUST_PATH_NAME
    + r"(?:\s*\.join" + _RUST_PATH_NAME + r")*")
_RUST_JOINED_NAME = re.compile(
    r'\(\s*&?(?:"([^"\\\n]*)"|(?:\w+::)*([A-Z][A-Z0-9_]*))\s*,?\s*\)')
_RUST_TEXT_CONSTANT = re.compile(
    r"(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:\s*&(?:'static\s+)?str\s*=\s*"
    r'"([^"\\\n]*)"')


def _built_code(text: str) -> str:
    """What of `text`, a Rust source, a build that is not a test compiles:
    without its test modules (`without_test_modules`) and its comment lines."""
    return "\n".join(line for line in without_test_modules(text).splitlines()
                     if not line.lstrip().startswith("//"))


_JOINED_CACHE: dict[tuple[str, tuple[str, ...]], list[str]] = {}


def library_joined_paths(repo_root: Path, crates, names) -> list[str]:
    """The relative paths the libraries of `crates` build by name
    (`_RUST_JOINED_PATH`) that end in one of `names`, the names of the tracked
    files, sorted: of every source of their module trees as a build that is not
    a test compiles them. A constant stands for each value one of its name has
    in these crates, and a path that holds one with none is left out. Read once
    a set of crates and root: every build script of the workspace links the
    same generator."""
    key = (str(repo_root.resolve()), tuple(sorted(crates)))
    if key in _JOINED_CACHE:
        return list(_JOINED_CACHE[key])
    texts: list[str] = []
    constants: dict[str, list[str]] = {}
    for crate in key[1]:
        roots = list(cargo_build_targets(repo_root, crate)[1])
        if (repo_root / crate / "src/lib.rs").is_file():
            roots.append(f"{crate}/src/lib.rs")
        for source in rust_module_walk(repo_root, roots)[1]:
            try:
                text = (repo_root / source).read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                continue
            texts.append(text)
            for name, value in _RUST_TEXT_CONSTANT.findall(text):
                constants.setdefault(name, []).append(value)

    def spelled(text: str) -> set[str]:
        found: set[str] = set()
        for path in dict.fromkeys(_RUST_JOINED_PATH.findall(text)):
            heads = [""]
            for literal, constant in _RUST_JOINED_NAME.findall(path):
                values = constants.get(constant, []) if constant else [literal]
                heads = [posixpath.join(head, value)
                         for head in heads for value in dict.fromkeys(values)]
            found.update(p for p in heads if posixpath.basename(p) in names
                         and not p.startswith("/"))
        return found

    # The test modules of a source are cut out only where the whole of it names
    # a file at all: lexing every source of the generator takes seconds.
    _JOINED_CACHE[key] = sorted({
        path for text in texts if spelled(text)
        for path in spelled(_built_code(text))})
    return list(_JOINED_CACHE[key])


def library_files_beside(repo_root: Path, crate: str, handed, tracked) -> list[str]:
    """The tracked files the libraries the build script of `crate` links open
    beside the paths `handed`, sorted: each path they build by name
    (`library_joined_paths`), from the crate's directory, from the directory of
    each of `handed`, and from every directory above one of these. The
    libraries are the build dependencies of `crate` in this repository and what
    these link. See "What a build script reads"."""
    joined = library_joined_paths(repo_root, cargo_build_closure(
        repo_root, cargo_path_deps(repo_root, crate, _CARGO_BUILD_DEP_TABLE)),
        {posixpath.basename(path) for path in tracked})
    beside = tracked_directories([f"{crate}/build.rs", *handed]) | {""}
    return sorted({path for base in beside for name in joined
                   if (path := posixpath.normpath(posixpath.join(base, name)))
                   in tracked})


_SCRIPT_READS_CACHE: dict[tuple[str, str], tuple[list[str], list[str]]] = {}


def build_script_reads(repo_root: Path, crate: str) -> tuple[list[str], list[str]]:
    """`(reads, listings)`: what the build script of `crate` reads that changes
    what it writes, as input patterns, and the directories it lists to find
    some of it, which are no answer of their own. Both empty for a crate with
    no build script. See "What a build script reads". Read once a crate and
    root."""
    key = (str(repo_root.resolve()), crate)
    if key not in _SCRIPT_READS_CACHE:
        _SCRIPT_READS_CACHE[key] = _build_script_reads(repo_root, crate)
    reads, listed = _SCRIPT_READS_CACHE[key]
    return list(reads), list(listed)


def climbs_between(crate: str, code: str) -> bool:
    """Whether `code`, a build script's of `crate`, goes up by `..` alone to a
    directory above the crate and below the root of the checkout. See "What a
    build script reads"."""
    here = posixpath.normpath(crate)
    for run in _RUST_CLIMB.findall(code):
        steps = [dots.strip('"') for dots in re.findall(_RUST_DOTS, run)]
        end = posixpath.normpath(posixpath.join(here, *steps))
        if end not in (here, ".") and end.split("/", 1)[0] != "..":
            return True
    return False


def _build_script_code(repo_root: Path, crate: str) -> list[str]:
    """What cargo builds of each source of the build script of `crate`
    (`_built_code`), none for a crate with no build script."""
    script, _ = cargo_build_targets(repo_root, crate)
    if script is None:
        return []
    found = []
    for source in rust_module_walk(repo_root, [script])[1]:
        try:
            found.append(_built_code((repo_root / source).read_text(encoding="utf-8")))
        except (OSError, UnicodeDecodeError):
            continue
    return found


def trees_named_in(repo_root: Path, code: list[str]) -> list[str]:
    """The trees a build script names that has any written (`_WRITES_TREES`), of
    `code`, its sources (`_build_script_code`): each word of a string of it that
    is the name of a manifest under `TREE_MANIFESTS`, once."""
    if not any(_WRITES_TREES in text for text in code):
        return []
    tracked = set(tracked_paths(repo_root, TREE_MANIFESTS))
    return list(dict.fromkeys(
        word for text in code for word in _RUST_PATH_LITERAL.findall(text)
        if f"{TREE_MANIFESTS}/{word}.toml" in tracked))


def trees_of_two_crates(repo_root: Path) -> dict[str, list[str]]:
    """Each tree the build scripts of two crates or more have written, with the
    directories of those crates, over every crate the checkout holds."""
    writers: dict[str, list[str]] = {}
    for manifest in tracked_paths(repo_root, "*Cargo.toml"):
        crate = posixpath.dirname(manifest) or "."
        for tree in trees_named_in(repo_root, _build_script_code(repo_root, crate)):
            writers.setdefault(tree, []).append(crate)
    return {tree: crates for tree, crates in sorted(writers.items())
            if len(crates) > 1}


def _build_script_reads(repo_root: Path, crate: str) -> tuple[list[str], list[str]]:
    code_of_script = _build_script_code(repo_root, crate)
    if not code_of_script:
        return [], []
    ordered = sorted(tracked_paths(repo_root))
    tracked = set(ordered)
    directories = tracked_directories(ordered)
    globs: list[str] = []
    listed: list[str] = []
    for code in code_of_script:
        if climbs_between(crate, code):
            return ["**"], []
        for word in dict.fromkeys(_RUST_PATH_LITERAL.findall(code)):
            if not set(word.split("/")) - {"", ".", ".."}:
                continue
            for base in (crate, ""):
                path = posixpath.normpath(posixpath.join(base, word))
                if path in tracked:
                    globs.append(path)
                elif path in directories:
                    globs.append(f"{path}/**")
    trees = trees_named_in(repo_root, code_of_script)
    if any(_WRITES_TREES in code for code in code_of_script):
        if not trees:
            return ["**"], []
        globs.append(f"{TREE_MANIFESTS}/**")
    for tree in trees:
        reads, members = tree_reads(repo_root, tree, tracked, directories)
        globs.extend(reads)
        listed.extend(members)
    globs = list(dict.fromkeys(globs))
    named = documents_named_by(repo_root, globs, ordered, tracked)
    given = paths_given_by(ordered, globs)
    beside = [path for path in library_files_beside(
        repo_root, crate, given.union(named), tracked)
        if path not in given and path not in named]
    globs.extend(beside)
    return (globs + documents_named_by(repo_root, globs, ordered, tracked),
            list(dict.fromkeys(listed)))


_CARGO_MEMBERS = re.compile(r"^\s*members\s*=\s*\[(.*?)\]", re.S | re.M)


@read_once
def cargo_workspace_manifests(repo_root: Path) -> list[str]:
    """The manifests cargo reads to load this workspace: the root's and each
    member's (`[workspace] members`, its globs expanded), sorted.

    A build of any member loads them all, and a crate outside the workspace
    that names a member as a path dependency reads the member's and, for the
    fields the member inherits, the root's. Named one by one rather than as
    `**/Cargo.toml`, which also names the manifests of crates no build here
    loads (a probe with a workspace of its own, a submodule's)."""
    root = repo_root / "Cargo.toml"
    try:
        text = root.read_text(encoding="utf-8")
    except OSError:
        return []
    section = text.split("[workspace]", 1)[1] if "[workspace]" in text else ""
    section = re.split(r"^\[(?!workspace\])", section, maxsplit=1, flags=re.M)[0]
    found = _CARGO_MEMBERS.search(section)
    members = re.findall(r'"([^"]+)"', re.sub(r"#[^\n]*", "", found.group(1))) \
        if found else []
    manifests = ["Cargo.toml"]
    for member in members:
        for path in sorted(repo_root.glob(member)) if "*" in member \
                else [repo_root / member]:
            if (path / "Cargo.toml").is_file():
                manifests.append(f"{path.relative_to(repo_root)}/Cargo.toml")
    return sorted(dict.fromkeys(manifests))


def cargo_build_closure(repo_root: Path, crates) -> list[str]:
    """`crates` and the path dependencies a build of them compiles
    (`cargo_path_deps`), transitively, sorted."""
    closure: list[str] = []
    pending = list(crates)
    while pending:
        crate = pending.pop()
        if crate in closure:
            continue
        closure.append(crate)
        pending.extend(cargo_path_deps(repo_root, crate))
    return sorted(closure)


def cargo_build_globs(repo_root: Path, crates, in_workspace=True) -> list[str]:
    """What a cargo build of `crates` reads, as globs: as members of this
    workspace (`in_workspace`), or as path dependencies of a crate outside it.

    See "What a build reads". Exact paths a directory glob already covers
    are left out, so each file is named once.
    """
    closure = cargo_build_closure(repo_root, crates)
    globs = [".cargo/**"] + (["Cargo.lock"] if in_workspace else [])
    named: list[str] = (cargo_workspace_manifests(repo_root) if in_workspace
                        else ["Cargo.toml"]) + [
        f"{crate}/Cargo.toml" for crate in sorted(closure)]
    if reaches_the_generators_core(closure):
        named.extend(generator_witness_globs(repo_root))
    trees: list[str] = []
    roots: list[str] = []
    for crate in sorted(closure):
        trees.append(f"{crate}/src/**")
        script, declared = cargo_build_targets(repo_root, crate)
        declared = declared + ([script] if script else [])
        named.extend(declared + build_script_reads(repo_root, crate)[0])
        roots.extend(declared)
        roots.extend(p for p in ([f"{crate}/src/lib.rs", f"{crate}/src/main.rs"]
                                 + tracked_paths(repo_root, f"{crate}/src/bin"))
                     if p.endswith(".rs") and p not in declared
                     and (repo_root / p).is_file())
    reached, compiled = rust_module_walk(repo_root, roots)
    named.extend(reached + compiled)
    for tree in dict.fromkeys(trees):
        # A tree beneath another one adds nothing to it.
        if not any(other != tree and glob_to_regex(other).match(tree[:-3])
                   for other in trees):
            globs.append(tree)
    wide = [g for g in globs + named if "*" in g]
    covered = [glob_to_regex(g) for g in wide]
    out = list(globs)
    for g in named:
        if "*" in g or not any(p.match(g) for p in covered):
            out.append(g)
    return list(dict.fromkeys(out))


_BUILT_CACHE: dict[tuple[str, str], list[str]] = {}


def built_inputs(repo_root: Path, name: str) -> list[str]:
    """The globs a gate that `builds` `name` reads for it (`BUILT_INPUTS`)."""
    key = (str(repo_root.resolve()), name)
    if key not in _BUILT_CACHE:
        configure, crates, in_workspace = BUILT_INPUTS[name]
        joined = list(dict.fromkeys(
            list(configure) + (cargo_build_globs(repo_root, crates, in_workspace)
                               if crates else [])))
        # An exact path a tree of the other half already covers is named once.
        trees = [glob_to_regex(g) for g in joined if "*" in g]
        _BUILT_CACHE[key] = [g for g in joined
                             if "*" in g or not any(p.match(g) for p in trees)]
    return list(_BUILT_CACHE[key])


# ── What a build reads that does not select it ─────────────────────
#
# A gate's trigger is what can change its verdict; its key has to hold every
# file its run looks at, or bx's trace calls the run "could not measure" (bx
# RFC 0020, 5.2). For a cargo build the two differ, and the difference is
# cargo's own, so it is derived here from the manifests as the trigger half is
# and joins the KEY of a gate, never its trigger:
#   * loading the workspace (the Cargo Book, "Target auto-discovery"): every
#     package the resolver loads, which is each member and each package a
#     member names by `path` in any dependency table, dev-dependencies
#     included (`cargo_loaded_packages`). Of each, cargo reads the manifest,
#     looks for `src/lib.rs` and `src/main.rs`, looks for `build.rs` when
#     `[package] build` does not name the script and for a readme when
#     `[package] readme` does not name one, and lists `src/bin/`,
#     `tests/`, `examples/` and `benches/` where they exist, with each
#     `<dir>/<name>/main.rs` a listed directory holds
#     (`cargo_package_load_reads`). It compiles none of that unless it builds
#     the package, so an edit there changes no verdict of these gates and
#     selects none of them;
#   * a build script cargo has not run in that target directory before: no
#     earlier run has told cargo what the script reads (`rerun-if-changed`),
#     and a script that has told it nothing is fingerprinted by every file of
#     its package (the Cargo Book, "Build Scripts", "Change Detection"), so a
#     crate the build compiles that has a build script is read whole
#     (`<crate>/**`), and each directory from the root down to it is listed,
#     as cargo finds the files of a package inside a git repository (measured
#     in bx RFC 0020, 4.2, the amendment of 2026-12-22);
#   * a build script cargo has run in that target directory before, which the
#     second cargo command of a gate meets, and the first in a directory an
#     earlier run left: to know whether it has to run again cargo asks each path
#     the script told it (`rerun-if-changed`) for its time, and a path that is a
#     directory it walks whole ("Change Detection" again), listing every
#     directory below and asking every file there. A script that writes trees
#     tells it the directories its trees find their members in (`watched_paths`
#     in sce-build/crates/commands/src/action/build_script.rs), so each of those is
#     read whole (`<dir>/**`), whatever pattern the members are found by.
#     Measured 2026-12-26: in the first landing of `workspace-compiles` as two
#     commands bx named 78 listings its key did not give, which are the
#     directories of `integration_resources/`: the key held their documents as
#     `integration_resources/*/*.scxml`, which gives no listing. The run was no
#     verdict, and the unit ran again in the whole tree, 1390 s.
# Measured 2026-11-24 with `bx --checks prepush --learn` (bx 340e9f9e):
# `forge-c11` and `forge-cpp` read every member's manifest and target roots,
# their `tests/` and `examples/` listings, and every file of `sce-build`, of
# which the triggers named only what the generator compiles.
#
# One function says it (`cargo_reads_beside`), whoever runs cargo: a shared
# build a gate names in `builds` (`built_reads`), and a cargo command of the
# gate's own script (`cargo_command_loads_in`, "What a gate's cargo commands
# read" below).
_CARGO_ANY_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?(?:dependencies|build-dependencies|dev-dependencies)"
    r"(?:\.[A-Za-z0-9_-]+)?\]\s*$")
# The directories cargo lists in a package it loads, for the targets its
# manifest does not name.
CARGO_TARGET_DIRS = {"bin": "src/bin", "test": "tests", "example": "examples",
                     "bench": "benches"}
CARGO_DISCOVERED_DIRS = tuple(CARGO_TARGET_DIRS.values())
_CARGO_TARGET_TABLE = re.compile(r"^\[\[(bin|test|example|bench)\]\]")
_CARGO_TARGET_FIELD = re.compile(r'^(name|path)\s*=\s*"([^"]+)"')
# The readmes cargo looks for in a package whose manifest names none, in its
# order, up to the first that is there (the Cargo Book, "The readme field").
CARGO_README_FILES = ("README.md", "README.txt", "README")


def pattern_gives(pattern: str, read: str) -> bool:
    """Whether the input pattern `pattern` gives a unit what `read` names, as
    bx reads both (bx RFC 0020, 4.2). A file is given by a pattern that
    matches it and by no listing. The listing of a directory (`<dir>/`, `./`
    for the root) is given by a listing pattern that matches the directory,
    and by `<head>/**` for the head and every directory under it, since that
    gives every entry they hold; `<dir>/*` gives a directory's files and no
    listing of it, for it matches no file of a directory new in it."""
    if not read.endswith("/"):
        return not pattern.endswith("/") and \
            glob_to_regex(pattern).match(read) is not None
    if set(pattern.rstrip("/").split("/")) == {"**"}:
        return True
    if "./" in (pattern, read):
        return pattern == read
    if pattern.endswith("/"):
        return glob_to_regex(pattern[:-1]).match(read[:-1]) is not None
    return pattern.endswith("/**") and \
        glob_to_regex(pattern).match(f"{read}x") is not None


def reads_left_out(patterns, reads, tracked) -> list[str]:
    """What of `reads` no input pattern of `patterns` gives
    (`pattern_gives`), sorted: a file or a listing by its own name, and of a
    tree (`<head>/**`), each path of `tracked` under it and the listing of
    each directory that holds one, since what reads a tree whole finds its
    files by listing it."""
    given = set(patterns)
    wanted: set[str] = set()
    for read in reads:
        if read in given:
            continue
        if not read.endswith("/**"):
            wanted.add(read)
            continue
        held = glob_to_regex(read)
        for path in tracked:
            if held.match(path):
                wanted.add(path)
                above = posixpath.dirname(path)
                while held.match(f"{above}/x"):
                    wanted.add(f"{above}/")
                    above = posixpath.dirname(above)
    return sorted(read for read in wanted
                  if not any(pattern_gives(p, read) for p in given))


@read_once
def cargo_loaded_packages(repo_root: Path) -> list[str]:
    """The packages cargo loads to resolve this workspace, sorted: each member
    (`cargo_workspace_manifests`) and each package one names by `path` in any
    dependency table, `[dev-dependencies]` included, transitively. Read by
    lines, as `cargo_path_deps` reads a manifest; a path outside the
    repository names no tracked file and is left out."""
    members = [m[:-len("/Cargo.toml")] for m in cargo_workspace_manifests(repo_root)
               if m != "Cargo.toml"]
    seen: list[str] = []
    pending = list(members)
    while pending:
        package = pending.pop()
        if package in seen or package.startswith("../") or package == "..":
            continue
        seen.append(package)
        try:
            text = (repo_root / package / "Cargo.toml").read_text(encoding="utf-8")
        except OSError:
            continue
        in_deps = False
        for line in text.splitlines():
            stripped = line.strip()
            if stripped.startswith("["):
                in_deps = bool(_CARGO_ANY_DEP_TABLE.match(stripped))
                continue
            if in_deps and not stripped.startswith("#"):
                pending.extend(posixpath.normpath(f"{package}/{rel}")
                               for rel in _CARGO_PATH_VALUE.findall(stripped))
    return sorted(seen)


def cargo_package_load_reads(repo_root: Path, package: str) -> list[str]:
    """What cargo reads of `package` to load it, built or not, as input
    patterns: the manifest, the target roots and the readme it looks for that
    are tracked, and a listing (`<dir>/`, bx RFC 0020 4.2) of each discovery
    directory that holds a tracked file, with the `<name>/main.rs` of each
    target directory in it. See "What a build reads that does not select
    it"."""
    try:
        text = (repo_root / package / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return []
    table, named = "", set()
    for line in text.splitlines():
        header = _CARGO_TABLE.match(line.strip())
        if header:
            table = header.group(1)
        elif table == "package" and (
                field := re.match(r"^\s*(build|readme)\s*[.=]", line)):
            named.add(field.group(1))
    tracked = set(tracked_paths(repo_root, package))
    reads = [f"{package}/Cargo.toml"]
    looked_for = ["src/lib.rs", "src/main.rs"]
    if "build" not in named:
        looked_for.append("build.rs")
    if "readme" not in named:
        looked_for.extend([r for r in CARGO_README_FILES
                           if f"{package}/{r}" in tracked][:1])
    reads.extend(f"{package}/{rel}" for rel in looked_for
                 if f"{package}/{rel}" in tracked)
    for folder in CARGO_DISCOVERED_DIRS:
        prefix = f"{package}/{folder}/"
        held = sorted(p for p in tracked if p.startswith(prefix))
        if held:
            reads.append(prefix)
            reads.extend(p for p in held
                         if re.fullmatch(r"[^/]+/main\.rs", p[len(prefix):]))
    return reads


@read_once
def workspace_load_reads(repo_root: Path) -> list[str]:
    """What cargo reads to load this workspace, as input patterns:
    `cargo_package_load_reads` of every package it loads, whichever of them a
    command builds: every cargo command as a member of the workspace loads it
    whole."""
    return [read for package in cargo_loaded_packages(repo_root)
            for read in cargo_package_load_reads(repo_root, package)]


def cargo_reads_beside(repo_root: Path, crates, in_workspace=True) -> list[str]:
    """What cargo reads for a build of `crates` beside what changes its answer
    (`cargo_build_globs`), as input patterns: the workspace's load
    (`workspace_load_reads`) for a build as members of this workspace, and,
    for each crate the build compiles that has a build script, the whole of it,
    the listing of each directory above it, and the whole of each directory the
    script lists, which it has cargo watch. The one derivation, for a
    build a gate names and for a command its script runs. See "What a build
    reads that does not select it"."""
    reads = workspace_load_reads(repo_root) if in_workspace else []
    for crate in cargo_build_closure(repo_root, crates):
        if cargo_build_targets(repo_root, crate)[0] is not None:
            parts = crate.split("/")
            reads.append("./")
            reads.extend("/".join(parts[:depth]) + "/"
                         for depth in range(1, len(parts)))
            reads.append(f"{crate}/**")
            reads.extend(f"{listed}**" for listed
                         in build_script_reads(repo_root, crate)[1])
    return list(dict.fromkeys(reads))


def cargo_lone_targets(repo_root: Path) -> list[str]:
    """For each package cargo loads that has no `src/lib.rs` nor `src/main.rs`
    and whose manifest has no table of a target, the first of the targets cargo
    finds in the directories it lists, sorted. cargo refuses to load a package it
    finds no target of ("no targets specified in the manifest"), whatever it
    builds, and one is enough. A build that is given files alone needs it for
    the reason `cargo_named_targets` says."""
    lone: list[str] = []
    for package in cargo_loaded_packages(repo_root):
        tables = {table for table, _
                  in cargo_manifest_lines(repo_root, package) or ()}
        tracked = tracked_paths(repo_root, package)
        if tables & {"lib", *CARGO_TARGET_DIRS} or any(
                f"{package}/src/{root}.rs" in tracked for root in ("lib", "main")):
            continue
        found = [path for folder in CARGO_DISCOVERED_DIRS for path in tracked
                 if path.startswith(f"{package}/{folder}/") and re.fullmatch(
                     r"[^/]+\.rs|[^/]+/main\.rs", path[len(f"{package}/{folder}/"):])]
        lone.extend(found[:1])
    return sorted(lone)


def cargo_named_targets(repo_root: Path) -> list[str]:
    """The files of the targets a manifest cargo loads names without a `path`,
    sorted: a `[[test]]`, `[[example]]`, `[[bench]]` or `[[bin]]` table with a
    `name` alone. cargo finds each by looking in the target's directory, and
    refuses to load the workspace where there is none, whatever it builds. A
    build that is given the listing of the directory finds the name there
    (`cargo_package_load_reads`); one that is given files alone, as a bx action
    kept by its inputs is, needs the file."""
    named: list[str] = []
    for package in cargo_loaded_packages(repo_root):
        try:
            text = (repo_root / package / "Cargo.toml").read_text(encoding="utf-8")
        except OSError:
            continue
        targets: list[tuple[str, dict[str, str]]] = []
        fields = None
        for line in text.splitlines():
            stripped = line.strip()
            if stripped.startswith("["):
                kind = _CARGO_TARGET_TABLE.match(stripped)
                fields = {} if kind else None
                if kind:
                    targets.append((CARGO_TARGET_DIRS[kind.group(1)], fields))
                continue
            field = _CARGO_TARGET_FIELD.match(stripped)
            if fields is not None and field:
                fields[field.group(1)] = field.group(2)
        for folder, found in targets:
            if "path" in found or "name" not in found:
                continue
            named.extend(path for path in (
                f"{package}/{folder}/{found['name']}.rs",
                f"{package}/{folder}/{found['name']}/main.rs")
                if (repo_root / path).is_file())
    return sorted(named)


_READS_CACHE: dict[tuple[str, str], list[str]] = {}


def built_reads(repo_root: Path, name: str) -> list[str]:
    """What a gate that `builds` `name` reads for it beyond `built_inputs`
    (`cargo_reads_beside`). A pattern `built_inputs` or a wider one here
    already gives is left out. Empty for a build cargo does not run. See "What
    a build reads that does not select it"."""
    key = (str(repo_root.resolve()), name)
    if key not in _READS_CACHE:
        _, crates, in_workspace = BUILT_INPUTS[name]
        reads = cargo_reads_beside(repo_root, crates, in_workspace) if crates else []
        built = built_inputs(repo_root, name)
        trees = [g for g in built + reads if g.endswith("/**")]
        _READS_CACHE[key] = [
            p for p in reads
            if p not in built and not any(
                t != p and pattern_gives(t, p) for t in trees)]
    return list(_READS_CACHE[key])


# ── What a gate's own script reads: `searched_by` ─────────────────
#
# A gate that finds the files it judges by asking git (`git grep <what> --
# <pathspecs>`) reads every tracked path those pathspecs can name: the search
# opens each of them to answer, whichever hold a match today. Beside them it
# reads the files its script names one by one (the owner of a fact, the mirrors
# it compares). Both are written in one place, the script, so a gate names that
# script in `searched_by` and what it reads is derived from the text
# (`searched_reads`): each pathspec as an input pattern, and each tracked file
# the script or a library it sources names. They join the gate's KEY
# (`reads_of`), never its trigger: such a gate is started by every push on
# purpose (rule 3 in gate_registry.py), and what its run cannot open cannot
# move its verdict.
#
# Why a gate that asks git may be keyed on less than the tree: bx runs a unit
# that names inputs in a repository of those files alone (bx RFC 0026), so the
# search there sees what the patterns give and nothing else. With every path
# the pathspecs can name among them it sees what it sees in the checkout. A
# set that left one out would search a smaller tree and pass where the
# checkout fails, and no trace shows that, since the trace does not see git
# read its index. `a-narrowed-gate's-inputs-cover-what-its-script-searches` in
# the registry's self-test therefore asks git itself which tracked paths each
# pathspec names, and holds every one of them to the inputs of the gate. A
# named file left out fails the other way: the copy lacks it and the run is
# read as not measured.
#
# A file the script names without opening it (an entry of an allowlist) is
# keyed too. That is the wide side, and the text cannot tell the two apart.
_GIT_SEARCH = re.compile(
    r"\bgit\b(?P<before>[^\n|;&()]*?)\bgrep\b(?P<rest>[^\n]*)")
_PATHSPECS_FROM = re.compile(r"\s--(?=\s|$)")
_QUOTED_PATHSPEC = re.compile(r"\s+'([^']*)'")
_COMMAND_ENDS = re.compile(r"\s*(?:$|[)|;&<>]|[0-9]+[<>])")
_PATHSPEC_WILD = frozenset("*?[\\")
# The options that make a search read what no tracked file's content says:
# files git does not track, or another repository's.
_SEARCHES_PAST_THE_TREE = re.compile(
    r"(?<![\w-])--(?:untracked|no-index|recurse-submodules)\b")
_SHELL_VARIABLE = re.compile(r"\$\{?[A-Za-z_][A-Za-z0-9_]*\}?")
_SHELL_SOURCE = re.compile(r"^\s*(?:source|\.)\s")
_PATH_WORD = re.compile(r"[A-Za-z0-9_./-]+")


def pathspec_pattern(repo_root: Path, pathspec: str):
    """One git pathspec as the input pattern that covers every path it can
    name, or `None` for a shape this does not translate.

    git reads a pathspec with no magic as a shell pattern whose `*` crosses
    `/` (gitglossary, "pathspec"), where an input pattern's `*` stays inside
    one component and `**` stands for whole components, none included (bx RFC
    0003, section 6). Three shapes translate with no rule that could be wrong:
      * a path with no wildcard is itself: a file, or a directory and what is
        under it (`<dir>/**`);
      * `*<tail>`, where the tail has no wildcard and no `/`, names every
        path that ends in the tail, which is `**/*<tail>`;
      * `**/<name>`, the same with a `/` before a name, is `**/<name>`,
        which names `<name>` at the root as well: wider, never narrower.
    Any other shape, and a pathspec with magic (`:(glob)`, `:!`), is
    `None`, which a caller reads as the whole tree.
    """
    if not pathspec or pathspec.startswith(":"):
        return None
    if not _PATHSPEC_WILD.intersection(pathspec):
        path = pathspec.rstrip("/")
        if not path or path.startswith("/") or ".." in path.split("/"):
            return None
        return f"{path}/**" if (repo_root / path).is_dir() else path
    for lead, as_pattern in (("**/", "**/"), ("*", "**/*")):
        tail = pathspec[len(lead):]
        if (pathspec.startswith(lead) and tail and "/" not in tail
                and not _PATHSPEC_WILD.intersection(tail)):
            return as_pattern + tail
    return None


def shell_code(text: str) -> str:
    """A shell script's text as its commands: whole-line comments dropped, and
    a line that ends in a backslash joined with the next."""
    return "\n".join(line for line in text.splitlines()
                     if not line.lstrip().startswith("#")).replace("\\\n", " ")


def searched_pathspecs_in(text: str):
    """The pathspecs a shell script's `text` hands `git grep`, as it spells
    them, one list a search; empty when it searches nothing, and `None` when
    a search is there and its pathspecs cannot be read.

    A search is read when its pathspecs follow `--` as single-quoted words up
    to the end of the command. A word of any other kind there (a variable,
    whose value is not in the text) is not read, nor is a search with no
    pathspec (it reads every tracked file), one that reads past the tracked
    tree (`_SEARCHES_PAST_THE_TREE`), or one whose `git` is given anything
    before `grep` (`-C <dir>` searches another tree). Whatever follows
    `git` up to a `grep` in one command counts as a search, so a shape this
    does not know is unread and never unseen.
    """
    searches: list[list[str]] = []
    for found in _GIT_SEARCH.finditer(shell_code(text)):
        rest = found.group("rest")
        start = _PATHSPECS_FROM.search(rest)
        if (found.group("before").strip() or start is None
                or _SEARCHES_PAST_THE_TREE.search(rest[:start.start()])):
            return None
        at = start.end()
        pathspecs: list[str] = []
        while True:
            word = _QUOTED_PATHSPEC.match(rest, at)
            if word is None:
                break
            pathspecs.append(word.group(1))
            at = word.end()
        if not pathspecs or not _COMMAND_ENDS.match(rest, at):
            return None
        searches.append(pathspecs)
    return searches


def named_files_in(text: str, tracked) -> list[str]:
    """The tracked files a shell script's `text` names, in its order: each
    word of its commands (`shell_code`) that is a path in `tracked`, with a
    variable before it left off (`"$ROOT/scripts/x.sh"` names
    `scripts/x.sh`). Every word counts, one inside a sentence too: the text
    does not say which of them a command opens."""
    words = _PATH_WORD.findall(_SHELL_VARIABLE.sub(" ", shell_code(text)))
    return list(dict.fromkeys(
        path for path in (word.lstrip("/") for word in words) if path in tracked))


def script_with_sources(repo_root: Path, script: str, tracked):
    """The text of the script at `script` followed by the text of each
    tracked file it sources by name, and of each those source: what runs when
    it runs, as far as the text names it. `None` when `script` cannot be
    read. The gate library, which a gate script sources beside itself by its
    own directory, is named by no path and is not followed: what it reads is
    every unit's (`RUNNER_INPUTS` in gate_registry.py)."""
    texts: list[str] = []
    seen: list[str] = []
    pending = [script]
    while pending:
        path = pending.pop(0)
        if path in seen:
            continue
        seen.append(path)
        try:
            text = (repo_root / path).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            if path == script:
                return None
            continue
        texts.append(text)
        for line in shell_code(text).splitlines():
            if _SHELL_SOURCE.match(line):
                pending.extend(named_files_in(line, tracked))
    return "\n".join(texts)


_SEARCHED_CACHE: dict[tuple[str, str], list[str] | None] = {}


def searched_reads(repo_root: Path, script: str):
    """What a run of the script at `script` reads of the tracked tree, as
    input patterns: each pathspec it or a library it sources hands
    `git grep` (`searched_pathspecs_in`) as a pattern (`pathspec_pattern`),
    and each tracked file it names (`named_files_in`) that no such pattern
    already gives. `None` when the script, a search or a pathspec cannot be
    read, and when the script searches nothing (what it reads is then not
    what this derives): a caller reads that as the whole tree, the safe
    direction. See "What a gate's own script reads"."""
    key = (str(repo_root.resolve()), script)
    if key not in _SEARCHED_CACHE:
        tracked = set(tracked_paths(repo_root))
        text = script_with_sources(repo_root, script, tracked)
        searches = None if text is None else searched_pathspecs_in(text)
        patterns = None if searches is None else [
            pathspec_pattern(repo_root, pathspec)
            for pathspecs in searches for pathspec in pathspecs]
        if not patterns or any(pattern is None for pattern in patterns):
            _SEARCHED_CACHE[key] = None
        else:
            patterns = list(dict.fromkeys(patterns))
            given = [glob_to_regex(pattern) for pattern in patterns]
            named = [path for path in named_files_in(text, tracked)
                     if not any(r.match(path) for r in given)]
            _SEARCHED_CACHE[key] = patterns + named
    found = _SEARCHED_CACHE[key]
    return None if found is None else list(found)


# ── What a gate's program says it reads: `reads_declared_by` ──────
#
# A gate whose verdict is one Python program's (`embed-manifest-stamp` runs
# `scripts/embed_manifest.py`) reads what that program reads, and the program
# is the one place that says what that is: the paths it asks git for and the
# files it opens by name are lists it already holds for its own work. It
# gives them as one function, `reads()`, and a gate names the program in
# `reads_declared_by`. The program's source is loaded and that function
# asked (`declared_reads`), as `enrolled_globs` asks the citation gate's own
# reader, so the registry restates none of the paths. Each is a literal
# pathspec, read as a search's is (`pathspec_pattern`): a file, or a
# directory and what is under it.
#
# To those are added what Python itself reads to run the program, which the
# program does not say because it is the same of every one: the listing of
# the directory the program is in, which Python puts first on its import
# path, the listing of each directory the program adds to that path, and each
# module it imports from the tree. They are read off the load (the path and
# the modules it left behind), not written here. Measured by `check learn`
# for `embed-manifest-failfast` (2026-11-24), which runs the same program:
# its run lists `scripts/`, and importing the record's reader lists
# `scripts/lib/`.
#
# These join the gate's KEY (`reads_of`), never its trigger, as a script's
# searches do.
_DECLARED_CACHE: dict[tuple[str, str], list[str] | None] = {}
_PROGRAMS: dict[tuple[str, str], tuple | None] = {}


def loaded_program(repo_root: Path, program: str):
    """The Python program at `program`, loaded from its source without
    running its command line, with what the load left behind: `(module,
    directories, modules)`, the directories it added to the import path and
    the files of the modules it imported, those inside the repository, as
    repository-relative paths. `None` when it cannot be loaded.

    The import path, the modules table and whether Python writes a compiled
    copy are put back as they were, so a load leaves this process, and the
    tree's `__pycache__/`, as it found them. Loaded once per process and
    root."""
    key = (str(repo_root.resolve()), program)
    if key not in _PROGRAMS:
        _PROGRAMS[key] = _load_program(repo_root.resolve(), program)
    return _PROGRAMS[key]


def _load_program(root: Path, program: str):
    """`loaded_program` without the cache; `root` is resolved."""
    def inside(path) -> str | None:
        try:
            return Path(path).resolve().relative_to(root).as_posix()
        except (OSError, ValueError, TypeError):
            return None

    # What another load left of the tree in this process, a module or a directory
    # on the import path, would be found there and not seen as a read of this
    # program: it is set aside. On 2026-12-27 a landing ran the unit of
    # `ledger-source-lockstep` again in the whole tree for one converter its
    # program imports, which the reader of the enrolled trees had imported first.
    aside = {name: module for name, module in list(sys.modules.items())
             if name != "__main__"
             and inside(getattr(module, "__file__", None)) is not None}
    for name in aside:
        del sys.modules[name]
    path_before, modules_before = list(sys.path), set(sys.modules)
    writes_before = sys.dont_write_bytecode
    sys.path[:] = [p for p in path_before if inside(p or ".") is None]
    path_kept = list(sys.path)
    sys.dont_write_bytecode = True
    try:
        spec = importlib.util.spec_from_file_location(
            "_sce_reads_declarer", root / program)
        module = importlib.util.module_from_spec(spec)
        # Named among the modules while it loads, as an import names one: a
        # dataclass looks up the module it is written in there.
        sys.modules[spec.name] = module
        spec.loader.exec_module(module)
        directories = [inside(p) for p in sys.path if p not in path_kept]
        modules = [inside(getattr(sys.modules[name], "__file__", None))
                   for name in sys.modules
                   if name not in modules_before and name != spec.name]
    except (Exception, SystemExit):
        return None
    finally:
        sys.path[:] = path_before
        sys.dont_write_bytecode = writes_before
        for name in set(sys.modules) - modules_before:
            if inside(getattr(sys.modules[name], "__file__", None)) is not None:
                del sys.modules[name]
        sys.modules.update(aside)
    return (module, sorted({d for d in directories if d}),
            sorted({m for m in modules if m}))


def declared_reads(repo_root: Path, program: str):
    """What a run of the Python program at `program` reads of the tracked
    tree, as input patterns: each path its `reads()` names
    (`pathspec_pattern`: a file, or a directory and what is under it), the
    program, each module it imports from the tree, and the listing
    (`<dir>/`) of the program's directory and of each directory it adds to
    the import path. `None` when the program cannot be loaded, has no
    `reads()`, or names a path that is no literal one under the root, which
    a caller reads as the whole tree, the safe direction. See "What a gate's
    program says it reads"."""
    key = (str(repo_root.resolve()), program)
    if key not in _DECLARED_CACHE:
        _DECLARED_CACHE[key] = _declared_reads(repo_root, program)
    found = _DECLARED_CACHE[key]
    return None if found is None else list(found)


def _declared_reads(repo_root: Path, program: str):
    """`declared_reads` without the cache."""
    loaded = loaded_program(repo_root, program)
    if loaded is None:
        return None
    module, directories, modules = loaded
    try:
        named = list(module.reads())
    except (Exception, SystemExit):
        return None
    if not named or any(not isinstance(path, str) or "*" in path
                        for path in named):
        return None
    patterns = [pathspec_pattern(repo_root, path) for path in named]
    if any(pattern is None for pattern in patterns):
        return None
    listed = [posixpath.dirname(program), *directories]
    return list(dict.fromkeys(
        patterns + [program] + modules
        + [f"{directory}/" if directory else "./" for directory in listed]))


# ── What a reader of the crates in a directory opens: `modules_followed_from` ──
#
# A gate whose program reads the module trees of some crates as text
# (`crate-layers`, of the generator's) opens every source rustc would for a test
# build, and no compiler tells it where they are: it takes the packages from the
# workspace's manifest, the root file of each from the package's own, and
# follows each `mod` from there. A source under a root's directory is given by
# one pattern, and one a `#[path]` names can stand anywhere. So the entry names
# the directory the packages stand in, in `modules_followed_from`, and the rest
# is read on every call (`module_source_globs`), never listed: a crate cut out
# tomorrow, or a `#[path]` written in one, is read on the commit that writes it.
#
# What such a source says is judged, and what a manifest says decides which
# sources are, so all of these are the gate's trigger and nothing is left that
# would join its key alone. The workflow's own `paths:` cannot derive, so CI
# starts the lane for fewer paths than a push selects the gate for.
#
# Measured 2026-12-26 on the landing queue: `crate-layers` was keyed on its
# workflow's filter, `sce-build/src/**/*.rs`, and sce-build/src/lib.rs names two
# modules of its unit tests in sce-build/tests/common/. The reader stopped at the
# first, the run was no verdict, and the unit ran again in the whole tree. An
# edit of either file had not selected the gate at all.


def followed_roots(repo_root: Path, directory: str) -> dict[str, str]:
    """The root file of the library of each member of the workspace that stands
    in `directory` or below it, by the member's manifest."""
    return {manifest: cargo_library_root(repo_root, posixpath.dirname(manifest))
            for manifest in cargo_workspace_manifests(repo_root)
            if manifest.startswith(f"{directory}/")}


# What the name of a file `module_source_globs` gives ends in, where crates stand
# in the directory it is asked of.
MODULE_SOURCES = (".rs", "Cargo.toml")


def module_source_globs(repo_root: Path, directory: str) -> list[str]:
    """What a reader of the crates in `directory` opens, as trigger globs: the
    workspace's manifest and that of each of them (`followed_roots`), every Rust
    source under the directory of a root file, and each one outside it that the
    module tree reaches, the modules of its tests among them
    (`rust_module_walk`). The whole tree where no crate stands there or a root
    cannot be read. See "What a reader of the crates in a directory opens".

    The pattern of a root's directory gives the root of a binary and a build
    script that stand under it too (`sce-build/crates/facade/bin/`,
    `sce-build/src/build.rs`), though no library reaches them. That is meant:
    the workflow's own filter gives them, and to leave them out would take a
    list of them."""
    roots = followed_roots(repo_root, directory)
    if not roots or any(_rust_source(repo_root, r) is None for r in roots.values()):
        return ["**"]
    globs = ["Cargo.toml", *roots]
    for root_file in roots.values():
        folder = posixpath.dirname(root_file)
        walked = rust_module_walk(repo_root, [root_file], test=True, texts=False)[1]
        globs += [f"{folder}/**/*.rs"] + [
            path for path in walked if not path.startswith(f"{folder}/")]
    return list(dict.fromkeys(globs))


# ── What a gate's cargo commands read ─────────────────────────────
#
# A gate that runs cargo itself reads, for each command its script runs, what a
# build of the crate the command names reads ("What a build reads"), and by the
# command's kind more:
#   * `cargo clippy` reads the clippy configuration of the crate it lints: the
#     first `.clippy.toml` or `clippy.toml` in the crate's directory or in one
#     above it, which is clippy's own lookup from `CARGO_MANIFEST_DIR` up
#     (`clippy_config`). A crate with no file of its own is linted by the
#     root's;
#   * `cargo test`, and any command with `--all-targets`, compile every target
#     of the crate with its tests: the sources of its `tests/`, `examples/`
#     and `benches/` and the files outside the crate its module trees reach,
#     its library's `#[cfg(test)]` modules among them (`crate_target_sources`);
#     each file a source of the crate compiles in by path (`include_str!`,
#     `include_bytes!`, `include!`, the path a literal or a `concat!`), whatever
#     `#[cfg(test)]` it sits behind (`rust_included`, `crate_named_files`); and
#     the crate's path dev-dependencies, which it builds as well;
#   * `cargo test` runs the tests, and a test that opens a file by the crate's
#     directory (`concat!(env!("CARGO_MANIFEST_DIR"), "...")`, or
#     `Path::new(env!("CARGO_MANIFEST_DIR")).join("...")`) reads that file;
#   * `cargo test --test <target>` compiles the library and the binaries as a
#     build that is not a test, and the named integration tests, and runs those
#     alone: what it reads is what the library's and the binaries' module
#     trees compile in (`rust_module_walk`, which leaves out a module behind
#     `#[cfg(test)]`) and what each named target's module tree compiles in and
#     opens. The crate's other test targets and its unit tests are not
#     compiled, so what they name is not read (`crate_named_files` with
#     `tests`). Measured 2026-12-23: for `forge_conformance` of sce-build the
#     reading of every target named 4426 files, 1220 of them outside what the
#     action that ran the same test then declared (the formal
#     models of docs/formal, the W3C documents of resources/, which other
#     tests and the library's unit tests open), and the reading by target 256;
#   * a command with `--workspace` is that command on every member the root
#     manifest lists (`cargo_workspace_manifests`), so a member the workspace
#     gains is read on the commit that adds it, and no list of the crates is
#     written here;
#   * a command that builds a crate outside this workspace (a probe that is a
#     workspace of its own) resolves by that workspace's root manifest and its
#     `Cargo.lock` (`_workspace_root`);
#   * `cargo run` reads what `cargo build` of the same crate reads.
# Each of these files changes what the command answers, so each belongs to the
# gate's trigger, which is its key when the gate is keyed on its triggers. The
# commands are read off the script's text (`cargo_commands_in`); a command
# whose crate is a variable, or that names neither a crate nor `--workspace`,
# cannot be read.
#
# Beside them cargo reads, for a command as for a shared build, what changes no
# answer: every member of the workspace, to load it, and what it lists
# (`cargo_reads_beside`, "What a build reads that does not select it"). That
# belongs to the gate's KEY and not to its trigger, so a gate that names no
# build that gives it names its script in `cargo_run_by`, and what the script's
# commands read so joins its reads (`cargo_run_reads`, `reads_of`). Measured
# 2026-12-24 on the landing queue: `forge-goldens`, keyed on its triggers and
# naming no build, ran in a copy that held every member's manifest and not
# their targets. cargo ended at the first member it found none for, so bx named
# the five paths looked for up to there, of the seventy the load reads that the
# copy did not hold, and every landing ran the unit again in the whole tree and
# kept neither pass.
#
# A gate whose verdict is what its cargo commands answer, and nothing else,
# names its script in `cargo_answered_by`, and what changes that answer is its
# trigger as it is derived here (`cargo_answer_globs`): `workspace-compiles`,
# whose crates are every member of the workspace, for which a list written
# beside the manifests would be a second one. Of any other gate what is derived
# here selects nothing, and keys it only by `cargo_run_by`: the registry's
# self-test holds the trigger and the key of every gate planned with inputs to
# it (`a-narrowed-gate's-key-holds-what-its-cargo-commands-read`). Measured
# 2026-12-17 on the landing queue: `nostd-mcu`, keyed on its triggers, read
# `clippy.toml` (its clippy of `sce-json-text` and of `sce-forge-runtime`) and
# `tests/send_target/session_target_cases.json` (a test of the runtime that
# opens it by `CARGO_MANIFEST_DIR`), and its workflow's `paths:` named neither,
# so its verdict was of the whole tree and was not kept.

# A cargo command where a command starts: at the start of a line, after an
# operator or a keyword of the shell, after the `--` a wrapper hands its command
# on with (`sce_gate_tested -- cargo ...`), after the label the gate library's
# suite runner takes before the command it runs (`sce_gate_run_suite "<label>"
# cargo ...`, scripts/gates/lib.sh) or the name `sce_gate_part` there gives a
# part of a gate, or after assignments to its environment.
# The same words inside a message (`echo "  cargo build ..."`) are not a
# command. `cargo rustc` is a build of one target that hands its last compile
# flags of its own, and is read as the `cargo build` of the same words
# (`cargo_commands_in`).
_CARGO_COMMAND = re.compile(
    r"(?:^|[;&|({!]|\s--|\b(?:then|do|else|if|while|until|time|exec|env)"
    r"|\bsce_gate_(?:part|run_suite)\s+\"[^\"\n]*\")"
    r"(?:\s+[A-Za-z_][A-Za-z0-9_]*=\S*)*\s*"
    r"\bcargo\s+(?:\+\S+\s+)?(?P<kind>build|check|clippy|run|rustc|test)\b"
    r"(?P<args>[^\n|;&()<>]*)", re.M)
_CARGO_TOOL_ARGS = re.compile(r"\s--(?=\s|$)")
_CARGO_PACKAGE_ARG = re.compile(r"(?:^|\s)(?:-p|--package)(?:\s+|=)(\S+)")
# Every member of the workspace (`--all` is its older spelling).
_CARGO_WORKSPACE_ARG = re.compile(r"(?:^|\s)--(?:workspace|all)(?=\s|$)")
# An integration test target a command names (`--test forge_goldens`).
_CARGO_TEST_ARG = re.compile(r"(?:^|\s)--test(?:\s+|=)([A-Za-z0-9_-]+)(?=\s|$)")
_CARGO_MANIFEST_ARG = re.compile(r"(?:^|\s)--manifest-path(?:\s+|=)(\S+)")
_CARGO_FEATURES_ARG = re.compile(
    r"(?:^|\s)(?:--features|-F)(?:\s+|=)(\"[^\"]*\"|'[^']*'|\S+)")
_CARGO_ALL_FEATURES_ARG = re.compile(r"(?:^|\s)--all-features(?=\s|$)")
_CARGO_PROFILE_ARG = re.compile(r"(?:^|\s)--profile(?:\s+|=)(\S+)")
_CARGO_RELEASE_ARG = re.compile(r"(?:^|\s)(?:--release|-r)(?=\s|$)")
# A variable that can hold arguments of cargo, `--features` among them: an
# array spread into the command, or one that stands after the value of an
# option and so is no option's value (`-p sce-build $FLAGS`).
_CARGO_VARIABLE_ARGS = re.compile(
    r"\$\{[A-Za-z_][A-Za-z0-9_]*\[[@*]\]|(?:^|\s)[^-\s]\S*\s+\"?\$")
_CARGO_DEV_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?dev-dependencies(?:\.[A-Za-z0-9_-]+)?\]\s*$")
_CARGO_PACKAGE_NAME = re.compile(r'^\s*name\s*=\s*"([^"]+)"')
# A file a test opens by its crate's directory: the literal joined to
# `CARGO_MANIFEST_DIR` by `concat!`, or the first literal a `Path` built on it
# is joined with.
_MANIFEST_DIR_CONCAT = re.compile(
    r'concat!\(\s*env!\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*"([^"]*)"\s*\)')
_MANIFEST_DIR_JOIN = re.compile(
    r'env!\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*\)\s*\.join\(\s*"([^"]+)"\s*\)')
# The names clippy looks for in each directory, in the order it takes them.
CLIPPY_CONFIG_NAMES = (".clippy.toml", "clippy.toml")


@read_once
def cargo_package_name(repo_root: Path, crate: str):
    """The `[package] name` of `crate/Cargo.toml`, or `None` for a manifest
    that cannot be read or names no package (a virtual workspace)."""
    try:
        text = (repo_root / crate / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return None
    table = ""
    for line in text.splitlines():
        header = _CARGO_TABLE.match(line.strip())
        if header:
            table = header.group(1)
            continue
        found = _CARGO_PACKAGE_NAME.match(line)
        if table == "package" and found:
            return found.group(1)
    return None


# What `CargoCommand.features` holds for `--all-features`, a word no feature
# can be named by.
ALL_FEATURES = "--all-features"


class CargoCommand(NamedTuple):
    """One cargo command of a script (`cargo_commands_in`)."""
    # `build`, `check`, `clippy`, `run` or `test`; `cargo rustc` is a `build`.
    kind: str
    # The directories of the packages it names, from the repository root, or
    # `None` when the text does not say them.
    crates: tuple[str, ...] | None
    # Whether cargo loads this workspace for it.
    in_workspace: bool
    # Whether it asks for `--all-targets`.
    all_targets: bool
    # The integration test targets it names with `--test`; empty when it names
    # none, which is every target.
    tests: tuple[str, ...]
    # The features it asks for, `ALL_FEATURES` among them for
    # `--all-features`, or `None` when the text does not say them.
    features: tuple[str, ...] | None
    # The profile it compiles in (`_commanded_profile`), or `None` when the
    # text does not say it.
    profile: str | None

    @property
    def compiles_tests(self) -> bool:
        """Whether it compiles the tests of the packages it names, and so
        what their `[dev-dependencies]` name."""
        return self.kind == "test" or self.all_targets


def cargo_commands_in(repo_root: Path, text: str) -> list[CargoCommand]:
    """The cargo commands a shell script's `text` runs, a `CargoCommand` each.

    A command with `--workspace` is a command on every member of the
    workspace (`cargo_workspace_manifests`), this one or the one of the
    manifest `--manifest-path` names, whatever `-p` is beside it; a member it
    `--exclude`s is counted among them, the direction that reads more. Any
    other names one package: the one `-p` names among the packages cargo loads
    for this workspace (`cargo_loaded_packages`), or the one
    `--manifest-path` names, and `-p` beside it a package of that manifest's
    own workspace, under its directory. A word that holds a variable or a
    quote names no package here, nor does a command with none of these
    arguments, which builds whatever cargo finds from its working directory.
    What follows `--` is the tool's and not cargo's. Whole-line comments are
    not commands (`shell_code`)."""
    members = [m[:-len("/Cargo.toml")] for m in cargo_workspace_manifests(repo_root)
               if m != "Cargo.toml"]
    commands = []
    for found in _CARGO_COMMAND.finditer(shell_code(text)):
        kind = found.group("kind")
        args = _CARGO_TOOL_ARGS.split(found.group("args"), maxsplit=1)[0]
        packages = _CARGO_PACKAGE_ARG.findall(args)
        manifests = _CARGO_MANIFEST_ARG.findall(args)
        all_targets = re.search(r"(?:^|\s)--all-targets(?=\s|$)", args) is not None
        tests = tuple(_CARGO_TEST_ARG.findall(args))
        words = packages + manifests
        crates = None
        whole = _CARGO_WORKSPACE_ARG.search(args) is not None
        if whole and not manifests:
            crates = tuple(members)
        elif len(packages) <= 1 and len(manifests) <= 1 and words and not any(
                "$" in w or '"' in w or "'" in w for w in words):
            crate = _commanded_crate(repo_root, [] if whole else packages[:1],
                                     manifests[:1])
            crates = None if crate is None else (crate,)
            if whole and crate is not None:
                crates = _workspace_members(repo_root, crate) or None
        commands.append(CargoCommand(
            "build" if kind == "rustc" else kind, crates,
            not manifests or (crates is not None and crates[0] in members),
            all_targets, tests, _commanded_features(args),
            _commanded_profile(kind, args)))
    return commands


def _commanded_profile(kind: str, args: str) -> str | None:
    """The profile a cargo command of the kind `kind` with the arguments
    `args` compiles in, as `CargoCommand.profile` says: the one `--profile`
    names, `release` for `--release`, and with neither cargo's own, `test`
    for `cargo test` and `dev` for the others."""
    named = _CARGO_PROFILE_ARG.search(args)
    if named:
        word = named.group(1).strip("\"'")
        return None if "$" in word else word
    if _CARGO_RELEASE_ARG.search(args):
        return "release"
    return "test" if kind == "test" else "dev"


def _commanded_features(args: str) -> tuple[str, ...] | None:
    """The features the arguments `args` of a cargo command ask for, as
    `CargoCommand.features` says."""
    words = [word.strip("\"'") for word in _CARGO_FEATURES_ARG.findall(args)]
    if any("$" in word for word in words) or _CARGO_VARIABLE_ARGS.search(args):
        return None
    return tuple(name for word in words for name in re.split(r"[\s,]+", word) if name) \
        + ((ALL_FEATURES,) if _CARGO_ALL_FEATURES_ARG.search(args) else ())


def _commanded_crate(repo_root: Path, packages, manifests):
    """The one package `cargo_commands_in` reads a command that names no
    `--workspace` as naming, or `None`."""
    if manifests:
        manifest = posixpath.normpath(manifests[0])
        if posixpath.basename(manifest) != "Cargo.toml" \
                or manifest.startswith("../") or manifest.startswith("/"):
            return None
        home = posixpath.dirname(manifest)
        if not packages:
            return home
        candidates = [posixpath.dirname(p) for p in tracked_paths(repo_root, home)
                      if posixpath.basename(p) == "Cargo.toml"]
    else:
        candidates = cargo_loaded_packages(repo_root)
    named = [c for c in candidates if cargo_package_name(repo_root, c) == packages[0]]
    return named[0] if len(named) == 1 else None


def _workspace_members(repo_root: Path, home: str) -> tuple[str, ...]:
    """The packages of the workspace whose root manifest is `home/Cargo.toml`,
    from the repository root: each member (`cargo_workspace_manifests`), and
    the root itself when it is a package."""
    return tuple(
        posixpath.normpath(f"{home}/{posixpath.dirname(manifest)}")
        for manifest in cargo_workspace_manifests(repo_root / home)
        if manifest != "Cargo.toml" or cargo_package_name(repo_root, home))


def _workspace_root(repo_root: Path, crate: str) -> list[str]:
    """What a build of `crate` outside this workspace resolves by: the nearest
    manifest at or above the crate that holds a `[workspace]` table, below
    the root, and the `Cargo.lock` beside it when it is a file; empty when no
    manifest does."""
    parts = [p for p in crate.split("/") if p]
    for depth in range(len(parts), 0, -1):
        here = "/".join(parts[:depth])
        try:
            text = (repo_root / here / "Cargo.toml").read_text(encoding="utf-8")
        except OSError:
            continue
        if re.search(r"^\[workspace\]\s*$", text, re.M):
            lock = f"{here}/Cargo.lock"
            return [f"{here}/Cargo.toml"] + (
                [lock] if (repo_root / lock).is_file() else [])
    return []


def clippy_config(repo_root: Path, crate: str):
    """The clippy configuration a `cargo clippy` of `crate` reads: the first
    of `CLIPPY_CONFIG_NAMES` that is a file, looked for in the crate's
    directory and then in each directory above it up to the root, as clippy
    looks from `CARGO_MANIFEST_DIR` up. `None` when there is none."""
    parts = [p for p in crate.split("/") if p]
    for depth in range(len(parts), -1, -1):
        here = "/".join(parts[:depth])
        for name in CLIPPY_CONFIG_NAMES:
            path = f"{here}/{name}" if here else name
            if (repo_root / path).is_file():
                return path
    return None


def crate_named_files(repo_root: Path, crate: str, tests=(),
                      ordered=None) -> tuple[list[str], list[str]]:
    """`(compiled, opened)`: the tracked files the Rust sources of `crate` name
    by path, every target and test of it, the sources of a crate nested in its
    directory left out. `compiled` are the targets of `include_str!`,
    `include_bytes!` and `include!` (`rust_included`); `opened` the files a
    test opens by the crate's directory
    (`_MANIFEST_DIR_CONCAT`, `_MANIFEST_DIR_JOIN`). A path that names a
    directory stands for the tracked files under it, and one outside the
    repository or not tracked for nothing.

    `tests` names the integration test targets a `cargo test --test` runs
    (`crate_test_sources`); then the library and the binaries are read as a
    build that is not a test compiles them, for what they compile in alone,
    and each named target as its own module tree, for what it compiles in and
    opens. A name that is no target (`cargo_test_root`) reads every target, as
    no name does. `ordered` is every tracked path, sorted,
    for a caller that holds them."""
    ordered = sorted(tracked_paths(repo_root)) if ordered is None else ordered
    known = set(ordered)
    sources = crate_sources(repo_root, crate)
    read = [(source, True) for source in sources]
    if tests:
        chosen = crate_test_sources(repo_root, crate, tests, known)
        if chosen is not None:
            read = chosen

    def files_at(path):
        path = posixpath.normpath(path)
        if path.startswith("../") or path == ".." or path.startswith("/"):
            return []
        if path in known:
            return [path]
        return paths_given(ordered, f"{path}/**")

    compiled: list[str] = []
    opened: list[str] = []
    for source, in_test in read:
        says = _rust_source(repo_root, source) if in_test \
            else _rust_names_built(repo_root, source)
        if says is None:
            continue
        for path in says[0]:
            compiled.extend(files_at(path.removesuffix("/**")))
        for rel in says[1]:
            opened.extend(files_at(posixpath.join(crate, rel.lstrip("/"))))
    return (sorted(dict.fromkeys(compiled)), sorted(dict.fromkeys(opened)))


def crate_sources(repo_root: Path, crate: str) -> list[str]:
    """The tracked Rust sources under `crate`, those of a crate nested in its
    directory left out."""
    tracked = tracked_paths(repo_root, crate)
    nested = [posixpath.dirname(p) for p in tracked
              if posixpath.basename(p) == "Cargo.toml"
              and posixpath.dirname(p) != crate]
    return [p for p in tracked if p.endswith(".rs") and not any(
        p.startswith(f"{n}/") for n in nested)]


def crate_target_sources(repo_root: Path, crate: str, tests, known) -> list[str]:
    """The sources a command that compiles the test targets of `crate` reads
    beside those of a build of it (`cargo_build_globs`), as input patterns:
    the Rust sources in each directory of the crate but `src/`, where its
    tests, examples and benches are, as `<directory>/**/*.rs` so that a target
    new in one is read too; and each file outside the crate that the module
    trees of all its sources reach as a test compiles them
    (`rust_module_walk`), its library's `#[cfg(test)]` modules among them. With
    `tests`, the module trees of the named targets alone
    (`crate_test_sources`)."""
    if tests:
        chosen = crate_test_sources(repo_root, crate, tests, known)
        if chosen is not None:
            return [path for path, in_test in chosen if in_test]
    sources = crate_sources(repo_root, crate)
    globs = [f"{crate}/{p[len(crate) + 1:].split('/', 1)[0]}/**/*.rs"
             if "/" in p[len(crate) + 1:] else p
             for p in sources if not p.startswith(f"{crate}/src/")]
    named, walked = rust_module_walk(repo_root, sources, test=True)
    return list(dict.fromkeys(globs + [
        p for p in named + walked if not p.startswith(f"{crate}/")]))


def crate_test_sources(repo_root: Path, crate: str, tests, known):
    """What a `cargo test --test <name>...` of `crate` compiles, as
    `crate_named_files` reads it: `(source, in_test)` for each file of the
    library's and the binaries' module trees as a build that is not a test
    walks them (`rust_module_walk`, from the roots `cargo_build_targets`
    declares and the ones cargo finds by itself: `src/lib.rs`,
    `src/main.rs`, `src/bin/`), `in_test` false, and for each file of the
    module tree of a named target, `in_test` true. A file of the library is
    compiled without `cfg(test)`, so what an inline `#[cfg(test)]` module of
    it names is not read (`without_test_modules`); what the rest of it opens
    by the crate's directory is, since the test may call any function of it.
    `None` when a name is no target of the crate (`cargo_test_root`): the
    caller then reads every target."""
    _, declared = cargo_build_targets(repo_root, crate)
    roots = list(declared)
    for found in (f"{crate}/src/lib.rs", f"{crate}/src/main.rs"):
        if found in known:
            roots.append(found)
    depth = crate.count("/") + 3
    roots.extend(p for p in sorted(known) if p.startswith(f"{crate}/src/bin/")
                 and ((p.count("/") == depth and p.endswith(".rs"))
                      or (p.count("/") == depth + 1 and p.endswith("/main.rs"))))
    targets = []
    for name in tests:
        root = cargo_test_root(repo_root, crate, name)
        if root not in known:
            return None
        targets.append(root)
    _, built = rust_module_walk(repo_root, sorted(dict.fromkeys(roots)))
    _, walked = rust_module_walk(repo_root, targets, test=True)
    return ([(p, False) for p in built if p in known]
            + [(p, True) for p in walked if p in known])


def without_test_modules(text: str) -> str:
    """`text`, a Rust source, with each inline module a build that is not a
    test leaves out removed: one behind `#[cfg(test)]`, or behind an `all(..)`
    that `test` is one term of (`_RUST_TEST_ONLY`), from the attribute to the
    brace that closes the module (`_rust_block_end`). A build that is not a
    test compiles none of it. Its line breaks are kept, so a line keeps its
    number."""
    out: list[str] = []
    at = 0
    for start, end in test_module_spans(text):
        out.append(text[at:start])
        out.append("\n" * text.count("\n", start, end))
        at = end
    out.append(text[at:])
    return "".join(out)


def test_module_spans(text: str) -> list[tuple[int, int]]:
    """Where `text`, a Rust source, holds an inline module only a test compiles:
    for each, where its attribute begins and the index just past the brace that
    closes it, in their order and none inside another."""
    spans: list[tuple[int, int]] = []
    for found in _RUST_TEST_ONLY.finditer(text):
        if spans and found.start() < spans[-1][1]:
            continue
        rest = _RUST_ATTRIBUTES_AND_MOD.match(text, found.end())
        end = _rust_block_end(text, rest.end() - 1) if rest else None
        if end is not None:
            spans.append((found.start(), end))
    return spans


# An attribute that keeps what follows it out of a build that is not a test:
# `#[cfg(test)]`, or `#[cfg(all(...))]` with `test` one of its terms. On a
# line of its own, as rustfmt writes an outer attribute.
_RUST_TEST_ONLY = re.compile(
    r"^[ \t]*#\[cfg\((?:test|all\((?:[^()\n]*,\s*)?test\s*(?:,[^()\n]*)?\))\)\][ \t]*$",
    re.M)
# The lines after it up to the brace that opens an inline module: other
# attributes and doc comments, then `mod <name> {`.
_RUST_ATTRIBUTES_AND_MOD = re.compile(
    r"\n(?:[ \t]*(?:#\[[^\n]*|///[^\n]*|//![^\n]*)\n)*"
    r"[ \t]*(?:pub(?:\([^)]*\))?\s+)?mod\s+[A-Za-z_][A-Za-z0-9_]*\s*\{")


def _rust_block_end(text: str, open_at: int):
    """The index just past the brace that closes the one at `open_at`, read
    as rustc lexes (the Rust Reference, "Tokens"): a brace inside a comment,
    a string, a raw string or a character literal is no brace, and a
    lifetime is no character literal. `None` when nothing closes it."""
    depth = 0
    i = open_at
    n = len(text)
    while (lexed := _RUST_LEXED.search(text, i)):
        i = lexed.start()
        c = text[i]
        if c == "/" and text.startswith("//", i):
            i = text.find("\n", i)
            if i < 0:
                return None
            continue
        if c == "/" and text.startswith("/*", i):
            nested, i = 1, i + 2
            while i < n and nested:
                if text.startswith("/*", i):
                    nested, i = nested + 1, i + 2
                elif text.startswith("*/", i):
                    nested, i = nested - 1, i + 2
                else:
                    i += 1
            continue
        raw = _RUST_RAW_STRING.match(text, i)
        if raw and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            close = '"' + raw.group(1)
            j = text.find(close, raw.end())
            if j < 0:
                return None
            i = j + len(close)
            continue
        if c == '"':
            i += 1
            while i < n and text[i] != '"':
                i += 2 if text[i] == "\\" else 1
            i += 1
            continue
        if c == "'":
            if text.startswith("\\", i + 1):
                j = text.find("'", i + 3)
                i = n if j < 0 else j + 1
            elif i + 2 < n and text[i + 2] == "'":
                i += 3
            else:
                i += 1
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


# The start of a raw string or raw byte string, `r#"` or `br"`: its hashes.
_RUST_RAW_STRING = re.compile(r'b?r(#*)"')
# Every character `_rust_block_end` decides something at; the rest it passes.
_RUST_LEXED = re.compile(r"""[/"'{}]|""" + _RUST_RAW_STRING.pattern)


def _commanded_builds(repo_root: Path, command: CargoCommand) -> list[str]:
    """The crates a cargo command whose crates the text says is asked to
    build: those, and for one that compiles their tests the path
    dev-dependencies the tests compile against."""
    return list(dict.fromkeys([*command.crates, *(
        dep for crate in command.crates if command.compiles_tests
        for dep in cargo_path_deps(repo_root, crate, _CARGO_DEV_DEP_TABLE))]))


@read_once
def cargo_command_loads_in(repo_root: Path, text: str):
    """What cargo reads for the commands of a shell script's `text` beside what
    changes their answers (`cargo_reads_beside` of what each builds), as input
    patterns; `None` when the crate of a command cannot be read from the text,
    as `cargo_command_reads_in` says it. A script that runs no cargo command
    reads nothing here. See "What a gate's cargo commands read"."""
    reads: list[str] = []
    for command in cargo_commands_in(repo_root, text):
        if command.crates is None:
            return None
        reads.extend(cargo_reads_beside(
            repo_root, _commanded_builds(repo_root, command),
            command.in_workspace))
    return list(dict.fromkeys(reads))


def cargo_run_reads(repo_root: Path, script: str):
    """What cargo reads of the tracked tree for the commands of the script at
    `script`, or of a library it sources by name, beside what changes their
    answers (`cargo_command_loads_in`): the reads of an entry that names the
    script in `cargo_run_by`. What does change an answer is not here, for it
    belongs to the gate's trigger, and a key that held it would hide a trigger
    that does not. `None` when the script or the crate of a command cannot be
    read, and when no command of it reads anything so, which leaves the entry
    nothing to name it for: a caller reads that as the whole tree, the safe
    direction."""
    text = script_with_sources(repo_root, script, set(tracked_paths(repo_root)))
    return None if text is None else (cargo_command_loads_in(repo_root, text)
                                      or None)


@read_once
def cargo_command_reads_in(repo_root: Path, text: str):
    """What the cargo commands of a shell script's `text` read that changes
    what they answer, as input patterns (see "What a gate's cargo commands
    read"; `cargo_command_loads_in` is the rest); `None` when the crate of a
    command cannot be read from the text (`cargo_commands_in`). A script that
    runs no cargo command reads nothing here."""
    reads: list[str] = []
    ordered: list[str] = []
    for command in cargo_commands_in(repo_root, text):
        if command.crates is None:
            return None
        ordered = ordered or sorted(tracked_paths(repo_root))
        known = set(ordered)
        reads.extend(cargo_build_globs(
            repo_root, _commanded_builds(repo_root, command),
            command.in_workspace))
        for crate in command.crates:
            if not command.in_workspace:
                reads.extend(_workspace_root(repo_root, crate))
            if command.kind == "clippy" and (config := clippy_config(repo_root, crate)):
                reads.append(config)
            if command.compiles_tests:
                testing = command.kind == "test"
                named = command.tests if testing else ()
                compiled, opened = crate_named_files(repo_root, crate, named, ordered)
                reads.extend(crate_target_sources(repo_root, crate, named, known)
                             + compiled + (opened if testing else []))
    return list(dict.fromkeys(reads))


# ── What compiles the generator ───────────────────────────────────
#
# Which cargo commands of a script compile the generator, by the reader of its
# commands above. `cargo build`, `cargo run` and `cargo test` compile a crate
# into code; `check`, `clippy` and `doc` read it and leave no code of it, and
# one that compiles a build script against the generator compiles it for the
# host, with the profile's settings for build scripts. Neither leaves what a
# build of the generator's program could take. So a command compiles the
# generator when it is one of the first three, the generator's crate is a
# package it names, or one that a package it names links
# (`[dependencies]`, and `[dev-dependencies]` for one that compiles the
# package's tests), and the features the command and those manifests ask of it
# turn on every feature its program requires: cargo unifies what one command
# asks of a crate, so they are read together. A word that is not in the text
# (a crate or a feature a variable holds) counts as the generator's, and so
# does a feature of a linking package that turns one of the generator's on
# (`sce-build/cli`), whether or not the command asks for it: the caller is
# told, never left to believe the text said no.


def _manifest_text(repo_root: Path, crate: str) -> str:
    """The text of `crate/Cargo.toml` without its whole-line comments, empty
    when it cannot be read."""
    try:
        text = (repo_root / crate / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return ""
    return "\n".join(line for line in text.splitlines()
                     if not line.lstrip().startswith("#"))


def _manifest_tables(repo_root: Path, crate: str) -> list[tuple[str, str]]:
    """The tables of `crate/Cargo.toml`, each its header line and its text."""
    parts = re.split(r"^(\[.*\])\s*$", _manifest_text(repo_root, crate), flags=re.M)
    return list(zip(parts[1::2], parts[2::2]))


_CARGO_LIST = r"\s*=\s*\[([^\]]*)\]"


def crate_features(repo_root: Path, crate: str) -> dict[str, list[str]]:
    """The `[features]` table of `crate/Cargo.toml`: what each turns on."""
    return {name: re.findall(r'"([^"]+)"', turned_on)
            for header, body in _manifest_tables(repo_root, crate)
            if header == "[features]"
            for name, turned_on in re.findall(
                r"^\s*([A-Za-z0-9_-]+)" + _CARGO_LIST, body, re.M)}


def generator_features(repo_root: Path) -> tuple[str, ...]:
    """The features the generator's program requires (`required-features` of
    its `[[bin]]` table), empty when its manifest names no such program."""
    (generator,) = BUILT_INPUTS["sce-codegen"][1]
    for header, body in _manifest_tables(repo_root, generator):
        if header == "[[bin]]" and re.search(
                r'^\s*name\s*=\s*"sce-codegen"\s*$', body, re.M):
            required = re.search(r"^\s*required-features" + _CARGO_LIST, body, re.M)
            return tuple(re.findall(r'"([^"]+)"', required.group(1))) if required else ()
    return ()


def _linked_path_deps(repo_root: Path, crate: str, tables):
    """The path dependencies `crate/Cargo.toml` names in the tables `tables`
    matches, each its directory and the features asked of it, `None` for
    features the text does not say."""
    found = []
    for header, body in _manifest_tables(repo_root, crate):
        if not tables.match(header):
            continue
        # `[dependencies.name]` is one dependency; `[dependencies]` holds one
        # a line.
        whole = header.rstrip("]").rsplit(".", 1)[-1].endswith("dependencies")
        for declared in body.splitlines() if whole else [body]:
            for rel in _CARGO_PATH_VALUE.findall(declared):
                asked = re.search(r"(?<![\w-])features" + _CARGO_LIST, declared)
                unread = asked is None and re.search(r"(?<![\w-])features\b", declared)
                found.append((posixpath.normpath(f"{crate}/{rel}"),
                              None if unread else tuple(
                                  re.findall(r'"([^"]+)"', asked.group(1)) if asked
                                  else ())))
    return found


def compiles_the_generator(repo_root: Path, command: CargoCommand) -> bool:
    """Whether `command` compiles the generator with its program's features
    ("What compiles the generator" above)."""
    if command.kind not in ("build", "run", "test"):
        return False
    if command.crates is None:
        return True
    (generator,) = BUILT_INPUTS["sce-codegen"][1]
    asked = [command.features] if generator in command.crates else []
    seen: set[str] = set()
    pending = list(command.crates)
    while pending:
        crate = pending.pop()
        if crate in seen:
            continue
        seen.add(crate)
        linked = _linked_path_deps(repo_root, crate, _CARGO_LINKED_DEP_TABLE)
        if command.compiles_tests and crate in command.crates:
            linked += _linked_path_deps(repo_root, crate, _CARGO_DEV_DEP_TABLE)
        reached = [features for dep, features in linked if dep == generator]
        if reached:
            forwards = f"{cargo_package_name(repo_root, generator)}/"
            asked += reached + [
                tuple(name for turned_on in crate_features(repo_root, crate).values()
                      for name in turned_on if name.replace("?", "").startswith(forwards))]
        pending.extend(dep for dep, _ in linked)
    if not asked:
        return False
    if any(features is None or ALL_FEATURES in features for features in asked):
        return True
    table = crate_features(repo_root, generator)
    on: set[str] = set()
    pending = ["default", *(name.rsplit("/", 1)[-1] for features in asked for name in features)]
    while pending:
        name = pending.pop()
        if name not in on:
            on.add(name)
            pending.extend(table.get(name, []))
    return on >= set(generator_features(repo_root))


_ANSWERED_CACHE: dict[tuple[str, str], list[str]] = {}


def cargo_answer_globs(repo_root: Path, script: str) -> list[str]:
    """The trigger of a gate whose verdict is what the cargo commands of the
    script at `script` answer (`cargo_answered_by`): what those commands read
    that changes their answers (`cargo_command_reads_in`), and each tracked
    file the script or a library it sources names (`named_files_in`), since
    what it sources can hold the words of a command. The whole tree when the
    script or the crate of a command cannot be read, or when it runs no cargo
    command: the direction that runs the gate rather than losing it. Read once
    a script and root, as the other derivations are: `select` asks it of every
    call."""
    key = (str(repo_root.resolve()), script)
    if key not in _ANSWERED_CACHE:
        tracked = set(tracked_paths(repo_root))
        text = script_with_sources(repo_root, script, tracked)
        reads = None if text is None else cargo_command_reads_in(repo_root, text)
        _ANSWERED_CACHE[key] = ["**"] if not reads else list(dict.fromkeys(
            reads + named_files_in(text, tracked)))
    return list(_ANSWERED_CACHE[key])


def image_context(containerfile: str) -> str:
    """The glob of the build context of the image `containerfile` builds:
    the directory that holds it. The image is built from every file of that
    directory and addressed by their digest ("Gates that run in an image" in
    gate_registry.py), so an edit of any of them is a new environment."""
    return f"{posixpath.dirname(containerfile)}/**"


# ── The oracles an action writes, judged by a gate ────────────────
#
# A bx action of bx.toml that writes the oracles a test judges by (the goldens of
# tests/forge/expected, which `forge_goldens` compares the generator's output
# with) is no step of the landing queue's derive: an oracle is written by the
# author of the change that moves it and read in review (docs/adr/0097, the
# amendment of 2026-12-17). The test that writes it under `UPDATE_GOLDEN` judges
# it without, and a gate that runs it judges the landing. Such a gate names the
# action in `oracles_written_by`, and its trigger is what the action declares it
# reads and writes, read from bx.toml on every call (`bx_action_tables`): the
# one list says what the test reads, for the action that writes the oracles and
# for the gate that judges them, and a pattern added to the action selects the
# gate on the same commit. An action bx.toml does not declare, or declares with
# no inputs, is the whole tree, the direction that runs the gate rather than
# losing it. `a-gate-judges-the-oracles-an-action-writes` in the registry's
# self-test holds the pairing (`oracle_gate_failures`).


@read_once
def bx_action_tables(repo_root: Path) -> dict[str, dict]:
    """Each `[actions.<name>]` table of bx.toml, by name: its `run`, its
    `inputs`, `outputs`, `products` and `bootstrap` patterns, the actions it runs
    after (`deps`), what it says of its products' bytes (`reproducible`, None
    where it says nothing), and the range of memory it sizes itself to (`memory`,
    its figures by their names, None where it declares none).

    Read by its lines, as `bx_action_runs` in gate_registry.py reads the
    run: a run is one quoted string on one line, and a list of patterns is
    on its line or one double-quoted pattern a line up to the line that
    closes it, with comment lines between them skipped. Here and not in the
    registry because a gate's trigger reads it (`oracle_globs`).
    """
    tables: dict[str, dict] = {}
    current = None
    open_list = None
    for raw in (repo_root / "bx.toml").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if open_list is not None:
            tables[current][open_list].extend(re.findall(r'"([^"]*)"', line))
            if line.endswith("]"):
                open_list = None
            continue
        if line.startswith("["):
            header = re.fullmatch(r"\[actions\.([A-Za-z0-9_.-]+)\]", line)
            current = header.group(1) if header else None
            if current is not None:
                tables[current] = {"run": "", "inputs": [], "outputs": [],
                                   "products": [], "bootstrap": [], "deps": [],
                                   "reproducible": None, "memory": None}
            continue
        if current is None:
            continue
        pair = re.fullmatch(r"run\s*=\s*(['\"])(.*)\1", line)
        if pair:
            tables[current]["run"] = pair.group(2)
            continue
        said = re.fullmatch(r"reproducible\s*=\s*(true|false)", line)
        if said:
            tables[current]["reproducible"] = said.group(1) == "true"
            continue
        held = re.fullmatch(r"memory\s*=\s*\{(.*)\}", line)
        if held:
            tables[current]["memory"] = {
                key: int(figure) for key, figure in
                re.findall(r"(\w+)\s*=\s*(\d+)", held.group(1))}
            continue
        listed = re.fullmatch(r"(inputs|outputs|products|bootstrap|deps)\s*=\s*(.*)",
                              line)
        if listed:
            key, value = listed.groups()
            tables[current][key].extend(re.findall(r'"([^"]*)"', value))
            if not value.endswith("]"):
                open_list = key
    return tables


def oracle_globs(repo_root: Path, action: str) -> list[str]:
    """The trigger of a gate that judges what `action` writes: the inputs and
    the outputs `[actions.<action>]` of bx.toml declares, or the whole tree
    when bx.toml declares no such action or one that reads nothing."""
    table = bx_action_tables(repo_root).get(action)
    if not table or not table["inputs"]:
        return ["**"]
    return list(dict.fromkeys(table["inputs"] + table["outputs"]))


def triggers_of(repo_root: Path, spec: dict, changed=None) -> list[str]:
    """One gate's trigger globs, derived from its entry `spec`: its
    workflows' `paths:`, its own lists, the build context of the image it
    runs in, what it builds, what the ledgers it names enrol, the ledger it
    asks of with the files that one binds, what the action that writes the
    oracles it judges by reads and writes, what changes the answers of the
    cargo commands its verdict is, and the sources of the crate whose modules
    it follows.

    `narrows` is the one case where a gate does not inherit its workflow's
    trigger. A workflow with no `paths:` filter is telling CI "run this on
    every push", which is a statement about a runner that is paid for by the
    minute and not about what the check reads. Inheriting it locally makes
    the catch-all the trigger for the gate, so the whole conformance suite
    would run for a README edit. A narrowing gate states its real inputs in
    `local`/`extra` instead, and the self-test holds the two properties that
    keep the narrowing from becoming a coverage hole: the workflow it
    narrows must actually be unfiltered (or there is nothing to narrow), and
    the gate must be left with triggers of its own (or it never runs).

    `changed` is the paths a caller asks of, where it asks of no other: what
    could reach none of them is then not derived. That is the module trees,
    half a second for the generator's, where no path is one of
    `MODULE_SOURCES`.
    """
    globs: list[str] = list(spec.get("local", []))
    for wf in spec.get("workflows", []):
        wf_globs = workflow_paths(repo_root, wf)
        if spec.get("narrows") and wf_globs == ["**"]:
            # The catch-all is dropped; the workflow FILE is not. Editing
            # a lane is a reason to run what that lane runs, and every
            # filtered workflow classifies its own edits by naming itself
            # in `paths:`. Without this line an unfiltered lane's file is
            # unclassified, so touching it buys the full suite — measured
            # at 27 gates including the 408s vendor smoke.
            globs.append(f".github/workflows/{wf}")
            continue
        globs.extend(wf_globs)
    globs.extend(spec.get("extra", []))
    if spec.get("container"):
        # The image is the gate's environment: a version moved in its
        # Containerfile is a change the gate judges (ADR 0145, D3), so the
        # image's build context selects the gate as its sources do.
        globs.append(image_context(spec["container"]))
    for key, profile in SECCOMP_PROFILES.items():
        if spec.get(key):
            # The seccomp profile the image is started with is its
            # environment as much as the image is (`container_options` in
            # gate_table.py).
            globs.append(profile)
    for built in spec.get("builds", []):
        globs.extend(built_inputs(repo_root, built))
    if spec.get("enrolled_by"):
        # What the ledgers enrol, read from their configs on every call:
        # a tree enrolled tomorrow selects the gate on the same commit.
        globs.extend(enrolled_globs(repo_root, spec["enrolled_by"])
                     or ["**"])
    if spec.get("ledger"):
        # The ledger's config, its store and the files the store binds.
        globs.extend(ledger_touched(repo_root, spec["ledger"]) or ["**"])
    if spec.get("oracles_written_by"):
        # What the action that writes the oracles the gate judges by reads
        # and writes ("The oracles an action writes, judged by a gate").
        globs.extend(oracle_globs(repo_root, spec["oracles_written_by"]))
    if spec.get("cargo_answered_by"):
        # What the script's cargo commands read that changes what they
        # answer, where that answer is the gate's verdict.
        globs.extend(cargo_answer_globs(repo_root, spec["cargo_answered_by"]))
    if spec.get("modules_followed_from") and (
            changed is None
            or any(path.endswith(MODULE_SOURCES) for path in changed)):
        # The manifests and sources a program that follows the module trees of
        # the crates in a directory opens ("What a reader of the crates in a
        # directory opens").
        globs.extend(module_source_globs(repo_root, spec["modules_followed_from"]))
    return list(dict.fromkeys(globs))


def reads_of(repo_root: Path, spec: dict):
    """What one gate's run reads that does not select it, from its entry
    `spec`, sorted: `built_reads` of each shared build it names (`builds`,
    "What a build reads that does not select it"), what a run of the script
    it names in `searched_by` reads (`searched_reads`, "What a gate's own
    script reads"), what a run of the program it names in
    `reads_declared_by` reads (`declared_reads`, "What a gate's program says
    it reads"), what cargo reads for the commands of the script it names
    in `cargo_run_by` beside what changes their answers (`cargo_run_reads`,
    "What a gate's cargo commands read"), and what the validator reads for the
    ledger it names in `ledger` (`ledger_reads`). A gate keyed on its triggers is
    keyed on these too, and a gate keyed on its reads is keyed on these and not
    on its triggers (`gate_inputs` in gate_table.py).

    `None` when the entry names a script or a program whose reads cannot be
    derived: what the gate reads is then not known, and its key is the whole
    tree."""
    reads = {p for built in spec.get("builds", [])
             for p in built_reads(repo_root, built)}
    for name, derive in READS_DERIVED_FROM.items():
        if spec.get(name):
            derived = derive(repo_root, spec[name])
            if derived is None:
                return None
            reads.update(derived)
    return sorted(reads)


# The names of an entry that say where a gate's reads are derived from, each
# with the function that derives them from the file the entry names.
READS_DERIVED_FROM = {
    "searched_by": searched_reads,
    "reads_declared_by": declared_reads,
    "cargo_run_by": cargo_run_reads,
    "ledger": ledger_reads,
}
