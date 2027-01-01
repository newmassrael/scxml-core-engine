#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""What embed/MANIFEST.json is made of, and whether it was made from them.

The manifest is generated: `emit_embed_manifest.sh` has clang parse each public
header `package_embed.sh` puts under embed/include/ and records the
declarations. So it is a function of its inputs, and it is stale exactly when
an input changed and it was not emitted again. Until this module that was found
only in CI, after the push, by a 311-second gate; the repair was a separate
commit, five of eight manifest commits in October and November 2026.

This module is the one place that says what the inputs are:

* the headers the package carries, which it copies there itself
  (`copy-headers`): sce/include/*.h, every directory `SCE_BASE_INCLUDE_DIRS`
  names in sce/sce_base_sources.cmake, the Forge C++ runtime's headers, and
  the headers of the C runtime the C++ engines are built on;
* what clang's include path holds besides them: the trees of QuickJS and
  cpp-httplib, and nlohmann/json and pugixml as the package carries them, each
  the tree third_party/dependencies.json names;
* the tools that turn them into the manifest;
* and what the machine of the scan gives it, which no file of the repository
  says: the clang, the directories it searches, the environment it reads and
  the system headers it opens (`readings`).

The emitter writes embed/MANIFEST.inputs beside the manifest, the stamp
(`Stamp`): the git object id and path of each file, and of each dependency the
SHA-256 of the archive the record names for it, which is what its tree is made
from (docs/adr/0176, D3); the SHA-256 of the manifest they gave; and of each
header the scans known of it, as the SHA-256 of all that one read and the
SHA-256 of the declarations it gave. A dependency's tree is no file of the
repository, and its record entry pins it alone, so a change to another entry, or
to an entry's URLs, moves no input here.

Two questions are asked of a stamp, by two readers:

* `check`: was the manifest emitted from the inputs it is committed with? It
  compares the inputs and the manifest at a snapshot, the working tree, the
  index or a commit, with the stamp at that snapshot. It runs no clang and
  costs under a second, so a commit that changes an input without emitting the
  manifest again is refused at the commit that does it. The CI lane
  `embed-vendor` stays the check of the content.
* `plan`: which headers would a scan here read otherwise than a recorded scan
  of them did? The regeneration (scripts/regen_all_committed_trees.sh) asks it
  before it scans, and has those headers scanned and no others. It has clang
  read every header as the scan would, and not parse them, which costs about a
  thirtieth of the scan. What a header not scanned again declares is taken from
  the committed manifest and proved to be what its scan gave (`Plan`). Whatever
  is not proved is scanned, and a stamp that is missing or cannot be read proves
  nothing. A run that judges the committed manifest sets
  `SCE_EMBED_MANIFEST_SCAN` and has every header scanned whatever the stamp says.

The gate asks `check` of the working tree, which is the tree a gate judges:
its verdict is then a function of the files `reads` names and of nothing a
commit holds, so it can be kept for as long as those files stand
(tools/git-hooks/gates/embed-manifest-stamp.py).

Subcommands (PACKAGE is the directory package_embed.sh wrote, WORK one that a
scan of it works in):
  include-dirs           the SCE_BASE_INCLUDE_DIRS, one per line
  copy-headers DIR       write the headers the package carries under DIR
  clang-flags PACKAGE    the flags a scan gives clang, one per line
  plan PACKAGE WORK      write into WORK which headers have to be scanned
                         (WORK/scan, one per line) and what the others gave, and
                         say why; with --every-header, all of them
  write PACKAGE WORK     write into PACKAGE the manifest and its stamp, from what
                         the scans planned in WORK gave (WORK/gave/<header>.jsonl)
  settle PACKAGE         take the manifest and stamp emitted into PACKAGE into
                         embed/, each where it says something new
  check --staged         the index against its stamp (pre-commit)
  check --tree           the working tree against its stamp (the gate, CI)
  check --rev REV        a commit against its stamp
  canon FILE             the manifest without its label fields, as JSON
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(ROOT / "scripts" / "lib"))
import sce_third_party  # noqa: E402  (the record's reader, beside this tree's scripts)

SOURCES_CMAKE = "sce/sce_base_sources.cmake"
MANIFEST = "embed/MANIFEST.json"
STAMP = "embed/MANIFEST.inputs"

#: The compiler of the scan, as emit_embed_manifest.sh takes it.
CLANG = os.environ.get("CLANG") or "clang++-19"

#: Set by a run whose subject is the committed manifest itself
#: (scripts/gates/regen-reproduces.sh): it has every header scanned whatever the
#: stamp says, and the committed files keep their bytes where the scans agree
#: with them, whichever clang made them.
ALWAYS_SCAN = "SCE_EMBED_MANIFEST_SCAN"

#: The dependencies whose trees clang is given beside the package. Public
#: headers include them (scripting/JSEngine.h includes "quickjs.h",
#: events/HttpResponseUtils.h <httplib.h>), and the package does not carry
#: them, since the consumer provides each tier. The scan is a tool of this
#: repository and not of the package, so it reaches into their trees. Without
#: them the parse depended on what the host had installed: where the system
#: path held no quickjs.h, clang's degraded AST wrote `int` for
#: `std::vector<...>` and the manifest drifted from the committed one.
INCLUDE_ROOT_DEPENDENCIES = ["quickjs", "cpp-httplib"]

#: The dependencies the package carries besides the public headers
#: (package_embed.sh copies them from their trees), each with the directory of
#: the package clang is given for it.
PACKAGED_DEPENDENCIES = {
    "nlohmann_json": "third_party/nlohmann_json/include",
    "pugixml": "third_party/pugixml/src",
}

#: The headers no scan parses: each needs a dependency the package does not
#: carry by default, so its declarations enter a consumer's build only where
#: the consumer has that dependency, and leaving it out keeps the manifest of
#: the core API reproducible.
NOT_SCANNED = {
    "SpdlogBackend.h",  # spdlog's headers (package_embed.sh --with-spdlog)
    "EmscriptenFetchClient.h",  # Emscripten only, not part of the host API
}

#: The headers of the package that are C11's alone, by their paths below its
#: include/. A scan reads each as C11 and every other header as C++17, so each
#: still has to compile alone, in the language it is written for. Such a header
#: refuses C++ with an `#error`: `sce/engine/rows.h` holds the row macros a
#: C11 table is written with, which C++ has as functions of `tables.h`.
#:
#: The scan of one records its own declarations and no other header's: what it
#: includes is listed as C++ reads it, by that header's own scan, and the same
#: declarations under their C names would contradict that listing.
C11_HEADERS = ("sce/engine/rows.h",)

#: The tools that turn the inputs into the manifest. What else those scripts
#: read decides how many headers are parsed at once (scripts/lib/
#: sce_build_jobs.sh) or what the package holds beside its headers, and no byte
#: of the manifest.
TOOLS = [
    "scripts/package_embed.sh",
    "scripts/emit_embed_manifest.sh",
    "scripts/_embed_manifest_filter.py",
    "scripts/embed_manifest.py",
    "scripts/lib/sce_third_party.py",
    sce_third_party.MODULE,
    SOURCES_CMAKE,
]

#: Those of them that turn what clang reads of a header into its declarations,
#: so an edit of one has every header scanned again. The others decide which
#: headers the package holds and where a dependency's tree lies, and what they
#: give a scan is in what it reads: the text and the files (`readings`).
SCANNERS = [
    "scripts/emit_embed_manifest.sh",
    "scripts/_embed_manifest_filter.py",
    "scripts/embed_manifest.py",
]

#: How many scans the stamp keeps of one header, each of what another machine
#: gives it: a compiler, a system header or a Python of its own. One more starts
#: the header's list again, so an upgrade of the machines does not leave its
#: predecessors' lines in the file for good.
SCANS_KEPT = 4

#: The fields of the manifest that label an emit rather than describe the
#: headers: the HEAD it ran at, and the compiler. Two emits of the same
#: headers agree on everything else.
LABELS = ["embed_version", "clang_version"]

HEADER = """\
# The inputs embed/MANIFEST.json was emitted from: the git object id and path of
# each file, and a dependency as the SHA-256 of its archive in
# third_party/dependencies.json; then the SHA-256 of the manifest they gave; then
# a line for each header and each scan known of it: the SHA-256 of all that clang
# read for it, system headers included, and that of the declarations it gave
# (scripts/embed_manifest.py).
# Written by scripts/emit_embed_manifest.sh; regenerate both with
# `bx --action regen-embed-manifest`. A commit whose inputs differ from these
# is refused (scripts/gates/embed-manifest-stamp.sh).
"""


class Malformed(Exception):
    """A stamp that does not say what a stamp says."""


class Stamp(NamedTuple):
    """What embed/MANIFEST.inputs records: every input by path, the SHA-256 of
    the manifest they gave (`digest`), and of each header the scans known of it,
    by the SHA-256 of what one read (`Reading`) that of the declarations it gave
    (`declared`)."""

    inputs: dict[str, str]
    manifest: str
    scans: dict[str, dict[str, str]]

    def text(self) -> str:
        """One line for one fact, in the order of the path it is about, so two
        changes meet in a line only where they move the same file."""
        lines = [f"{oid} {path}" for path, oid in sorted(self.inputs.items())]
        lines.append(f"manifest {self.manifest}")
        lines += [
            f"scan {read} {gave} {header}"
            for header, known in sorted(self.scans.items())
            for read, gave in sorted(known.items())
        ]
        return HEADER + "".join(f"{line}\n" for line in lines)


_INPUT_LINE = re.compile(r"([0-9a-f]{40}|[0-9a-f]{64}) (\S.*)")
_MANIFEST_LINE = re.compile(r"manifest ([0-9a-f]{64})")
_SCAN_LINE = re.compile(r"scan ([0-9a-f]{64}) ([0-9a-f]{64}) (\S.*)")


def stamped(text: str) -> Stamp:
    """The stamp `text` is, or `Malformed`: a line that is none of a stamp's, a
    path, a manifest or a scan named twice, or a stamp that lacks one of its
    parts (one cut short, one of a conflict, one of a form before this one)."""
    if not text.endswith("\n"):
        raise Malformed("its last line is cut short, or it is empty")
    paths: dict[str, str] = {}
    manifests: list[str] = []
    scans: dict[str, dict[str, str]] = {}
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith("#"):
            continue
        if found := _INPUT_LINE.fullmatch(line):
            if found[2] in paths:
                raise Malformed(f"line {number} names {found[2]} a second time")
            paths[found[2]] = found[1]
        elif found := _MANIFEST_LINE.fullmatch(line):
            manifests.append(found[1])
        elif found := _SCAN_LINE.fullmatch(line):
            known = scans.setdefault(found[3], {})
            if found[1] in known:
                raise Malformed(f"line {number} names a scan of {found[3]} a second time")
            known[found[1]] = found[2]
        else:
            raise Malformed(f"line {number} is no line of a stamp: {line[:80]!r}")
    if not paths or len(manifests) != 1 or not scans:
        raise Malformed(
            f"it names {len(paths)} input(s), {len(manifests)} manifest(s) and the scans "
            f"of {len(scans)} header(s), and a stamp names one manifest and at least one "
            f"of each other"
        )
    return Stamp(paths, manifests[0], scans)


def git(*args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True
    ).stdout


class Snapshot:
    """The tree being judged: the working tree, the index, or a commit."""

    def __init__(self, rev: str | None = None, staged: bool = False) -> None:
        self.rev = rev
        self.staged = staged

    def read(self, path: str) -> str | None:
        """The text of `path` in this snapshot, or `None` where it has none. A
        byte that is no text is read as one that no reader here takes."""
        if self.rev is None and not self.staged:
            file = ROOT / path
            return file.read_text(encoding="utf-8", errors="replace") if file.is_file() else None
        spec = f":{path}" if self.staged else f"{self.rev}:{path}"
        result = subprocess.run(
            ["git", "-C", str(ROOT), "show", spec],
            capture_output=True,
            encoding="utf-8",
            errors="replace",
        )
        return result.stdout if result.returncode == 0 else None

    def files(self, specs: list[str], dirs: list[str]) -> dict[str, str]:
        """The object id of each input (`is_input`) under a path of `specs`, by
        path.

        In the working tree that is every file on disk, whatever the index
        holds: the package is copied from the disk, so a header no commit holds
        yet (one the generator just wrote) is read as any other, and a copy of
        the tree (a build machine's) need not record in its index what the
        checkout's does. Each is hashed as git would store it."""
        if self.rev is None and not self.staged:
            paths = on_disk(specs, dirs)
            return dict(zip(paths, git("hash-object", "--", *paths).split())) if paths else {}
        if self.rev is not None:
            text = git("ls-tree", "-r", "-z", "--full-tree", self.rev, "--", *specs)
        else:
            text = git("ls-files", "-s", "-z", "--", *specs)
        # A tree's record is `<mode> blob <oid>`, an index's `<mode> <oid> <stage>`.
        column = 2 if self.rev is not None else 1
        entries = (record.split("\t", 1) for record in text.split("\0") if record)
        return {path: meta.split(" ")[column] for meta, path in entries if is_input(path, dirs)}


def on_disk(specs: list[str], dirs: list[str]) -> list[str]:
    """Each input (`is_input`) the disk holds under a path of `specs`, sorted.
    git is not asked, since the package is made in a copy of the tree that may
    hold no repository."""
    found: set[str] = set()
    for spec in specs:
        base = ROOT / spec
        files = [base] if base.is_file() else base.rglob("*")
        found.update(p.relative_to(ROOT).as_posix() for p in files if p.is_file())
    return sorted(path for path in found if is_input(path, dirs))


def include_dirs(snapshot: Snapshot) -> list[str]:
    """`SCE_BASE_INCLUDE_DIRS` of sce/sce_base_sources.cmake: the directories
    under sce/include/ the package carries."""
    text = snapshot.read(SOURCES_CMAKE)
    if text is None:
        raise SystemExit(f"embed_manifest: {SOURCES_CMAKE} not found")
    # A comment ends at its line and may hold a parenthesis, which would end
    # the block where it stands, so the comments go before the block is found.
    code = "\n".join(line.split("#", 1)[0] for line in text.splitlines())
    block = re.search(r"set\(SCE_BASE_INCLUDE_DIRS\s+(.*?)\)", code, re.S)
    if block is None:
        raise SystemExit(f"embed_manifest: {SOURCES_CMAKE} sets no SCE_BASE_INCLUDE_DIRS")
    lines = (line.strip() for line in block.group(1).splitlines())
    return [line for line in lines if line]


#: Where the headers the package carries come from. Of sce/include/ its own
#: headers and the directories `SCE_BASE_INCLUDE_DIRS` names. The Forge C++
#: runtime, which the C++ sce-codegen writes includes (<sce/forge/algorithm.h>,
#: <sce/forge/span.h>, ...): the whole directory, as the top-level
#: CMakeLists.txt installs it, so a vendored tree compiles generated code as an
#: installed one does. And of the C runtime the one engine's headers
#: (docs/adr/0064, decision 8; docs/adr/0224), since a generated C++ machine's
#: policy holds the document's rows as <sce/engine/tables.h> declares them, with
#: the portability macros <sce/engine/procedures.h> includes
#: (docs/adr/0242, the amendment of 2026-12-21).
PUBLIC_HEADERS = "sce/include"
FORGE_HEADERS = "backends/cpp/forge-runtime/include/sce/forge"
ENGINE_HEADERS = "backends/c/runtime/include/sce/engine"
PORTABILITY_HEADER = "backends/c/runtime/include/sce/portability.h"

#: Where a header of the package can come from; which files there are ones is
#: `is_input`'s to say.
HEADERS_FROM = [PUBLIC_HEADERS, FORGE_HEADERS, ENGINE_HEADERS, PORTABILITY_HEADER]

#: The include directories those lie under. A header lands under the package's
#: include/ at its path below one of them, which sce_core puts on a consumer's
#: include path.
INCLUDE_TREES = [
    PUBLIC_HEADERS,
    "backends/cpp/forge-runtime/include",
    "backends/c/runtime/include",
]


def pathspecs() -> list[str]:
    """Where `inputs` looks for them: literal prefixes, which `ls-files`,
    `ls-tree` and the disk all read alike. The rule itself is `is_input`, which
    names nothing outside them."""
    return [*HEADERS_FROM, *TOOLS]


def reads() -> list[str]:
    """Every path a `check` of a tree can read of it, as the paths this module
    names: what is under a prefix `inputs` looks at (`pathspecs`), the
    manifest and its stamp, and the record of the dependencies. A directory
    stands for every file under it.

    The gate registry keys the gate's kept verdict on these
    (`reads_declared_by` in the gate's entry, "What a gate's program says it
    reads" in tools/git-hooks/trigger_globs.py), so a path this module starts
    to read joins the list in the same edit."""
    return [*pathspecs(), MANIFEST, STAMP, sce_third_party.RECORD]


def is_input(path: str, dirs: list[str]) -> bool:
    """Whether `path` is an input of the manifest: a header at the root of
    sce/include/ or in one of the two runtimes' directories, any file of a
    directory `SCE_BASE_INCLUDE_DIRS` names (`dirs`), and what this module
    names file by file."""
    for flat in (PUBLIC_HEADERS, FORGE_HEADERS, ENGINE_HEADERS):
        rest = path.removeprefix(flat + "/")
        if rest != path and "/" not in rest and rest.endswith(".h"):
            return True
    if any(path.startswith(f"{PUBLIC_HEADERS}/{d}/") for d in dirs):
        return True
    return path == PORTABILITY_HEADER or path in TOOLS


def dependencies(snapshot: Snapshot) -> dict[str, str]:
    """The archive SHA-256 of each dependency clang reads, by a label that
    names its entry in the record: the tree the store holds for it is made from
    that archive alone (docs/adr/0176, D3)."""
    record = snapshot.read(sce_third_party.RECORD)
    if record is None:
        raise SystemExit(f"embed_manifest: {sce_third_party.RECORD} not found")
    return {
        f"{sce_third_party.RECORD}#{name}": sce_third_party.entry(name, record)["sha256"]
        for name in [*INCLUDE_ROOT_DEPENDENCIES, *PACKAGED_DEPENDENCIES]
    }


def inputs(snapshot: Snapshot) -> dict[str, str]:
    """Each input by path, a file as its object id and a dependency as its
    label and its archive's SHA-256."""
    return snapshot.files(pathspecs(), include_dirs(snapshot)) | dependencies(snapshot)


def below_include(path: str) -> str | None:
    """Where the package holds the header at `path` of this tree, below its
    include/; `None` for an input that is no header."""
    for tree in INCLUDE_TREES:
        if path.startswith(f"{tree}/"):
            return path.removeprefix(f"{tree}/")
    return None


def packaged() -> dict[str, Path]:
    """Each header the package carries, by its path below the package's
    include/, as the file of this tree it is a copy of."""
    dirs = include_dirs(Snapshot())
    out: dict[str, Path] = {}
    for path in on_disk(HEADERS_FROM, dirs):
        name = below_include(path)
        if name is None:
            raise SystemExit(f"embed_manifest: {path} is under none of {INCLUDE_TREES}")
        out[name] = ROOT / path
    for directory in dirs:
        if not any(name.startswith(f"{directory}/") for name in out):
            raise SystemExit(
                f"embed_manifest: SCE_BASE_INCLUDE_DIRS of {SOURCES_CMAKE} names "
                f"{directory}, and {PUBLIC_HEADERS}/{directory}/ holds no file"
            )
    return out


def copy_headers(into: Path) -> None:
    """Write every header the package carries (`packaged`) under `into`."""
    for name, source in packaged().items():
        target = into / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(source, target)


def foreign_headers(package: Path) -> list[str]:
    """Each path below the include/ of `package` that is not, byte for byte,
    the header this tree gives a package there: a header of another tree, or
    one the list above does not name. A stamp says which files of this tree a
    manifest was emitted from, which is true of a package that holds them."""
    ours = packaged()
    include = package / "include"
    theirs = {p.relative_to(include).as_posix(): p for p in include.rglob("*") if p.is_file()}
    return sorted(
        name
        for name in ours.keys() | theirs.keys()
        if name not in ours
        or name not in theirs
        or ours[name].read_bytes() != theirs[name].read_bytes()
    )


def scanned_headers(package: Path) -> list[Path]:
    """The headers of `package` a scan parses, each alone, by path."""
    include = package / "include"
    headers = [p for p in include.rglob("*.h") if p.is_file() and p.name not in NOT_SCANNED]
    return sorted(headers, key=lambda p: p.relative_to(include).as_posix())


def include_roots(package: Path) -> dict[str, Path]:
    """The directories clang searches before its own, in the order it is given
    them, each by a name that is the same wherever the package and the store
    lie. A dependency's tree is probed here, where the message can say how to
    get it: a directory that is not there reaches clang as a flag it ignores."""
    roots = {"package/include": package / "include"}
    for name, below in PACKAGED_DEPENDENCIES.items():
        roots[f"package/{name}"] = package / below
    for name in INCLUDE_ROOT_DEPENDENCIES:
        root = sce_third_party.tree(name)
        if not root.is_dir():
            raise SystemExit(
                f"embed_manifest: the tree of {name} is missing: {root}\n"
                "  The scan reads the trees of the dependencies the package does not carry\n"
                f"  ({', '.join(INCLUDE_ROOT_DEPENDENCIES)}). Populate the store with:\n"
                "    cmake -DSCE_THIRD_PARTY=all -P cmake/SCEThirdParty.cmake"
            )
        roots[f"tree/{name}"] = root
    return roots


def clang_flags(roots: dict[str, Path], c11: bool = False) -> list[str]:
    """What decides how clang reads a header: the language, C11's for one of
    `C11_HEADERS` (`c11`), and where an include is searched for."""
    flags = ["-std=c11", "-x", "c-header"] if c11 else ["-std=c++17", "-x", "c++-header"]
    for root in roots.values():
        flags += ["-I", str(root)]
    return flags


class Unread(Exception):
    """clang could not be asked what it reads."""


#: A line marker of clang's preprocessed text: the file the lines after it are of.
_OPENED = re.compile(rb'^# \d+ "((?:[^"\\\n]|\\.)*)"', re.M)


def run_clang(*args: str) -> subprocess.CompletedProcess[bytes]:
    """clang as it is from the root directory, so no output names the one it
    was started in; `Unread` where it is not there or refuses."""
    program = shutil.which(CLANG)
    if program is None:
        raise Unread(f"there is no {CLANG} here")
    try:
        done = subprocess.run([os.path.abspath(program), *args], capture_output=True, cwd="/")
    except OSError as err:
        raise Unread(f"{CLANG} could not be run: {err}") from err
    if done.returncode != 0:
        said = done.stderr.decode("utf-8", "replace").strip().splitlines()
        raise Unread(f"{CLANG} failed: {said[0] if said else done.returncode}")
    return done


class Reading(NamedTuple):
    """What a scan of one header reads: the SHA-256 of all of it, and which
    headers of the package it opens, by their paths below its include/."""

    sha256: str
    opened: frozenset[str]


def readings(package: Path, jobs: int) -> tuple[str, dict[str, Reading], dict[str, str]]:
    """The name of the clang here, what it reads for each header of `package` a
    scan parses, and of each it cannot be asked about, why. Headers go by their
    paths below the package's include/.

    A scan of a header is a function of what its `Reading` names, so two that
    read the same give the same declarations:

    * what every header has in common: the tools that turn what clang reads into
      declarations (`SCANNERS`) and the Python they run in; the archive of each
      dependency; and the command the clang driver runs, which holds its version,
      its target, the flags, every directory it searches, and what a
      configuration file or a variable of the environment (CPATH) added;
    * its preprocessed text with the macros it defines (`-E -dD`), which is what
      clang parses. It names each file it came from, so it is clang that says
      which those are, and a header that appeared where an `__has_include` or
      the search order would find it shows, though no file recorded before moved;
    * and the bytes of each of those files, since a declaration's record can hold
      where in its file it stands, which the text alone does not say.

    A path below the package or a tree is written by the name of its root
    (`include_roots`). clang is told apart by the version it prints, which
    carries the revision of the distribution's package, and not by the bytes of
    its libraries."""
    package = package.absolute()
    include = package / "include"
    roots = include_roots(package)
    flags = clang_flags(roots)
    c11_flags = clang_flags(roots, c11=True)
    spelled = [(os.fsencode(root), name.encode()) for name, root in roots.items()]

    def named(text: bytes) -> bytes:
        for root, name in spelled:
            text = text.replace(root, name)
        return text

    def preprocessed(header: Path) -> tuple[str, set[bytes]] | Unread:
        c11 = header.relative_to(include).as_posix() in C11_HEADERS
        try:
            text = run_clang("-E", "-dD", *(c11_flags if c11 else flags), str(header)).stdout
        except Unread as err:
            return err
        names = (name for name in set(_OPENED.findall(text)) if not name.startswith(b"<"))
        opened = {re.sub(rb"\\(.)", rb"\1", name) for name in names}
        return hashlib.sha256(named(text)).hexdigest(), opened

    clang = run_clang("--version").stdout.decode("utf-8", "replace").splitlines()[0].strip()
    alike = hashlib.sha256(f"python {platform.python_version()}\n".encode())
    for tool in SCANNERS:
        content = hashlib.sha256((ROOT / tool).read_bytes()).hexdigest()
        alike.update(f"tool {content} {tool}\n".encode())
    for label, archive in sorted(dependencies(Snapshot()).items()):
        alike.update(f"archive {archive} {label}\n".encode())
    for language in (flags, c11_flags):
        alike.update(named(run_clang("-###", "-fsyntax-only", *language, os.devnull).stderr))

    headers = scanned_headers(package)
    with ThreadPoolExecutor(max_workers=max(jobs, 1)) as pool:
        texts = dict(zip(headers, pool.map(preprocessed, headers)))

    contents: dict[bytes, str] = {}
    read: dict[str, Reading] = {}
    unread: dict[str, str] = {}
    for header, text in texts.items():
        name = header.relative_to(include).as_posix()
        if isinstance(text, Unread):
            unread[name] = str(text)
            continue
        sha256, opened = text
        try:
            for path in opened - contents.keys():
                content = Path(os.fsdecode(path)).read_bytes()
                contents[path] = hashlib.sha256(content).hexdigest()
        except OSError as err:
            unread[name] = f"a file clang read cannot be read: {err}"
            continue
        whole = alike.copy()
        whole.update(f"text {sha256} {name}\n".encode())
        for path, content in sorted((named(path), contents[path]) for path in opened):
            whole.update(f"file {content} ".encode() + path + b"\n")
        below = os.fsencode(include) + b"/"
        read[name] = Reading(
            whole.hexdigest(),
            # As _embed_manifest_filter.py names the file of a declaration.
            frozenset(
                os.path.relpath(os.fsdecode(path), include)
                for path in opened
                if path.startswith(below)
            ),
        )
    return clang, read, unread


def digest(manifest: str) -> str:
    """What a stamp records of a manifest's text: the SHA-256 of what it says
    apart from its labels (`canon`), so two emits of the same headers have
    one."""
    return hashlib.sha256(canon(manifest).encode()).hexdigest()


def declared(lines: Iterable[str]) -> str:
    """What a stamp records of the declarations a scan gave: the SHA-256 of
    their lines (_embed_manifest_filter.py), each once, sorted."""
    return hashlib.sha256("".join(f"{line}\n" for line in sorted(set(lines))).encode()).hexdigest()


def some(paths: list[str]) -> str:
    """The first few of `paths`, and how many more there are."""
    more = f" and {len(paths) - 3} more" if len(paths) > 3 else ""
    return ", ".join(paths[:3]) + more


def differing(recorded: dict[str, str], current: dict[str, str]) -> list[str]:
    """The inputs one of the two has and the other has not, or has otherwise."""
    return sorted(
        path for path in recorded.keys() | current.keys() if recorded.get(path) != current.get(path)
    )


class NoRecord(Exception):
    """Why nothing is known of the scans before this one, so every header has to
    be scanned."""


def recorded_scans(package: Path) -> tuple[Stamp, dict[str, list[str]]]:
    """The committed stamp, and the lines of the committed manifest by the header
    each names; `NoRecord` where a run judges that manifest, where either is
    not what the other says, or where `package` holds another tree's headers."""
    if os.environ.get(ALWAYS_SCAN):
        raise NoRecord(f"{ALWAYS_SCAN} is set, so the committed manifest is judged by a scan")
    tree = Snapshot()
    text = tree.read(STAMP)
    if text is None:
        raise NoRecord(f"there is no {STAMP}")
    try:
        recorded = stamped(text)
    except Malformed as err:
        raise NoRecord(f"{STAMP} cannot be read as a stamp: {err}") from err
    manifest = tree.read(MANIFEST)
    if manifest is None:
        raise NoRecord(f"there is no {MANIFEST}")
    try:
        held = digest(manifest)
    except ValueError as err:
        raise NoRecord(f"{MANIFEST} cannot be read: {err}") from err
    if held != recorded.manifest:
        raise NoRecord(f"{MANIFEST} is not the manifest its stamp was written with")
    if foreign := foreign_headers(package):
        raise NoRecord(f"{package}/include is not the package of this tree: {some(foreign)}")
    lines: dict[str, list[str]] = {}
    for symbol in json.loads(manifest)["symbols"]:
        # As the filter writes a line, and `declared` reads one.
        line = json.dumps(symbol, sort_keys=True, ensure_ascii=False)
        lines.setdefault(symbol["header"], []).append(line)
    return recorded, lines


#: What a plan leaves in the directory it is written into: the headers to scan,
#: one per line, for the emitter, which puts what each gave under `GAVE`; and
#: the rest of it, for `write`.
SCAN, GAVE, PLAN = "scan", "gave", "plan.json"


class Plan(NamedTuple):
    """Which headers of a package have to be scanned, and what is known without a
    scan of the others.

    A header is kept where both of these hold, and is scanned otherwise:

    * a scan recorded of it read what a scan here would read (`Reading`), so a
      scan here would give what that one gave;
    * and the declarations the committed manifest holds of the headers of the
      package it opens are, by their digest, what that one gave (`declared`).

    The manifest is the union of what its scans gave and does not say which gave
    a declaration. That a scan gives all that the manifest holds of the headers
    it opens is so of nearly every one, and is not assumed of any: a header can
    declare more, or less, where another includes it after a macro of its own.
    The digest is what tells the two apart. So the union `write` makes is that
    of a scan of every header, and a declaration no scan gives any more is in
    none of its parts."""

    clang: str
    #: The headers to scan, and of each other what its recorded scan gave.
    scan: list[str]
    kept: dict[str, str]
    #: The lines of the manifest the kept ones gave, together.
    lines: list[str]
    #: What was read for each header, and the scans recorded of it that still
    #: stand: those of other machines, where no file of the repository it opens
    #: moved.
    read: dict[str, str]
    known: dict[str, dict[str, str]]


def plan(package: Path, work: Path, jobs: int, every_header: bool) -> str:
    """Write into `work` the plan of a scan of `package` (`Plan`), and say what
    has to be scanned and why.

    What clang reads is taken here, before the scan. A file that moves under the
    scan is then recorded as it was before, which the next plan finds moved and
    scans; read after the scan, it would vouch for declarations of the file that
    was."""
    if not scanned_headers(package):
        raise SystemExit(f"embed_manifest: {package}/include holds no header to scan")
    try:
        clang, read, unread = readings(package, jobs)
    except Unread as err:
        raise SystemExit(f"embed_manifest: {err}") from err
    headers = sorted(read.keys() | unread.keys())
    kept: dict[str, str] = {}
    lines: set[str] = set()
    known: dict[str, dict[str, str]] = {}
    why: list[str] = []
    try:
        if every_header:
            raise NoRecord("a scan of every header was asked for")
        recorded, held = recorded_scans(package)
    except NoRecord as err:
        why.append(str(err))
    else:
        moved = differing(recorded.inputs, inputs(Snapshot()))
        if moved:
            why.append(f"{len(moved)} input(s) moved: {some(moved)}")
        shared = any(
            path in SCANNERS or path.startswith(f"{sce_third_party.RECORD}#") for path in moved
        )
        changed = {below_include(path) for path in moved}
        unknown: list[str] = []
        read_other: list[str] = []
        gave_other: list[str] = []
        for header, reading in sorted(read.items()):
            scans = recorded.scans.get(header, {})
            if not shared and reading.opened.isdisjoint(changed):
                known[header] = scans
            listed = reading.opened
            if header in C11_HEADERS:
                listed = listed.intersection(C11_HEADERS)
            given = [line for name in listed for line in held.get(name, ())]
            if not scans:
                unknown.append(header)
            elif reading.sha256 not in scans:
                read_other.append(header)
            elif scans[reading.sha256] != declared(given):
                gave_other.append(header)
            else:
                kept[header] = scans[reading.sha256]
                lines.update(given)
        for found, cause in (
            (unknown, "have no scan recorded"),
            (read_other, f"are read by {clang} here as no recorded scan of them read"),
            (gave_other, "gave other declarations than the manifest holds of what they read"),
        ):
            if found:
                why.append(f"{len(found)} {cause}: {some(found)}")
    if unread:
        first = min(unread)
        why.append(f"{len(unread)} could not be read as a scan would: {first}: {unread[first]}")

    scan = [header for header in headers if header not in kept]
    planned = Plan(
        clang,
        scan,
        kept,
        sorted(lines),
        {header: reading.sha256 for header, reading in read.items()},
        known,
    )
    # What a scan of another plan left there is no answer to this one.
    shutil.rmtree(work / GAVE, ignore_errors=True)
    work.mkdir(parents=True, exist_ok=True)
    (work / PLAN).write_text(json.dumps(planned._asdict()), encoding="utf-8")
    (work / SCAN).write_text(
        "".join(f"{header}\n" for header in scan), encoding="utf-8", newline="\n"
    )
    said = f"{MANIFEST}: {len(scan)} of {len(headers)} public header(s) to scan"
    return "\n  ".join([said, *(why or [f"{clang} reads each as a recorded scan of it did"])])


def write(package: Path, work: Path) -> str:
    """Write into `package` the manifest of its headers and the stamp of it, from
    the plan in `work` and what the scans it asked for gave.

    The labels say which emit this is (`LABELS`): the package's VERSION.txt and
    the clang. `non_self_contained_headers` is always empty, since the emitter
    stops at the first header that does not compile alone, and is kept for the
    readers of sce-embed-manifest.v1."""
    planned = Plan(**json.loads((work / PLAN).read_text(encoding="utf-8")))
    include = package / "include"
    headers = [path.relative_to(include).as_posix() for path in scanned_headers(package)]
    if sorted([*planned.scan, *planned.kept]) != sorted(headers):
        raise SystemExit(f"embed_manifest: {package} holds other headers than {work} plans for")
    lines = set(planned.lines)
    gave = dict(planned.kept)
    for header in planned.scan:
        output = work / GAVE / f"{header}.jsonl"
        if not output.is_file():
            raise SystemExit(f"embed_manifest: {header} is to be scanned, and there is no {output}")
        given = {line for line in output.read_text(encoding="utf-8").split("\n") if line}
        gave[header] = declared(given)
        lines |= given

    # Each line is canonical JSON, so sorting the text sorts the symbols.
    symbols = [json.loads(line) for line in sorted(lines)]
    version = package / "VERSION.txt"
    label = version.read_text(encoding="utf-8").strip() if version.is_file() else ""
    manifest = {
        "schema": "sce-embed-manifest.v1",
        "embed_version": label or "unknown",
        "clang_version": planned.clang,
        "symbol_count": len(symbols),
        "non_self_contained_headers": [],
        "symbols": symbols,
    }
    text = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    (package / Path(MANIFEST).name).write_text(text, encoding="utf-8", newline="\n")

    # The stamp names the files of this source tree, so it is refused for a
    # package whose headers are not this tree's.
    if foreign := foreign_headers(package):
        raise SystemExit(
            f"embed_manifest: {package}/include is not the package of this tree, so a "
            f"stamp here would name files its manifest was not emitted from. "
            f"scripts/package_embed.sh writes it; {len(foreign)} header(s) differ: "
            f"{some(foreign)}"
        )
    scans: dict[str, dict[str, str]] = {}
    for header, read in planned.read.items():
        own = {read: gave[header]}
        together = planned.known.get(header, {}) | own
        scans[header] = together if len(together) <= SCANS_KEPT else own
    # Written whole and then given its name, so a failure leaves no part of one.
    stamp = package / Path(STAMP).name
    fresh = stamp.with_name(f"{stamp.name}.new")
    fresh.write_text(
        Stamp(inputs(Snapshot()), digest(text), scans).text(), encoding="utf-8", newline="\n"
    )
    fresh.replace(stamp)
    return (
        f"Wrote {package / Path(MANIFEST).name} ({len(symbols)} symbols, all headers "
        f"self-contained) and {stamp}"
    )


def agree(recorded: Stamp, fresh: Stamp) -> bool:
    """Whether the scans of `fresh` found nothing otherwise than `recorded` says:
    the same inputs and manifest, and for each scan both know, the same
    declarations. A scan `recorded` does not know is another machine's, and
    contradicts nothing."""
    return recorded[:2] == fresh[:2] and all(
        recorded.scans.get(header, {}).get(read, gave) == gave
        for header, scans in fresh.scans.items()
        for read, gave in scans.items()
    )


def settle(package: Path) -> str:
    """Take the manifest and stamp just emitted into `package` into embed/, and
    say what that changed.

    The manifest is taken where its declarations differ from the committed ones,
    so a scan that found the same keeps the labels of the one before it. The
    stamp is taken where it says anything new: an input that moved, or a scan
    that is not recorded, of this machine or of what a header holds now. A run
    that judges the committed files (`ALWAYS_SCAN`) leaves both as they are where
    its scans agree with them (`agree`), and what they contradict it writes, so
    that the judge sees it."""
    fresh = stamped((package / Path(STAMP).name).read_text(encoding="utf-8"))
    emitted = (package / Path(MANIFEST).name).read_text(encoding="utf-8")
    if digest(emitted) != fresh.manifest:
        raise SystemExit(f"embed_manifest: {package} holds a manifest and the stamp of another")
    tree = Snapshot()
    said = []

    committed = tree.read(MANIFEST)
    try:
        same = committed is not None and digest(committed) == fresh.manifest
    except ValueError:
        same = False
    if not same:
        (ROOT / MANIFEST).write_text(emitted, encoding="utf-8", newline="\n")
        said.append(f"{MANIFEST} changed")

    text = tree.read(STAMP)
    try:
        recorded = None if text is None else stamped(text)
    except Malformed:
        recorded = None
    judged = bool(os.environ.get(ALWAYS_SCAN)) and recorded is not None
    if fresh != recorded and not (judged and agree(recorded, fresh)):
        (ROOT / STAMP).write_text(fresh.text(), encoding="utf-8", newline="\n")
        said.append(f"{STAMP} changed")
    return ", ".join(said) or "the scan agrees with the committed manifest and its stamp"


def check(snapshot: Snapshot, where: str) -> int:
    """Whether the stamp at `snapshot` records its inputs and its manifest: 0 if
    so, 1 saying what it does not."""
    wrong: list[str] = []
    recorded = None
    text = snapshot.read(STAMP)
    if text is None:
        wrong.append(f"there is no {STAMP}")
    else:
        try:
            recorded = stamped(text)
        except Malformed as err:
            wrong.append(f"{STAMP} is no stamp: {err}")
    if recorded is not None:
        wrong += differing(recorded.inputs, inputs(snapshot))
        manifest = snapshot.read(MANIFEST)
        try:
            held = None if manifest is None else digest(manifest)
        except ValueError:
            held = None
        if held != recorded.manifest:
            wrong.append(f"{MANIFEST} (not the manifest the stamp was written with)")
    if not wrong:
        return 0
    print(
        f"embed-manifest-stamp: {where} does not hold the manifest and the stamp of its\n"
        f"inputs: {MANIFEST} was not emitted again after one of them changed, or was\n"
        "changed by hand. What differs from the stamp:",
        file=sys.stderr,
    )
    for line in wrong:
        print(f"  {line}", file=sys.stderr)
    print(
        "\nRegenerate on a build machine and commit both files with the change:\n"
        "    bx --action regen-embed-manifest\n"
        "    git add embed/MANIFEST.json embed/MANIFEST.inputs",
        file=sys.stderr,
    )
    return 1


def canon(text: str) -> str:
    """The manifest `text` without its label fields, as canonical JSON; a
    `ValueError` where it is no manifest."""
    manifest = json.loads(text)
    if not isinstance(manifest, dict):
        raise ValueError("it is no JSON object")
    for label in LABELS:
        manifest.pop(label, None)
    return json.dumps(manifest, sort_keys=True, indent=2)


def main() -> int:
    # What this prints is read by bash (the flags clang is given), so a line ends
    # in LF on every platform: a Windows Python's text mode wrote CRLF, and a CR
    # is part of the word to the shell that reads it.
    sys.stdout.reconfigure(newline="\n")
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("include-dirs")
    sub.add_parser("copy-headers").add_argument("dir", type=Path)
    sub.add_parser("c11-headers")
    for command in ("clang-flags", "plan", "write", "settle"):
        packaging = sub.add_parser(command)
        packaging.add_argument("package", type=Path)
        if command in ("plan", "write"):
            packaging.add_argument("work", type=Path)
        if command == "clang-flags":
            packaging.add_argument("--c11", action="store_true")
        if command == "plan":
            packaging.add_argument("--jobs", type=int, required=True)
            packaging.add_argument("--every-header", action="store_true")
    checking = sub.add_parser("check")
    which = checking.add_mutually_exclusive_group(required=True)
    which.add_argument("--staged", action="store_true")
    which.add_argument("--tree", action="store_true")
    which.add_argument("--rev")
    sub.add_parser("canon").add_argument("file", type=Path)
    args = parser.parse_args()

    if args.command == "include-dirs":
        print("\n".join(include_dirs(Snapshot())))
    elif args.command == "copy-headers":
        copy_headers(args.dir)
    elif args.command == "clang-flags":
        print("\n".join(clang_flags(include_roots(args.package), c11=args.c11)))
    elif args.command == "c11-headers":
        print("\n".join(C11_HEADERS))
    elif args.command == "plan":
        print(plan(args.package, args.work, args.jobs, args.every_header))
    elif args.command == "write":
        print(write(args.package, args.work))
    elif args.command == "settle":
        print(settle(args.package))
    elif args.command == "check":
        if args.staged:
            return check(Snapshot(staged=True), "the staged commit")
        if args.tree:
            return check(Snapshot(), "the working tree")
        return check(Snapshot(rev=args.rev), args.rev)
    elif args.command == "canon":
        sys.stdout.write(canon(args.file.read_text(encoding="utf-8")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
