#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""What a line of commits owes before it is submitted, and which run answers it.

    python3 scripts/lib/owed_checks.py <base>..<head> [--stack] [--no-gates]
        prints each check the commits owe, as the command that runs it, and
        beside it the run that answers it for this very content
    python3 scripts/lib/owed_checks.py --answered <commit or range>...
        says of each commit whether an answer was left for it, in no time: for a
        hook that has seconds
    python3 scripts/lib/owed_checks.py --self-test

It runs in a clean checkout whose HEAD is <head>, and starts no check itself.

WHAT IS OWED is read of what the commits change and kept in no list:

  - the lint of each package a Rust source or a manifest of which changed;
  - the unit tests of each module whose source changed, in every library and
    program that compiles the source;
  - each test file that changed, under the name of the program that holds it
    (scripts/lib/test_groups.py), and each that uses a changed module the test
    files share;
  - each test file, and each unit test, that names a changed file that is no
    Rust source: a fixture, a template, a script, a page.

A filter is never one that takes no test: a module without tests of its own has
the whole of its target's unit tests owed, and a target without a test none.

A test that judges what an action of bx.toml derives says so above it
("// judged-after-derivation: <action>"). Where a changed file is an input of the
action, its failure is named and refuses nothing: hosted CI judges it on the
derived tree.

A file that more than MANY test files name is judged by hosted CI's run of the
whole workspace: which of them the change concerns is in no text. The gates that
the change reaches are the landing queue's and hosted CI's to run; they are
named at the end, each under who runs it, and are not missing.

WHERE IT IS OWED (docs/adr/0196, the amendment of 2026-12-28 on it). A branch
owes its tests. The lints are owed once, where the branches stand on one another
and are submitted (--stack): one lint of the workspace covers every commit of
them. So a branch is told which packages that lint will read, and a stack which
tests have a run for the joined content, and neither is refused over it. A check
owed only for what never found a red run (UNPAID) is named and refuses nothing. A
run that is red for this very content is red everywhere.

WHAT ANSWERS is a run bx kept: the log of the run, in target/bx-logs of a
checkout of this repository, holds the command, the commit both machines agreed
on and what each test said, and "bx --jobs <log> --json" the digest of the
content it was given. A run answers a check only where all of this is shown:

  - the content was the commit's and no edit beside it: the digest is the one
    this file computes of the commit;
  - nothing the check reads changed between that commit and <head>, as the
    registry of the gates reads what a cargo command reads
    (tools/git-hooks/trigger_globs.py); a test file that asks git which files
    the repository holds has to have run on the same tree;
  - the command asks for at least the check: its packages, its features, its
    target and a filter that takes every test of the check;
  - the check ran: a test program that ended and a filter that matched a test.
    A filter that matched nothing ends with 0 too, and is no pass.

Whatever cannot be shown leaves the check without an answer. The newest run
that answers decides, green or red.

WHAT NO ANSWER SAYS. A test of what the generator writes names no part of it, so
a change of the generator has none of those tests owed. Where one of the files the
generator is made of changed, that is said beside the answer (WHOLE_SUITE): green
is then what was asked, and not that nothing is red.

AN ANSWER IS LEFT for whoever asks later, in the directory LEFT of git's common
directory, which every checkout of the repository has: under the name of <head>,
of what was asked (a branch's or a stack's) and of the digest of the files that
decide, so an answer of another version of this program is none; --answered says
so with the command that asks this version, which starts no run. It holds the
commits it covers, <base>..<head>. A commit's content never changes, so an answer
that is green stays so; one that is not is written anew by asking again. It is a
note between the programs of one machine and no lock.

Ends with 0 when every check that is owed here has a green run, with 1 when one
is red or has none, and with 2 when the question cannot be answered. --answered
ends with 3 where all that lacks is an answer of this version, and another
version's was green: that is no fault of who made the commits.
"""

import argparse
import collections
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "tools" / "git-hooks")]

import gate_table  # noqa: E402
import test_groups  # noqa: E402  (found by the line above)

# More test files than this that name one file say nothing about which of them a
# change of it concerns: the file is a common ground, as the corpus's registry.
MANY = 12

# Which features the lint of the workspace turns on, for the gate and for all.
FEATURES = "scripts/lib/workspace_features.sh"

# How cargo is told to end red for a warning, in the one form that lets a run
# name every lint (scripts/lib/rust_warnings.sh).
DENY = 'build.warnings="deny"'

# The gate that lints the workspace, and so holds the one command that does.
LINTS = "scripts/gates/clippy.sh"

# The gate that compiles every target of the workspace for a landing. The lint of
# the workspace asks for the same targets, and so for what rustc warns of in
# them. What it cannot say is some of what cargo itself warns of only where fewer
# targets are asked for (docs/adr/0196, "What the one lint cannot say").
COMPILES = "scripts/gates/workspace-compiles.sh"

# What compiles the generator, and so names the files it is made of.
GENERATOR = "cargo build -p sce-build --features cli --bin sce-codegen"
WHOLE_SUITE = "the whole suite judges generated text; hosted CI runs it after the landing"

# Where answers are left, and for how long: long enough to count what each reason
# found over many commits.
LEFT = "sce-owed-checks"
LEFT_FOR = 90 * 24 * 3600

# The files whose text decides an answer, beside the tree it is of.
DECIDES = ("scripts/lib/owed_checks.py", "scripts/lib/test_groups.py",
           "tools/git-hooks/trigger_globs.py")

# The words of a test file that asks which files the repository holds
# (sce-repository-tests/src/repository.rs, and git's own).
READS_THE_TREE = re.compile(
    r"\b(?:paths_git_tracks|paths_git_holds|files_git_tracks|files_with_extension|ls-files)\b")

# One check: "lint", "test" or "compile" (a command of the gate COMPILES, which is
# its target, and no package), its package, the target ("lib", "bin x",
# "test x"; none for a lint), the features it needs (of a lint, those a run of the
# workspace turns on for the package beside its defaults), the filter that takes its
# tests ("" for all of the target), the file that holds the tests, and the changed
# file that has it owed.
Check = collections.namedtuple("Check", "kind package target features filter path cause")

# Why a check is owed, what is nearest to the change first: a check that is owed
# for several reasons counts for the first.
REASONS = ("a package that changed", "a module that changed", "a test file that changed",
           "a module that test files share", "a file that a test names")

# The reasons that never found a red run while they cost some, by the measurement
# of docs/adr/0196 (the amendment of 2026-12-28 on what a line of commits owes):
# a check that is owed for one of them alone is named and refuses nothing.
UNPAID = ("a module that test files share",)

# One module of a target: its path in the crate ("" for the root), whether only
# a test build compiles it, and the features it stands behind.
Module = collections.namedtuple("Module", "name test_only features")


class CannotAnswer(Exception):
    """Why the question has no answer here."""


def git(root, *words):
    run = subprocess.run(["git", "-C", str(root), *words], capture_output=True)
    if run.returncode != 0:
        raise CannotAnswer(f"git {' '.join(words)}: {run.stderr.decode(errors='replace').strip()}")
    return run.stdout


def names_of(listing):
    return [os.fsdecode(name) for name in listing.split(b"\0") if name]


def read(path):
    try:
        return Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return ""


# ── Rust, as far as the question needs it ───────────────────────────────────

_TOKEN = re.compile(
    r'//[^\n]*|/\*.*?\*/'
    r'|\bb?r(?P<hashes>#*)"(?P<raw>.*?)"(?P=hashes)'
    r'|"(?P<plain>(?:[^"\\]|\\.)*)"'
    r"|'(?:[^'\\]|\\.)'", re.S)

_MODULE = re.compile(
    r"^(?P<indent>[ \t]*)(?:pub(?:\([^)\n]*\))? )?mod (?P<name>\w+) ?(?P<ends>[;{])", re.M)

_TEST_ONLY = re.compile(r"#\[cfg\((?:all\([^\]]*\b)?test\b")
_FEATURE = re.compile(r'\bfeature\s*=\s*"([^"]+)"')


def strings_of(text):
    """[(offset, value)] of the string literals of a Rust source; what a comment
    says is none."""
    out = []
    for found in _TOKEN.finditer(text):
        value = found["raw"] if found["raw"] is not None else found["plain"]
        if value is not None:
            out.append((found.start(), value))
    return out


def modules_declared(text):
    """[(name, attributes, whether it is a file, whether it stands at the left
    margin, offset)] of the modules a source declares, as rustfmt writes them."""
    out = []
    for m in _MODULE.finditer(text):
        # The lines of attributes that end where the declaration begins.
        first = m.start()
        while True:
            before = text.rfind("\n", 0, first - 1) + 1 if first else 0
            if before == first or not text[before:first].lstrip().startswith("#["):
                break
            first = before
        out.append((m["name"], text[first:m.start()], m["ends"] == ";", not m["indent"], first))
    return out


def modules_of(root):
    """{path of a source: Module} of the target whose root is "root", by the
    modules the sources declare as files."""
    out = {}
    rest = [(os.path.normpath(root), Module("", False, ()))]
    while rest:
        path, module = rest.pop()
        if path in out or not os.path.isfile(path):
            continue
        out[path] = module
        here, base = os.path.split(path)
        # The root, a mod.rs and a file named by an attribute have their
        # modules beside them, any other file in a directory of its name.
        owns = (not module.name or base == "mod.rs"
                or base != module.name.rsplit("::", 1)[-1] + ".rs")
        below = here if owns else os.path.join(here, base[:-len(".rs")])
        for name, attributes, is_file, at_margin, _ in modules_declared(read(path)):
            if not is_file or not at_margin:
                continue
            inner = Module(f"{module.name}::{name}" if module.name else name,
                           module.test_only or bool(_TEST_ONLY.search(attributes)),
                           tuple(sorted({*module.features, *_FEATURE.findall(attributes)})))
            named = re.search(r'#\[path\s*=\s*"([^"]+)"\]', attributes)
            places = ([os.path.join(here, named[1])] if named else
                      [os.path.join(below, f"{name}.rs"), os.path.join(below, name, "mod.rs")])
            rest += [(os.path.normpath(p), inner) for p in places if os.path.isfile(p)]
    return out


def test_filters(module, text):
    """[(filter, features)] that take the unit tests of the source "text" of
    "module", none where it has none. A source that is compiled for tests alone
    is all of it tests; of another, the modules it declares for tests, or the
    whole module where its tests stand in no such one."""
    prefix = f"{module.name}::" if module.name else ""
    if module.test_only:
        return [(prefix, module.features)]
    out = [(f"{prefix}{name}::", tuple(sorted({*module.features, *_FEATURE.findall(attributes)})))
           for name, attributes, _, at_margin, _ in modules_declared(text)
           if at_margin and _TEST_ONLY.search(attributes)]
    if not out and re.search(r"^\s*#\[test\]", text, re.M):
        out = [(prefix, module.features)]
    return out


# A test as a source declares one, and the macros that write some. One that is
# missed only widens what is owed.
_A_TEST = re.compile(r"^\s*(?:#\[(?:\w+::)*(?:test|rstest|test_case)\b|(?:proptest|quickcheck)!)",
                     re.M)

# Above a test that judges what an action of bx.toml derives from its inputs
# (bx.toml, "[land] derive"): where a line changed an input, the test cannot pass
# before the action has run, which the landing queue does on the candidate it
# judges and a branch may not. Its failure is named and refuses nothing.
_AFTER_DERIVATION = re.compile(
    r"^\s*// judged-after-derivation: ([\w-]+)\s*\n(?:\s*(?://.*|#\[.*\])\n)*\s*fn (\w+)", re.M)


def holds_a_test(modules, text_of, chosen):
    """Whether the filter "chosen" takes a test of the target whose sources are
    "modules", "text_of" giving the text of one."""
    for path, module in modules.items():
        prefix = f"{module.name}::" if module.name else ""
        if prefix.startswith(chosen):
            if _A_TEST.search(text_of(path)):
                return True
        elif chosen.startswith(prefix):
            # A module the source declares in its own text.
            name, text = chosen[len(prefix):].split("::")[0], text_of(path)
            for declared, _, is_file, _, at in modules_declared(text):
                if declared == name and not is_file:
                    end = text.find("\n}", at)
                    if _A_TEST.search(text[at:end if end >= 0 else len(text)]):
                        return True
    return False


def widened(tree, checks):
    """"checks" with each filter that takes no test made the whole of its
    target's unit tests: what a module without tests of its own changes is told
    by the tests of those that use it, and no text says which those are. A target
    that has no test at all owes none; the lint compiles it."""
    targets = {(package, target): modules for package, target, modules in tree.modules()}
    out = []
    for check in checks:
        modules = targets.get((check.package, check.target)) if check.kind == "test" else None
        if modules is None or holds_a_test(modules, tree.text, check.filter):
            out.append(check)
        elif holds_a_test(modules, tree.text, ""):
            out.append(check._replace(filter=""))
    return out


def judged_after_derivation(tree, changed, actions, matches):
    """{name} of the tests that judge what an action derives from a file of
    "changed": "actions" are those of bx.toml, "matches" says whether a path is
    one a glob names."""
    out = set()
    for _, _, modules in tree.modules():
        for path in modules:
            for action, name in _AFTER_DERIVATION.findall(tree.text(path)):
                inputs = actions.get(action, {}).get("inputs", ())
                if any(matches(glob, p) for glob in inputs for p in changed):
                    out.add(name)
    return out


# ── What is owed ────────────────────────────────────────────────────────────


class Tree:
    """The checkout: its packages as cargo names them and its tracked files."""

    def __init__(self, root, metadata, tracked):
        self.root = os.path.normpath(root)
        self.tracked = tracked
        self.packages = {p["name"]: p for p in metadata["packages"]}
        said = re.search(r"^SCE_WORKSPACE_FEATURES=(\S+)$", self.text(FEATURES), re.M)
        self.linted_with = said[1].split(",") if said else []
        self.homes = {self.relative(os.path.dirname(p["manifest_path"])): p["name"]
                      for p in metadata["packages"]}
        known = test_groups.packages(metadata)
        self.test_files = [(package, target, tuple(f for f in features.split(",") if f), name,
                            self.relative(path))
                           for package, target, features, name, path in
                           test_groups.every_file(known)]
        # The targets that compile several test files, by the root that names them.
        self.groups = {self.relative(root): (package, target)
                       for package, (targets, _) in known.items()
                       for target, (root, _) in targets.items() if test_groups.members(root)}
        self.grouped = set(self.groups.values())
        self.bases = collections.Counter(os.path.basename(p) for p in tracked)
        self.stems = collections.Counter(os.path.basename(p).split(".", 1)[0] for p in tracked)
        self._modules = {}
        self._literals = {}
        # The tests that cannot pass before an action has derived what they read.
        self.after_derivation = set()

    def relative(self, path):
        return os.path.relpath(path, self.root)

    def text(self, path):
        return read(os.path.join(self.root, path))

    def literals(self, path):
        """{word of a path: [(offset, the word before it)] of the literals of the
        source "path" that hold it}. A literal that holds a blank is prose and names no file it
        opens; any other is cut where no file name goes on."""
        if path not in self._literals:
            found = collections.defaultdict(list)
            for at, value in strings_of(self.text(path)):
                if re.search(r"\s", value):
                    continue
                words = re.split(r"[^\w.-]+", value)
                for before, word in set(zip([""] + words, words)):
                    found[word].append((at, before))
            self._literals[path] = found
        return self._literals[path]

    def lint_features(self, package):
        """The features of "package" that the lint of the workspace has to name:
        its own, and the ones that every member with such a feature takes."""
        declared = self.packages[package].get("features", {})
        return tuple(f for f in self.linted_with
                     if (f.split("/")[0] == package if "/" in f else f in declared))

    def package_of(self, path):
        """The package in whose directory "path" is, the innermost."""
        here = os.path.dirname(path)
        while True:
            if (here or ".") in self.homes:
                return self.homes[here or "."]
            if not here:
                return None
            here = os.path.dirname(here)

    def modules(self):
        """[(package, target, {path: Module})] of each library and program whose
        unit tests cargo runs."""
        if not self._modules:
            for package, described in self.packages.items():
                for target in described["targets"]:
                    if not target.get("test", True):
                        continue
                    if "bin" in target["kind"]:
                        name = f"bin {target['name']}"
                    elif {"lib", "rlib", "proc-macro", "cdylib", "staticlib"} & set(target["kind"]):
                        name = "lib"
                    else:
                        continue
                    self._modules[package, name] = {
                        self.relative(p): m for p, m in modules_of(target["src_path"]).items()}
        return [(package, name, found) for (package, name), found in self._modules.items()]


# A test file that is compiled under a feature as a whole holds no test without
# it, so the run that answers it turns the feature on.
_FILE_FEATURE = re.compile(r'^#!\[cfg\(feature\s*=\s*"([^"]+)"\)\]', re.M)


def test_file_check(tree, row, cause):
    package, target, features, name, path = row
    features = tuple(dict.fromkeys((*features, *_FILE_FEATURE.findall(tree.text(path)))))
    return Check("test", package, f"test {target}", features,
                 f"{name}::" if (package, target) in tree.grouped else "", path, cause)


def names(tree, reader, path, start=0):
    """Whether the literals of "reader" from "start" on name the file "path": by
    its base name, or a fixture by its stem alone, where no other file has that. A
    base name that several files have counts where its directory stands before it,
    or where nothing does and another literal holds the directory, with the one
    above it where there is one: "tests" alone is the directory of many."""
    base, home = os.path.basename(path), os.path.basename(os.path.dirname(path))
    above = os.path.basename(os.path.dirname(os.path.dirname(path)))
    literals = tree.literals(reader)

    def before(word):
        return {previous for at, previous in literals.get(word, ()) if at >= start}

    if found := before(base):
        return (tree.bases[base] < 2 or home in found
                or bool(found & {"", ".", ".."})
                and (above in before(home) if above else bool(before(home))))
    stem = base.split(".", 1)[0]
    return (tree.stems[stem] < 2 and "/tests/" in f"/{path}" and "_" in stem
            and bool(before(stem)))


def owed(tree, changed, before=lambda path: ""):
    """([Check], [(path, how many test files name it)]) of the commits that
    change the files "changed", "before" being the text one had."""
    checks, common = [], []
    for path in changed:
        if not (path.endswith(".rs") or os.path.basename(path) == "Cargo.toml"):
            continue
        # A manifest or a source that is gone changed its package too.
        package = tree.package_of(path)
        if package:
            checks.append(Check("lint", package, None, tree.lint_features(package), "", path, path))
    here = [p for p in changed if os.path.isfile(os.path.join(tree.root, p))]
    by_path = {row[4]: row for row in tree.test_files}
    for path in here:
        if path in by_path:
            checks.append(test_file_check(tree, by_path[path], path))
            continue
        if path in tree.groups:
            # A test file it takes in is one of another program than before, with
            # the features and the neighbours of that one.
            had = {name for _, name in test_groups.MEMBER.findall(before(path))}
            checks += [test_file_check(tree, row, row[4]) for row in tree.test_files
                       if row[:2] == tree.groups[path] and row[3] not in had]
            continue
        readers = []
        if path.endswith(".rs"):
            compiled = False
            for package, target, modules in tree.modules():
                if path in modules:
                    compiled = True
                    for chosen, features in test_filters(modules[path], tree.text(path)):
                        checks.append(
                            Check("test", package, target, features, chosen, path, path))
            if not compiled and "/tests/" in f"/{path}":
                stem = os.path.basename(path)[:-len(".rs")]
                if stem == "mod":
                    stem = os.path.basename(os.path.dirname(path))
                used = re.compile(rf"\bmod {stem};|\b{stem}::")
                home = tree.package_of(path)
                readers = [test_file_check(tree, row, path) for row in tree.test_files
                           if row[0] == home and used.search(tree.text(row[4]))]
        else:
            readers = [test_file_check(tree, row, path) for row in tree.test_files
                       if names(tree, row[4], path)]
            for package, target, modules in tree.modules():
                for source, module in modules.items():
                    if not names(tree, source, path):
                        continue
                    text = tree.text(source)
                    # What a build that is no test names is compiled into the
                    # crate, and which of its tests that concerns is in no text.
                    start = 0 if module.test_only else next(
                        (at for _, attributes, _, _, at in modules_declared(text)
                         if _TEST_ONLY.search(attributes)), None)
                    if start is not None and names(tree, source, path, start):
                        readers += [Check("test", package, target, features, chosen, source, path)
                                    for chosen, features in test_filters(module, text)]
        if len(readers) > MANY:
            common.append((path, len(readers)))
        else:
            checks += readers
    seen, out = set(), []
    for check in sorted(widened(tree, checks), key=lambda c: (c.kind, c.package, c.target or "", c.filter,
                                               REASONS.index(reason(c)))):
        if check[:5] not in seen:
            seen.add(check[:5])
            out.append(check)
    # A filter that another one of the same program takes already asks nothing.
    return [c for c in out if not any(
        o is not c and o[:4] == c[:4] and o.filter != c.filter and o.filter in c.filter
        for o in out)], common


def reason(check):
    """Which of REASONS has "check" owed."""
    if check.kind != "test":
        return REASONS[0]
    if check.cause == check.path:
        return REASONS[2 if check.target.startswith("test ") else 1]
    return REASONS[3 if check.cause.endswith(".rs") else 4]


def together(check):
    """What checks have alike that one command runs: a wait for a machine costs
    more than a program more, so the test programs of a package go together, those
    a filter cuts apart from those that run whole."""
    program = check.target if not (check.target or "").startswith("test ") else (
        "test files in groups" if check.filter else "test files alone")
    return check.kind, check.package, program


def gate_commands(tree, gate, kind):
    """The words after "cargo <kind>" of each such command of the script "gate",
    with the features of the workspace for the variable that holds them."""
    import trigger_globs
    found = [c["args"].replace('"$SCE_WORKSPACE_FEATURES"', ",".join(tree.linted_with)).split()
             for c in trigger_globs._CARGO_COMMAND.finditer(trigger_globs.shell_code(tree.text(gate)))
             if c["kind"] == kind]
    if not found:
        raise CannotAnswer(f"{gate} holds no cargo {kind} that is read here")
    return found


def workspace_lint(tree):
    """The one lint of every package, as its gate runs it."""
    words = gate_commands(tree, LINTS, "clippy")[0]
    return f"cargo clippy --config '{DENY}' {' '.join(words)}"


def compiles_beside_the_lint(tree, cause):
    """The commands of the gate COMPILES that the one lint of the workspace does
    not answer: that refuse a warning, and ask for fewer than all targets."""
    out = []
    for words in gate_commands(tree, COMPILES, "check"):
        if any("build.warnings=" in word for word in words) or "--all-targets" in words:
            continue
        line = f"cargo check --config '{DENY}' {' '.join(words)}"
        if asked_by(line) is None:
            raise CannotAnswer(f"{COMPILES} holds a command that is not understood: {line}")
        out.append(Check("compile", None, line, (), "", COMPILES, cause))
    return out


def command(checks):
    """The one command that runs "checks", which go together."""
    kind, package = checks[0][:2]
    if kind == "compile":
        return checks[0].target
    if kind == "lint":
        return (f"cargo clippy --config '{DENY}' --keep-going -p {package} --all-targets "
                "--all-features -- --cap-lints warn")
    words = ["cargo test -p", package]
    features = sorted({f for c in checks for f in c.features})
    if features:
        words += ["--features", ",".join(features)]
    words += ["--no-fail-fast"] + [f"--{t}" for t in sorted({c.target for c in checks})]
    chosen = sorted({c.filter for c in checks})
    if "" not in chosen:
        words += ["--"] + chosen
    return " ".join(words)


# ── What a run says ─────────────────────────────────────────────────────────

# The options of a cargo command that change nothing of what a check asks, by
# whether a value follows; one that is in neither is not understood, and a run
# whose command is not understood answers nothing.
PLAIN = {"--no-fail-fast", "--keep-going", "--locked", "--offline", "--frozen", "-v", "-q",
         "--verbose", "--quiet", "--lib", "--bins", "--tests", "--examples", "--all-targets",
         "--all-features", "--workspace", "--all"}
VALUED = {"-p", "--package", "--features", "-F", "--test", "--bin", "-j", "--jobs", "--config",
          "--color"}

Asked = collections.namedtuple("Asked", "kind packages features flags targets filters denied")


def asked_by(line):
    """What the command "line" asks, or none where it is no cargo test, clippy
    or check this file understands."""
    try:
        words = shlex.split(line)
    except ValueError:
        return None
    kind = {"test": "test", "clippy": "lint", "check": "compile"}.get("".join(words[1:2]))
    if words[:1] != ["cargo"] or kind is None:
        return None
    cut = words.index("--") if "--" in words else len(words)
    options, tail = words[2:cut], words[cut + 1:]
    values, flags, filters = collections.defaultdict(list), set(), []
    i = 0
    while i < len(options):
        word, equals, value = options[i].partition("=")
        if word in VALUED and word.startswith("--") and equals:
            values[word].append(value)
        elif options[i] in VALUED and i + 1 < len(options):
            i += 1
            values[options[i - 1]].append(options[i])
        elif options[i] in PLAIN:
            flags.add(options[i])
        elif options[i].startswith("-") or kind != "test":
            return None
        else:
            filters.append(options[i])
        i += 1
    if kind != "test":
        denied = DENY in values["--config"] or "-D warnings" in " ".join(tail)
    else:
        denied = False
        if any(w.startswith("-") and w != "--nocapture" and not w.startswith("--test-threads=")
               for w in tail):
            return None
        filters += [w for w in tail if not w.startswith("-")]
    features = {f for v in values["--features"] + values["-F"] for f in re.split(r"[,\s]+", v) if f}
    targets = {f"test {v}" for v in values["--test"]} | {f"bin {v}" for v in values["--bin"]}
    if "--lib" in flags:
        targets.add("lib")
    everything = bool(flags & {"--workspace", "--all"})
    packages = None if everything else set(values["-p"] + values["--package"])
    if packages == set():
        return None
    return Asked(kind, packages, features, flags, targets, filters, denied)


def asks_for(asked, check):
    """Whether a run of "asked" runs all of "check"."""
    if asked is None or asked.kind != check.kind:
        return False
    if check.kind == "compile":
        # Which targets are asked for is the question, so more of them is another.
        wanted = asked_by(check.target)
        return (asked.denied and asked[1:3] == wanted[1:3] and asked.targets == wanted.targets
                and not (asked.flags ^ wanted.flags) - {"--keep-going"})
    if asked.packages is not None and check.package not in asked.packages:
        return False
    if check.kind == "lint":
        return asked.denied and "--all-targets" in asked.flags and (
            "--all-features" in asked.flags
            or asked.packages is None and set(check.features) <= asked.features)
    if not ("--all-features" in asked.flags or set(check.features) <= asked.features):
        return False
    if asked.targets or asked.flags & {"--bins", "--tests"}:
        if check.target not in asked.targets and not (
                "--bins" in asked.flags and check.target.startswith("bin ")):
            return False
    return not asked.filters or any(f in check.filter for f in asked.filters)


_RUNNING = re.compile(r"^\s*Running (?:unittests )?(\S+) \((?:.*/)?([\w-]+)-[0-9a-f]{16}\)")
_TEST = re.compile(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED)\b")
# A test that writes while it runs puts its verdict on a later line, which may
# be any line it writes. The name is kept and the program's own summary says it.
_STARTED = re.compile(r"^test (\S+)(?: - should panic)? \.\.\. (?!ignored\b)")
_UNCOMPILED = re.compile(r"could not compile `([^`]+)`")
_WARNED = re.compile(r"^warning: `([^`]+)` \(.*\) generated \d+ warning")


class Run:
    """One log bx kept."""

    def __init__(self, path):
        self.path = str(path)
        self.line, self.job, self.head, self.exit, self.cpu = "", "", "", None, None
        try:
            with open(path, encoding="utf-8", errors="replace") as log:
                for _ in range(40):
                    line = log.readline()
                    if line.startswith("# cmd: "):
                        self.line = line[len("# cmd: "):].strip()
                    elif line.startswith("# job: "):
                        self.job = line[len("# job: "):].strip()
        except OSError:
            pass
        self.asked = asked_by(self.line)
        self._read = False

    def finish(self):
        """What the run said, read once and only of a run whose command counts."""
        if self._read:
            return self
        self._read = True
        self.programs, self.failed_to_compile, self.warned = [], set(), set()
        program, started = None, set()
        try:
            text = Path(self.path).read_text(encoding="utf-8", errors="replace")
        except OSError:
            # Its checkout went while this ran, and what it said with it.
            text = ""
        for line in text.splitlines():
            if found := re.match(r"bx: trees agree: HEAD ([0-9a-f]{8,40}), working state identical",
                                 line):
                self.head = found[1]
            elif found := re.match(r"bx: exit=(\d+) in ", line):
                self.exit = int(found[1])
            elif found := re.match(r"BX_REMOTE_ENVELOPE_STATS .*\bcpu_usec=(\d+)", line):
                self.cpu = int(found[1]) / 1e6
            elif found := _RUNNING.match(line):
                program = {"path": found[1], "name": found[2], "tests": {}, "ended": False}
                self.programs.append(program)
                started = set()
            elif program and (found := _TEST.match(line)):
                program["tests"][found[1]] = found[2]
            elif program and (found := _STARTED.match(line)):
                started.add(found[1])
            elif program and line.startswith("test result: "):
                program["ended"] = True
                # No test of a summary that is ok failed, wherever its line ended.
                if line.startswith("test result: ok."):
                    for test in started:
                        program["tests"].setdefault(test, "ok")
            elif found := _UNCOMPILED.search(line):
                self.failed_to_compile.add(found[1])
            elif found := _WARNED.match(line):
                self.warned.add(found[1])
        return self

    def says(self, tree, check):
        """"green", "red" or none: what the run, which asks for "check" and ran
        on its content, says of it."""
        self.finish()
        if self.exit is None:
            return None
        if check.kind == "compile":
            # 101 is cargo's own end; a run that was stopped has another.
            return {0: "green", 101: "red"}.get(self.exit)
        if check.kind == "lint":
            if check.package in self.failed_to_compile | self.warned and self.exit != 0:
                return "red"
            return "green" if self.exit == 0 else None
        described = tree.packages[check.package]
        for target in described["targets"]:
            kind = f"{target['kind'][0]} {target['name']}"
            if check.target == (kind if target["kind"][0] in ("bin", "test") else "lib"):
                source = os.path.relpath(target["src_path"],
                                         os.path.dirname(described["manifest_path"]))
                name = target["name"].replace("-", "_")
                break
        else:
            return None
        for program in self.programs:
            if (program["path"], program["name"].replace("-", "_")) != (source, name):
                continue
            said = {test: v for test, v in program["tests"].items() if check.filter in test}
            failed = [test for test, v in said.items() if v == "FAILED"]
            if any(test.rsplit("::", 1)[-1] not in tree.after_derivation for test in failed):
                return "red"
            if not (said and program["ended"]):
                return None
            return "deferred" if failed else "green"
        return "red" if check.package in self.failed_to_compile and self.exit != 0 else None


def call_state(root, commit):
    """The digest bx gives the content of a clean checkout of "commit": of each
    tracked file its mode, its object and its path, and the commit."""
    content = hashlib.sha256()
    entries = [e for e in git(root, "ls-tree", "-r", "-z", "--full-tree", commit).split(b"\0") if e]
    for entry in sorted(entries, key=lambda e: e.split(b"\t", 1)[1]):
        said, path = entry.split(b"\t", 1)
        mode, _, name = said.split(b" ")
        content.update(mode + b" " + name + b" 0\t" + path + b"\0")
    return hashlib.sha256(b"bx-call-state-1\0" + content.hexdigest().encode() + b"\0"
                          + commit.encode()).hexdigest()


def state_bx_gave(log):
    """The digest of the content bx was given for the run whose log is "log"."""
    run = subprocess.run(["bx", "--jobs", str(log), "--json"], capture_output=True, text=True)
    for line in run.stdout.splitlines():
        try:
            job = json.loads(line)
        except ValueError:
            continue
        if isinstance(job, dict) and job.get("tree"):
            return job["tree"]
    return None


def commands_read(root, line):
    """What a cargo command reads of the tracked files, as a function of a path,
    or none where it cannot be read."""
    import trigger_globs
    patterns = trigger_globs.cargo_command_reads_in(Path(root), line + "\n")
    if patterns is None:
        return None
    return lambda path: any(trigger_globs.pattern_gives(p, path) for p in patterns)


class Records:
    """The runs bx kept of this repository, and which check each answers."""

    def __init__(self, tree, head, runs, state=state_bx_gave, reads=commands_read):
        self.tree, self.head, self.state, self.reads = tree, head, state, reads
        self.runs = sorted((r for r in runs if r.asked), reverse=True,
                           key=lambda r: os.path.basename(r.path))
        self._clean, self._changed, self._reads = {}, {}, {}

    def commit_of(self, run):
        """The commit the run judged and nothing beside it, or none."""
        if run.path not in self._clean:
            commit = None
            if run.finish().head:
                try:
                    commit = git(self.tree.root, "rev-parse", "--verify", "--quiet",
                                 run.head + "^{commit}").decode().strip()
                    if self.state(run.path) != call_state(self.tree.root, commit):
                        commit = None
                except CannotAnswer:
                    commit = None
            self._clean[run.path] = commit
        return self._clean[run.path]

    def moved(self, commit, check):
        """The first file that changed since "commit" and that "check" reads, ""
        where there is none."""
        if commit not in self._changed:
            self._changed[commit] = names_of(git(
                self.tree.root, "diff", "--name-only", "--no-renames", "-z", commit, self.head))
        changed = self._changed[commit]
        if not changed:
            return ""
        if check.kind == "test":
            if READS_THE_TREE.search(self.tree.text(check.path)):
                return changed[0]
            # What it names it may open, which is why such a change has it owed.
            named = next((p for p in changed if names(self.tree, check.path, p)), None)
            if named:
                return named
        line = command([check]).split(" -- ")[0]
        if line not in self._reads:
            self._reads[line] = self.reads(self.tree.root, line)
        reads = self._reads[line]
        if reads is None:
            return changed[0]
        # The other files of a group are compiled beside the one asked for.
        beside = {row[4] for row in self.tree.test_files
                  if check.target == f"test {row[1]}" and row[0] == check.package
                  and row[4] != check.path}
        return next((p for p in changed if p not in beside and reads(p)), "")

    def answer(self, check):
        """(what is said, the run, the commit) of the newest run that answers
        "check"; none thrice where no run does."""
        for run in self.runs:
            if not asks_for(run.asked, check):
                continue
            said = run.says(self.tree, check)
            if said is None:
                continue
            commit = self.commit_of(run)
            if commit and not self.moved(commit, check):
                return said, run, commit
        return None, None, None

    def cost(self, check):
        """The processor seconds a run of the same program takes, by the newest
        five that asked for it: the middle one of its shares, a run of several
        programs counting for each alike."""
        took = []
        for run in self.runs:
            asked = run.asked
            if (len(took) < 5 and asked.kind == check.kind
                    and asked.packages == {check.package}
                    and (check.kind == "lint" or check.target in asked.targets)
                    and run.finish().exit in (0, 101) and run.cpu is not None):
                took.append(run.cpu / max(1, len(asked.targets)))
        return sorted(took)[len(took) // 2] if took else None


def logs_of(root):
    """The logs bx kept in each checkout of the repository."""
    out = []
    for line in git(root, "worktree", "list", "--porcelain").decode().splitlines():
        if line.startswith("worktree "):
            out += sorted(Path(line[len("worktree "):], "target", "bx-logs").glob("*.log"))
    return out


def seconds(cpu):
    return "      ?" if cpu is None else f"{cpu:6.0f}s"


def report(checks, records, stack=False):
    """(the lines that say what is owed, whether every check that is owed here is
    green): of a branch the tests, of a stack the lints and what they leave out."""
    rows = collections.OrderedDict()
    elsewhere, unasked = collections.defaultdict(list), []
    for check in checks:
        said, run, commit = records.answer(check)
        if said != "red" and (check.kind == "test") == stack:
            elsewhere[said or "none"].append(check)
            continue
        if said is None and reason(check) in UNPAID:
            unasked.append(check)
            continue
        key = together(check), said or "none", run.path if run else "", commit
        rows.setdefault(key, []).append(check)
    out, green, total = [], True, 0.0
    for (_, said, path, commit), group in rows.items():
        green = green and said in ("green", "deferred")
        run = next((r for r in records.runs if r.path == path), None)
        shares = {c.target: records.cost(c) for c in group}.values()
        cpu = run.cpu if run else None if None in shares else sum(shares)
        if said not in ("green", "deferred"):
            total += cpu or 0
        asks = (f"the lint of {group[0].package}" if group[0].kind == "lint" and said == "none"
                else command(group))
        out.append(f"{said:5} {seconds(cpu)}  {asks}")
        causes = sorted({c.cause for c in group})
        more = f" and {len(causes) - 3} more" if len(causes) > 3 else ""
        out.append(f"{'':15}for {', '.join(causes[:3])}{more}")
        if said == "deferred":
            out.append(f"{'':15}red only in tests that read what an action of bx.toml derives: "
                       "hosted CI judges them on the derived tree")
        if run:
            same = "this commit" if commit == records.head else \
                f"{commit[:12]}, and nothing it reads changed since"
            out.append(f"{'':15}{run.job or os.path.basename(path)} on {same}: {path}")
    if not green:
        out.append(f"owed: {total:.0f} processor seconds, by the runs of the programs they ask")
    if any(key[0][0] == "lint" and key[1] != "green" for key in rows):
        out.append(f"one run answers every lint: {workspace_lint(records.tree)}")
    if unasked:
        users = sorted({os.path.basename(c.path)[:-len(".rs")] for c in unasked})
        out.append(f"not refused for want of a run, {len(users)} that use a shared module: "
                   f"{', '.join(users)}")
    if elsewhere and stack:
        out.append(f"tests, owed by each branch: {len(elsewhere['green'])} have a green run "
                   f"for the joined content, {len(elsewhere['none'])} have none")
    elif elsewhere:
        linted = sorted({c.package for some in elsewhere.values() for c in some})
        out.append(f"the lint of the stack reads: {', '.join(linted)}")
    return out, green


def gates_of(root, changed):
    """The gates the change reaches: (the landing queue's, hosted CI's)."""
    import gate_registry
    chosen, _ = gate_registry.select(Path(root), changed)
    reached, _ = gate_registry.triggered(Path(root), changed)
    return chosen, sorted(reached - set(chosen))


def makes_the_generator(root, changed, reads=commands_read):
    """Whether one of the files "changed" is one the generator is made of; so too
    where that cannot be read."""
    is_read = reads(root, GENERATOR) if changed else (lambda path: False)
    return is_read is None or any(is_read(path) for path in changed)


# ── The answer that is left ─────────────────────────────────────────────────


def deciding():
    """The digest of the program that decides, by the files of this copy of it."""
    digest = hashlib.sha256()
    for name in DECIDES:
        digest.update((HERE.parents[1] / name).read_bytes() + b"\0")
    return digest.hexdigest()[:16]


def left_in(root):
    return Path(git(root, "rev-parse", "--path-format=absolute",
                    "--git-common-dir").decode().strip(), LEFT)


def leave(root, base, head, stack, lines, green, said, now=None):
    """Leave the answer for <base>..<head>: written whole under its name. "said"
    is [(reason, what a run said)] of the checks. One that is past its time goes."""
    home = left_in(root)
    home.mkdir(exist_ok=True)
    now = time.time() if now is None else now
    for old in home.iterdir():
        if now - old.stat().st_mtime > LEFT_FOR:
            old.unlink(missing_ok=True)
    found = collections.defaultdict(collections.Counter)
    for reason_of_it, answer in said:
        found[reason_of_it][answer] += 1
    scope = "stack" if stack else "branch"
    path = home / f"{head}.{scope}.{deciding()}.json"
    aside = home / f".{path.name}.{os.getpid()}"
    aside.write_text(json.dumps({
        "head": head, "base": base, "asked": scope, "green": green, "lines": lines,
        "commits": git(root, "rev-list", f"{base}..{head}").decode().split(),
        "found": found}, indent=1), encoding="utf-8")
    aside.replace(path)
    return path


def checkout_of(root, head):
    """A checkout that stands at "head", or None."""
    at = None
    for line in git(root, "worktree", "list", "--porcelain").decode().splitlines():
        if line.startswith("worktree "):
            at = line.split(" ", 1)[1]
        elif line == f"HEAD {head}":
            return at
    return None


def answered(root, asked, stack=False):
    """(the lines that say of each commit of "asked" what was left for it, and 0
    where each has a green answer, 3 where the ones that lack one have it of
    another version of this program, 1 else)."""
    commits = []
    for one in asked:
        # As git cherry-pick takes them: a range, or a commit by itself.
        walk = [] if ".." in one or one.startswith("^") else ["--no-walk"]
        commits += git(root, "rev-list", *walk, one).decode().split()
    answers = []
    home = left_in(root)
    scope = "stack" if stack else "branch"
    for path in home.glob(f"*.{scope}.*.json") if home.is_dir() else ():
        try:
            answers.append((path.stat().st_mtime, path.name,
                            json.loads(path.read_text(encoding="utf-8"))))
        except (OSError, ValueError):
            continue
    answers.sort(key=lambda of_it: of_it[:2])
    this = f".{deciding()}.json"
    ask = f"python3 {shlex.quote(str(HERE.parents[1] / DECIDES[0]))}"
    how = " --stack" if stack else ""
    out, ends, whole = [], set() if commits else {1}, False
    for commit in commits:
        of_it = [a for _, name, a in answers if commit in a["commits"] and name.endswith(this)]
        others = [a for _, name, a in answers
                  if commit in a["commits"] and not name.endswith(this) and a["green"]]
        good = next((a for a in of_it if a["green"]), None)
        if good:
            out.append(f"{commit[:12]} green, asked for {good['base'][:12]}..{good['head'][:12]}")
            whole = whole or WHOLE_SUITE in good["lines"]
            continue
        if of_it:
            ends.add(1)
            last = of_it[-1]
            out.append(f"{commit[:12]} not green, asked for "
                       f"{last['base'][:12]}..{last['head'][:12]}:")
            out += [f"  {line}" for line in last["lines"]
                    if line.startswith(("red ", "none ", "owed: "))]
        elif others:
            ends.add(3)
            last = others[-1]
            at = checkout_of(root, last["head"])
            out.append(f"{commit[:12]} was green by another version of the program, and its "
                       "author did nothing wrong. Ask this version, which starts no run, in "
                       + (at or f"a checkout of {last['head'][:12]}") + ":")
            out.append(f"  {ask} {last['base'][:12]}..{last['head'][:12]}{how}")
        else:
            ends.add(1)
            out.append(f"{commit[:12]} has no answer. In a checkout of the head of its line:")
            out.append(f"  {ask} <base>..<head>{how}")
    return (out + ([WHOLE_SUITE] if whole else []),
            1 if 1 in ends else 3 if ends else 0)


def main(argv):
    if argv == ["--self-test"]:
        return self_test()
    if argv[:1] == ["--answered"]:
        stack = "--stack" in argv
        lines, end = answered(".", [a for a in argv[1:] if a != "--stack"], stack)
        print("\n".join(lines))
        return end
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("range", metavar="<base>..<head>")
    parser.add_argument("--stack", action="store_true",
                        help="the commits are the ones that are submitted: the lints are owed, "
                             "and the tests were each branch's")
    parser.add_argument("--no-gates", action="store_true",
                        help="name no gate of the landing queue and of hosted CI, "
                             "which takes most of the time")
    asked = parser.parse_args(argv)
    base, dots, head = asked.range.partition("..")
    if not (base and dots and head):
        parser.error(f"{asked.range} is no range")
    root = git(".", "rev-parse", "--show-toplevel").decode().strip()
    head = git(root, "rev-parse", "--verify", head + "^{commit}").decode().strip()
    if head != git(root, "rev-parse", "HEAD").decode().strip():
        raise CannotAnswer(f"HEAD is not {head[:12]}: the tree that is read is the checkout's")
    if git(root, "status", "--porcelain").strip():
        raise CannotAnswer("the checkout holds changes that no commit names")
    base = git(root, "merge-base", base, head).decode().strip()
    changed = names_of(git(root, "diff", "--name-only", "--no-renames", "-z", base, head))
    os.chdir(root)
    tree = Tree(root, test_groups.metadata(), names_of(git(root, "ls-files", "-z")))
    declared = tomllib.loads(read("bx.toml")) if os.path.isfile("bx.toml") else {}
    tree.after_derivation = judged_after_derivation(
        tree, changed, declared.get("actions", {}),
        lambda glob, path: gate_table.glob_to_regex(glob).match(path))

    def before(path):
        try:
            return git(root, "show", f"{base}:{path}").decode(errors="replace")
        except CannotAnswer:
            return ""

    checks, common = owed(tree, changed, before)
    if asked.stack and (linted := [c for c in checks if c.kind == "lint"]):
        checks += compiles_beside_the_lint(tree, linted[0].cause)
    records = Records(tree, head, [Run(p) for p in logs_of(root)])
    lines, green = report(checks, records, asked.stack)
    if makes_the_generator(root, changed):
        lines.append(WHOLE_SUITE)
    leave(root, base, head, asked.stack, lines, green,
          [(reason(c), records.answer(c)[0] or "none") for c in checks])
    print(f"{base[:12]}..{head[:12]}: {len(changed)} files changed, {len(checks)} checks owed")
    print("\n".join(lines))
    for path, count in common:
        print(f"hosted CI judges {path}: {count} test files name it")
    if not asked.no_gates:
        queue, hosted = gates_of(root, changed)
        print(f"the landing queue judges: {', '.join(queue) or 'no gate'}")
        print(f"hosted CI judges: {', '.join(hosted) or 'no gate'}")
    return 0 if green else 1


# ── Self-test ───────────────────────────────────────────────────────────────


def self_test():
    with tempfile.TemporaryDirectory() as home:
        root = os.path.realpath(home)

        def put(path, text):
            Path(root, path).parent.mkdir(parents=True, exist_ok=True)
            Path(root, path).write_text(text, encoding="utf-8")

        def commit(said):
            git(root, "add", "-A")
            git(root, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                "-c", "core.hooksPath=/dev/null", "commit", "-q", "--allow-empty", "-m", said)
            return git(root, "rev-parse", "HEAD").decode().strip()

        git(root, "init", "-q")
        put(".gitignore", "logs/\n")
        put("core/Cargo.toml", "")
        put("core/src/lib.rs", 'mod plan;\n#[path = "../../shared/bound.rs"]\nmod bound;\n'
                               '#[cfg(feature = "wide")]\nmod wide;\n')
        put("core/src/plan.rs", '#[cfg(test)]\nmod checks;\n#[cfg(test)]\nmod tests {\n'
                                '    #[test]\n    fn holds() { read("limits_table"); }\n}\n')
        put("core/src/plan/checks.rs", "#[test]\nfn is_checked() {}\n")
        put("core/src/wide.rs", '/// Named nowhere: "queue.txt".\n#[cfg(all(test, '
                                'feature = "more"))]\nmod tests {\n    #[test]\n    fn is() {}\n}\n')
        put("shared/bound.rs", "#[test]\nfn is_bound() {}\n")
        put("core/tests/fixtures/limits_table.json", "{}\n")
        put("tests/groups/queues.rs", '#[path = "../depth.rs"]\nmod depth;\n'
                                      '#[path = "../order.rs"]\nmod order;\n')
        put("tests/depth.rs", '#[path = "common/documents.rs"]\nmod documents;\n'
                              '// Not "a/plain.txt".\n#[test]\nfn is_full() {}\n')
        put("tests/order.rs", '#[test]\nfn is_kept() { open("data/queue.txt"); }\n')
        put("tests/alone.rs", '#[test]\nfn lists() { git("ls-files"); }\n'
                              'const SAID: &str = "see data/plain.txt for more";\n')
        put("tests/common/documents.rs", "pub fn all() {}\n")
        put("data/queue.txt", "")
        put("data/plain.txt", "")
        put("Cargo.toml", "")
        for home_of_it in ("docs", "notes", "rules", "core/rules"):
            put(f"{home_of_it}/README.md", "")
        put("tests/pages.rs", 'const READ: [&str; 2] = ["docs/README.md", "rules"];\n'
                              'fn all() { read(READ[1], "README.md"); }\n')
        put(FEATURES, "# Said.\nSCE_WORKSPACE_FEATURES=cli,probe-core/wide\n")

        def gate(path, kind, *asks, tail=""):
            put(path, "".join(
                f'sce_gate_tested -- cargo {kind} {ask} --features "$SCE_WORKSPACE_FEATURES"{tail}'
                ' \\\n    || sce_gate_fail "it"\n' for ask in asks))

        everything, some = "--workspace --all-targets", "--workspace --lib --examples"
        gate(LINTS, "clippy", f"{everything} --keep-going", tail=" -- --cap-lints warn")
        first = commit("first")

        def target(kind, name, path, features=()):
            return {"name": name, "kind": [kind], "src_path": os.path.join(root, path),
                    "required-features": list(features)}

        metadata = {"packages": [
            {"name": "probe-core", "manifest_path": os.path.join(root, "core/Cargo.toml"),
             "targets": [target("lib", "probe-core", "core/src/lib.rs")]},
            {"name": "probe", "features": {"cli": []},
             "manifest_path": os.path.join(root, "Cargo.toml"),
             "targets": [target("test", "queues", "tests/groups/queues.rs", ["cli"]),
                         target("test", "alone", "tests/alone.rs"),
                         target("test", "pages", "tests/pages.rs")]}]}
        tree = Tree(root, metadata, names_of(git(root, "ls-files", "-z")))

        def owes(*changed):
            checks, common = owed(tree, list(changed))
            assert not common, common
            return [tuple(c[:5]) for c in checks]

        def holds(got, want):
            assert got == want, f"{got}\nwhere it should be\n{want}"

        # A file under a feature as a whole is asked with the feature.
        put("tests/gated.rs", '#![cfg(feature = "cli")]\n#[test]\nfn is_gated() {}\n')
        row = ("probe", "gated", (), "gated", "tests/gated.rs")
        holds(test_file_check(tree, row, "tests/gated.rs").features, ("cli",))
        Path(root, "tests/gated.rs").unlink()

        # A filter that would take no test is the whole of the target's tests, and a
        # target without a test owes none.
        put("core/src/lib.rs", 'mod plan;\n#[path = "../../shared/bound.rs"]\nmod bound;\n'
                               '#[cfg(feature = "wide")]\nmod wide;\n#[cfg(test)]\nmod aid;\n')
        put("core/src/aid.rs", "pub fn helps() {}\n")
        sources = {"": "core/src/lib.rs", "plan": "core/src/plan.rs",
                   "plan::checks": "core/src/plan/checks.rs", "aid": "core/src/aid.rs"}
        modules = {path: Module(name, False, ()) for name, path in sources.items()}
        for chosen, want in (("", True), ("plan::", True), ("plan::tests::", True),
                             ("plan::checks::", True), ("aid::", False), ("plan::none::", False)):
            holds((chosen, holds_a_test(modules, tree.text, chosen)), (chosen, want))
        helped = owed(tree, ["core/src/aid.rs"])[0]
        assert [c.filter for c in helped if c.kind == "test"] == [""], helped

        lint = ("lint", "probe-core", None, ("probe-core/wide",), "")
        others = ("lint", "probe", None, ("cli",), "")
        depth = ("test", "probe", "test queues", ("cli",), "depth::")
        order = ("test", "probe", "test queues", ("cli",), "order::")
        alone = ("test", "probe", "test alone", (), "")
        plan = [("test", "probe-core", "lib", (), "plan::checks::"),
                ("test", "probe-core", "lib", (), "plan::tests::")]
        # A source owes the lint of its package and its own unit tests, one compiled
        # for tests alone all of its own, one behind features those too.
        holds(owes("core/src/plan.rs"), [lint, *plan])
        holds(owes("core/src/plan/checks.rs"), [lint, plan[0]])
        holds(owes("core/src/wide.rs"),
              [lint, ("test", "probe-core", "lib", ("more", "wide"), "wide::tests::")])
        # One that another crate's directory holds is judged where it is compiled.
        holds(owes("shared/bound.rs"), [others,
                                        ("test", "probe-core", "lib", (), "bound::")])
        # A test file is asked for under its own name, a shared module by its users.
        holds(owes("tests/depth.rs"), [others, depth])
        holds(owes("tests/common/documents.rs"), [others, depth])
        holds(owes("tests/alone.rs"), [others, alone])
        # A file that is no source, by who names it: a path, a stem, no comment and no prose.
        holds(owes("data/queue.txt"), [order])
        holds(owes("core/tests/fixtures/limits_table.json"), plan)
        holds(owes("data/plain.txt"), [])
        # The root of a group owes the test files it did not name before.
        group = "tests/groups/queues.rs"
        without = tree.text(group).replace('#[path = "../order.rs"]\nmod order;\n', "")
        assert without != tree.text(group)
        for had, want in ((tree.text(group), [others]), (without, [others, order]),
                          ("", [others, depth, order])):
            checks, common = owed(tree, [group], {group: had}.get)
            holds(([tuple(c[:5]) for c in checks], common), (want, []))
            assert all(reason(c) == REASONS[2] for c in checks[1:])
        # A name that several files have, by its directory before it or beside it.
        pages = ("test", "probe", "test pages", (), "")
        holds([owes(f"{of_it}/README.md") for of_it in ("docs", "rules", "notes", "core/rules")],
              [[pages], [pages], [], []])
        # A source that is gone has no test left, and its package a lint.
        holds(owes("core/src/gone.rs"), [lint])
        many = [f"tests/many_{i}.rs" for i in range(MANY + 1)]
        for path in many:
            put(path, 'fn f() { open("data/queue.txt"); }\n')
        crowded = Tree(root, {"packages": [
            {"name": "probe", "manifest_path": os.path.join(root, "Cargo.toml"),
             "targets": [target("test", Path(p).stem, p) for p in many]}]}, tree.tracked)
        holds(owed(crowded, ["data/queue.txt"]), ([], [("data/queue.txt", MANY + 1)]))
        for path in many:
            os.remove(os.path.join(root, path))

        def check(row, path):
            return Check(*row, path, path)

        checks = [check(depth, "tests/depth.rs"), check(order, "tests/order.rs"),
                  check(alone, "tests/alone.rs"), check(lint, "core/src/plan.rs")]
        holds(command(checks[:2]), "cargo test -p probe --features cli --no-fail-fast "
                                   "--test queues -- depth:: order::")
        holds(command(checks[2:3]), "cargo test -p probe --no-fail-fast --test alone")
        assert len({together(c) for c in checks}) == 3
        # Each command this file asks for is one it takes for an answer.
        for one in checks:
            assert asks_for(asked_by(command([one])), one), command([one])

        holds(workspace_lint(tree), f"cargo clippy --config '{DENY}' {everything} --keep-going "
                                    "--features cli,probe-core/wide -- --cap-lints warn")

        # What a command asks for.
        def takes(line, index):
            return asks_for(asked_by(line), checks[index])

        for line, index, want in (
                ("cargo test -p probe --features cli --test queues", 0, True),
                ("cargo test -p probe --all-features -- dep", 0, True),
                ("cargo test --workspace --features cli depth::", 0, True),
                ("cargo test -p probe --features cli --test queues -- depth::is_full", 0, False),
                ("cargo test -p probe --features cli --test queues -- order::", 0, False),
                ("cargo test -p probe --test queues", 0, False),
                ("cargo test -p other --features cli --test queues", 0, False),
                ("cargo test -p probe --features cli --lib", 0, False),
                ("cargo test -p probe --features cli --test queues -- --ignored", 0, False),
                ("cargo test -p probe --features cli --test queues -- --skip x", 0, False),
                ("cargo test -p probe --features cli --test queues --release", 0, False),
                ("cargo test --features cli --test queues", 0, False),
                ("scripts/gate clippy", 3, False),
                ("cargo clippy -p probe-core --all-targets --all-features -- -D warnings", 3, True),
                ("cargo clippy -p probe-core --all-targets --all-features", 3, False),
                ("cargo clippy -p probe-core --all-features -- -D warnings", 3, False),
                ("cargo clippy --workspace --all-targets --all-features -- -D warnings", 3, True),
                (workspace_lint(tree), 3, True),
                ("cargo clippy --workspace --all-targets --features cli -- -D warnings", 3, False)):
            assert takes(line, index) == want, (line, index, want)

        logs = Path(root, "logs")
        logs.mkdir()
        digests = {}
        passed = ("     Running tests/groups/queues.rs (target/debug/deps/queues-0123456789abcdef)\n"
                  "test depth::is_full ... ok\ntest order::is_kept ... FAILED\n"
                  "test result: FAILED. 1 passed; 1 failed\n")

        def ran(at, line, said, exit_code, head=None, digest=None):
            path = str(logs / f"2026010{at}T000000Z-run.log")
            head = head or git(root, "rev-parse", "HEAD").decode().strip()
            Path(path).write_text(
                f"# job: job-{at}\n# cmd: {line} \n"
                f"bx: trees agree: HEAD {head[:8]}, working state identical\n{said}"
                "BX_REMOTE_ENVELOPE_STATS peak_kb=1 cpu_usec=2500000 p=2\n"
                f"bx: exit={exit_code} in 9s — full log: {path}\n", encoding="utf-8")
            digests[path] = digest or call_state(root, head)
            return Run(path)

        def told(runs, index, reads=lambda *_: lambda path: False):
            head = git(root, "rev-parse", "HEAD").decode().strip()
            records = Records(tree, head, runs, state=digests.get, reads=reads)
            return records.answer(checks[index])[0]

        whole = "cargo test -p probe --features cli --test queues"
        run = ran(1, whole, passed, 101)
        # A run that ended red says of each filter what its own tests said.
        holds((told([run], 0), told([run], 1), told([run], 2)), ("green", "red", None))
        holds(run.cpu, 2.5)
        # A filter that matched nothing, a program that never ended, and no exit.
        holds(told([ran(2, whole, passed.replace("depth::", "deep::"), 0)], 0), None)
        holds(told([ran(2, whole, passed.replace("test result", "killed"), 137)], 0), None)
        # A test that wrote while it ran has its verdict on a line of its own.
        wrote = ("     Running tests/groups/queues.rs (target/debug/deps/queues-0123456789abcdef)\n"
                 "test depth::is_full ... \nwhat it wrote\nok\n")
        holds(told([ran(2, whole, wrote + "test result: ok. 1 passed; 0 failed\n", 0)], 0),
              "green")
        # Without the summary that says no test failed, it says nothing.
        holds(told([ran(2, whole, wrote, 137)], 0), None)
        # A crate that does not compile.
        holds(told([ran(2, whole, "error: could not compile `probe` (test \"queues\")\n",
                        101)], 0), "red")
        # An edit beside the commit, and a digest bx does not say.
        holds(told([ran(2, whole, passed, 101, digest="0" * 64)], 0), None)
        run = ran(2, whole, passed, 101)
        del digests[run.path]
        holds(told([run], 0), None)
        # A log that is gone when it is read.
        gone = ran(8, whole, passed, 101)
        os.remove(gone.path)
        holds(told([ran(1, whole, passed, 101), gone], 0), "green")
        # A test that reads what an action derives refuses nothing before the action
        # ran, where a changed file is one of the action's inputs.
        put("tests/derived.rs", "// judged-after-derivation: regen\n#[test]\n"
                                "fn is_full() {}\n")
        put("core/src/aid.rs", "// judged-after-derivation: regen\n#[test]\nfn is_full() {}\n")
        actions = {"regen": {"inputs": ["data/**"]}}
        for changed, want in ((["data/plain.txt"], {"is_full"}), (["docs/README.md"], set())):
            holds(judged_after_derivation(tree, changed, actions,
                                          lambda g, p: p.startswith(g[:-2])), want)
        only_full = passed.replace("order::is_kept ... FAILED", "order::is_kept ... ok").replace(
            "is_full ... ok", "is_full ... FAILED")
        tree.after_derivation = {"is_full"}
        run = ran(2, whole, only_full, 101)
        holds(told([run], 0), "deferred")
        lines, green = report([checks[0]], Records(
            tree, git(root, "rev-parse", "HEAD").decode().strip(), [run],
            state=digests.get, reads=lambda *_: lambda path: False))
        assert green and lines[0].startswith("deferred"), lines
        tree.after_derivation = set()
        holds(told([run], 0), "red")
        Path(root, "tests/derived.rs").unlink()
        put("core/src/aid.rs", "pub fn helps() {}\n")

        # The newest run decides.
        run = ran(3, whole, passed.replace("is_full ... ok", "is_full ... FAILED"), 101)
        holds(told([ran(2, whole, passed, 101), run], 0), "red")
        # A lint: green by its exit, red where the run names the crate, else unsaid.
        lints = "cargo clippy --workspace --all-targets --all-features -- -D warnings"
        holds(told([ran(4, lints, "", 0)], 3), "green")
        holds(told([ran(4, lints, "error: could not compile `probe-core` (lib)\n", 101)], 3),
              "red")
        holds(told([ran(4, lints, "warning: `probe-core` (lib) generated 1 warning\n", 101)],
                   3), "red")
        holds(told([ran(4, lints, "error: could not compile `other` (lib)\n", 101)], 3), None)

        # A run of an earlier commit stands while nothing the check reads changed.
        runs = [ran(5, whole, passed, 101),
                ran(6, "cargo test -p probe --test alone",
                    "     Running tests/alone.rs (target/debug/deps/alone-0123456789abcdef)\n"
                    "test lists ... ok\ntest result: ok. 1 passed\n", 0)]
        holds((told(runs, 0), told(runs, 2)), ("green", "green"))
        put("tests/order.rs", "#[test]\nfn is_kept() {}\n")
        commit("second")

        def of_tests(_, line):
            assert line == "cargo test -p probe --features cli --no-fail-fast --test queues", line
            return lambda path: path.startswith("tests/")

        # The other file of the group is not what was asked of, its own is; and a
        # test that lists the repository's files reads each of them.
        holds((told(runs, 0, of_tests), told(runs, 1, of_tests), told(runs, 2)),
              ("green", None, None))
        holds(told(runs, 0, lambda *_: None), None)
        put("tests/common/documents.rs", "")
        commit("third")
        holds(told(runs, 0, of_tests), None)
        # A file the test names is one it reads, whatever cargo reads for it.
        put("tests/order.rs", '#[test]\nfn is_kept() { open("data/queue.txt"); }\n')
        named = commit("the test")
        runs = [ran(9, whole, passed, 101, head=named)]
        put("data/queue.txt", "longer")
        commit("what it names")
        holds((told(runs, 0), told(runs, 1)), ("green", None))

        records = Records(tree, first, [ran(7, whole, passed, 101, head=first)],
                          state=digests.get, reads=lambda *_: lambda path: False)
        lines, green = report(checks[:3], records)
        said = "\n".join(lines)
        assert not green and "owed: 2 processor seconds" in said, said
        for want in ("green      2s  cargo test -p probe --features cli --no-fail-fast "
                     "--test queues -- depth::", "red        2s ", "none        ?  ",
                     "job-7 on this commit"):
            assert want in said, f"{want}\nis not in\n{said}"
        assert report(checks[:1], records)[1]
        # A lint is owed by the stack, and there the tests are not.
        lines, green = report([checks[0], checks[3]], records)
        assert green and lines[-1] == "the lint of the stack reads: probe-core", lines
        lines, green = report([checks[0], checks[2], checks[3]], records, stack=True)
        assert not green and lines[0] == "none        ?  the lint of probe-core", lines
        assert f"one run answers every lint: {workspace_lint(tree)}" in lines, lines
        assert lines[-1].endswith("1 have a green run for the joined content, 1 have none"), lines
        records.runs.append(ran(8, workspace_lint(tree), "", 0, head=first))
        lines, green = report([checks[2], checks[3]], records, stack=True)
        assert green and lines[0].startswith("green      2s  cargo clippy"), lines
        # Of the gate's commands a stack owes the one that refuses a warning of
        # fewer targets than the lint asks for, and none where the gate has none.
        def gate_of(*asks):
            gate(COMPILES, "check", *asks)
            return compiles_beside_the_lint(tree, "core/src/plan.rs")

        holds(gate_of(everything), [])
        holds(gate_of(f"--config 'build.warnings=\"warn\"' {some}", f"{everything} --keep-going"),
              [])
        (kept,) = gate_of(some, everything)
        holds(kept.target, f"cargo check --config '{DENY}' {some} --features cli,probe-core/wide")
        for line, want in ((kept.target, True), (f"{kept.target} --keep-going", True),
                           (kept.target.replace("--examples", "--bins"), False),
                           (kept.target.replace("--examples", "--all-targets"), False),
                           (kept.target.replace(",probe-core/wide", ""), False),
                           (kept.target.replace("deny", "warn"), False),
                           (workspace_lint(tree), False)):
            holds((line, asks_for(asked_by(line), kept)), (line, want))
        for at, end, want in ((7, 130, "none"), (8, 101, "red"), (9, 0, "green")):
            records.runs.insert(0, ran(at, kept.target, "", end, head=first))
            lines, green = report([kept], records, stack=True)
            assert lines[0].startswith(want) and lines[0].endswith(kept.target), lines
            assert green == (want == "green") and "one run answers" not in "".join(lines), lines
        for script in ("", "sce_gate_tested -- cargo check --workspace --lib --target x\n"):
            put(COMPILES, script)
            try:
                raise AssertionError(compiles_beside_the_lint(tree, ""))
            except CannotAnswer as why:
                assert COMPILES in str(why), why
        os.remove(os.path.join(root, COMPILES))
        # What is owed for a shared module alone is named, and refuses nothing.
        shared = Check(*depth, "tests/depth.rs", "tests/common/documents.rs")
        assert reason(shared) in UNPAID
        lines, green = report([shared], Records(tree, first, [], state=digests.get))
        assert green and lines == [
            "not refused for want of a run, 1 that use a shared module: depth"], lines
        # A change of what the generator is made of is said beside the answer.
        def compiles(_, line):
            assert line == GENERATOR, line
            return lambda path: path.startswith("core/")

        assert makes_the_generator(root, ["data/plain.txt", "core/src/lib.rs"], compiles)
        assert not makes_the_generator(root, ["data/plain.txt"], compiles)
        assert makes_the_generator(root, ["data/plain.txt"], lambda *_: None)
        assert not makes_the_generator(root, [], compiles)

        # An answer that was left covers the commits of its line and no other, and
        # only as this version of the program gave it.
        third = git(root, "rev-parse", "HEAD").decode().strip()
        second = git(root, "rev-parse", "HEAD~1").decode().strip()
        holds(answered(root, [second])[1], 1)
        path = leave(root, first, third, False, ["red       2s  cargo test", "for x"], False,
                     [(REASONS[2], "red"), (REASONS[2], "green")])
        holds(json.loads(path.read_text())["found"], {REASONS[2]: {"red": 1, "green": 1}})
        lines, end = answered(root, [second])
        assert end == 1 and lines[1:] == ["  red       2s  cargo test"], lines
        leave(root, first, third, False, [WHOLE_SUITE], True, [])
        lines, end = answered(root, [f"{first}..{third}"])
        assert end == 0 and len(lines) == 5 and lines[-1] == WHOLE_SUITE, lines
        holds([answered(root, [second, third])[1], answered(root, [first, third])[1],
               answered(root, [third], stack=True)[1],
               answered(root, [f"{third}..{third}"])[1]], [0, 1, 1, 1])
        # What another version found green is no answer and no fault: it is said with
        # the command that asks this version. What it did not find green is one.
        other = path.with_name(path.name.replace(deciding(), "0" * 16))
        path.rename(other)
        lines, end = answered(root, [second])
        assert end == 3 and len(lines) == 2, lines
        assert os.path.realpath(root) in lines[0], lines
        holds(lines[1], f"  python3 {Path(__file__).resolve()} {first[:12]}..{third[:12]}")
        holds(answered(root, [first, third])[1], 1)
        other.write_text(other.read_text().replace('"green": true', '"green": false'))
        holds(answered(root, [third])[1], 1)
        # One that is past its time goes as the next is left.
        kept = leave(root, second, third, True, [], True, [], now=time.time() + LEFT_FOR + 60)
        assert [p.name for p in kept.parent.iterdir()] == [kept.name]
        # A test that is red for this content is red in a stack too.
        assert not report([checks[1], checks[3]], records, stack=True)[1]
    print("owed_checks: self-test passed")


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except CannotAnswer as why:
        print(f"owed_checks: {why}", file=sys.stderr)
        sys.exit(2)
