#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Which program runs a test file, for whoever knows the file and not the program.

A package may compile several files of its tests as the modules of one
integration target, a group (docs/adr/0245, the amendment of 2026-12-27 on the
groups; the roots of sce-build's are in sce-build/tests/groups). Cargo knows the
group alone, and a person, a casefile and a record know the file. This is the
one place that joins the two, read of the manifests and the groups' roots, so
neither side keeps a list.

    python3 scripts/lib/test_groups.py command <file> [<filter>...]
        prints the command that runs the tests of one file
    python3 scripts/lib/test_groups.py select -- <arguments of cargo test>
        prints the arguments cargo takes for a selector that names files, for
        scripts/mutate: one "arg<TAB>word" a word, then one
        "file<TAB>root<TAB>file" for each file of a group it names
    python3 scripts/lib/test_groups.py files
        prints every test file of the workspace, for the tests that ask which
        program runs one (sce-repository-tests/src/test_groups.rs):
        "package<TAB>target<TAB>required features<TAB>file<TAB>path"
    python3 scripts/lib/test_groups.py --self-test

A name that is neither a target nor a file of a group is refused by name, and
so is a group itself where a file is asked for.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# One module of a group's root: rustfmt writes the attribute on the line before.
MEMBER = re.compile(r'^#\[path = "([^"]+)"\]\nmod (\w+);$', re.M)

# The options of "cargo test" whose value is the next word and that say which
# package or manifest a target is looked for in.
PACKAGE = ("-p", "--package")


def members(root):
    """The test files a target's root compiles as modules, as {name: path}.

    A module of a directory `common`, the file that names the directory's modules
    or one of them, is what tests share and is no test file. Neither is a file
    outside the `tests` directory the root stands in: such a target compiles the
    package's own source, whose tests are its own under its own name
    (backends/rust/runtime/tests/loom_inbox_ring.rs)."""
    try:
        text = Path(root).read_text(encoding="utf-8")
    except OSError:
        return {}
    home = next((str(d) for d in Path(root).parents if d.name == "tests"), None)
    found = {}
    for relative, name in MEMBER.findall(text):
        path = os.path.normpath(os.path.join(os.path.dirname(root), relative))
        if (os.path.basename(relative) == f"{name}.rs"
                and os.path.basename(os.path.dirname(relative)) != "common"
                and (home is None or path.startswith(home + os.sep))):
            found[name] = path
    return found


def packages(metadata):
    """Of each package of cargo's metadata: its test targets as {name: (root,
    required features)}, and the files its groups hold as {file: (target,
    path)}."""
    out = {}
    for package in metadata["packages"]:
        targets = {t["name"]: (t["src_path"], t.get("required-features", []))
                   for t in package["targets"] if "test" in t["kind"]}
        files = {}
        for target, (root, _) in targets.items():
            for name, path in members(root).items():
                files[name] = (target, path)
        out[package["name"]] = (targets, files)
    return out


def every_file(known):
    """[(package, target, required features, file, path)] of every test file:
    those a group's root names, and the root of any other target."""
    out = []
    for package, (targets, _) in known.items():
        for target, (root, features) in targets.items():
            for name, path in (members(root) or {target: root}).items():
                out.append((package, target, ",".join(features), name, path))
    return sorted(out)


def command(known, name, filters=()):
    """The command that runs the tests of the file "name"."""
    for package, (targets, files) in known.items():
        if name in files:
            target, _ = files[name]
            words = ["--test", target]
            chosen = [f"{name}::{f}" for f in filters] or [f"{name}::"]
        elif name in targets and not members(targets[name][0]):
            target, words, chosen = name, ["--test", name], list(filters)
        else:
            continue
        features = targets[target][1]
        if features:
            words = ["--features", ",".join(features)] + words
        tail = ["--"] + chosen if chosen else []
        return " ".join(["cargo test -p", package] + words + tail)
    raise SystemExit(f"{name} is no test file of a package of this workspace")


def select(known, words):
    """"words" as cargo takes them, and [(root, file)] of the grouped files."""
    named = [words[i + 1] for i, w in enumerate(words[:-1]) if w in PACKAGE]
    scope = [known[p] for p in named if p in known] or list(known.values())
    out, files, asked = [], [], set()
    i = 0
    while i < len(words):
        word = words[i]
        if word == "--":
            out += words[i:]
            break
        if word != "--test" or i + 1 == len(words):
            out.append(word)
            i += 1
            continue
        name = words[i + 1]
        i += 2
        owner = next((p for p in scope if name in p[0]), None)
        if owner is not None:
            if members(owner[0][name][0]):
                raise SystemExit(
                    f"--test {name} names a group of test files: name the file whose tests "
                    f"are meant (one of {', '.join(sorted(members(owner[0][name][0])))})")
            out += ["--test", name]
            continue
        owner = next((p for p in scope if name in p[1]), None)
        if owner is None:
            raise SystemExit(f"--test {name} names no test target and no file of a group")
        target = owner[1][name][0]
        files.append((owner[0][target][0], name))
        if target not in asked:
            asked.add(target)
            out += ["--test", target]
    return out, files


def metadata(words=()):
    manifest = [w for i, word in enumerate(words) if word == "--manifest-path"
                for w in words[i:i + 2]]
    run = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"] + manifest,
                         capture_output=True, text=True)
    if run.returncode != 0:
        raise SystemExit(f"cargo metadata failed, so no selector can be read:\n{run.stderr}")
    return json.loads(run.stdout)


def self_test():
    with tempfile.TemporaryDirectory() as home:
        tests = Path(home, "tests")
        (tests / "groups").mkdir(parents=True)
        (tests / "common").mkdir()
        root = tests / "groups" / "queues.rs"
        root.write_text('//! Queues.\n\n#[path = "../common/mod.rs"]\nmod common;\n\n'
                        '#[path = "../depth.rs"]\nmod depth;\n'
                        '#[path = "../order.rs"]\nmod order;\n', encoding="utf-8")
        alone = tests / "alone.rs"
        # Beside its tests it compiles one module the files of a group share.
        alone.write_text('#[path = "common/documents.rs"]\nmod documents;\n\n'
                         "#[test]\nfn holds() {}\n", encoding="utf-8")

        # And a target that compiles the package's own source under a cfg of its own.
        models = tests / "models.rs"
        models.write_text('#[cfg(loom)]\n#[path = "../src/ring.rs"]\nmod ring;\n',
                          encoding="utf-8")

        def test(name, path, features=()):
            return {"name": name, "kind": ["test"], "src_path": str(path),
                    "required-features": list(features)}

        known = packages({"packages": [
            {"name": "other", "targets": [test("order", Path(home, "other.rs"))]},
            {"name": "probe", "targets": [test("queues", root, ["cli"]), test("alone", alone),
                                          test("models", models),
                                          {"name": "probe", "kind": ["lib"], "src_path": "x"}]}]})

        def refused(call, *words):
            try:
                call()
            except SystemExit as said:
                assert all(word in str(said) for word in words), said
            else:
                raise AssertionError(f"not refused: {words}")

        assert sorted(members(root)) == ["depth", "order"], members(root)
        assert members(root)["depth"] == str(tests / "depth.rs")
        assert members(alone) == {}
        assert members(models) == {}
        assert select(known, ["-p", "probe", "--test", "models"]) == (
            ["-p", "probe", "--test", "models"], [])
        # Files of one group ask for it once, and what is not a file stays as it is written.
        got = select(known, ["-p", "probe", "--features", "cli", "--test", "depth",
                             "--test", "alone", "--test", "order", "full", "--", "--test", "x"])
        assert got == (["-p", "probe", "--features", "cli", "--test", "queues", "--test", "alone",
                        "full", "--", "--test", "x"],
                       [(str(root), "depth"), (str(root), "order")]), got
        # The package that is named decides, and with none a target comes before a file.
        assert select(known, ["-p", "other", "--test", "order"]) == (
            ["-p", "other", "--test", "order"], [])
        assert select(known, ["--test", "order"])[1] == []
        assert select(known, ["-p", "probe", "--lib", "x"]) == (["-p", "probe", "--lib", "x"], [])
        refused(lambda: select(known, ["-p", "probe", "--test", "gone"]), "--test gone", "no file")
        refused(lambda: select(known, ["-p", "probe", "--test", "queues"]), "depth, order")
        assert command(known, "depth") == \
            "cargo test -p probe --features cli --test queues -- depth::"
        assert command(known, "depth", ["full"]) == \
            "cargo test -p probe --features cli --test queues -- depth::full"
        assert command(known, "alone") == "cargo test -p probe --test alone"
        refused(lambda: command(known, "queues"), "queues", "no test file")
        assert every_file(known) == [
            ("other", "order", "", "order", str(Path(home, "other.rs"))),
            ("probe", "alone", "", "alone", str(alone)),
            ("probe", "models", "", "models", str(models)),
            ("probe", "queues", "cli", "depth", str(tests / "depth.rs")),
            ("probe", "queues", "cli", "order", str(tests / "order.rs"))], every_file(known)
    print("test_groups: self-test passed")


def main(argv):
    if argv == ["--self-test"]:
        return self_test()
    if argv == ["files"]:
        for row in every_file(packages(metadata())):
            print("\t".join(row))
        return None
    if len(argv) >= 2 and argv[0] == "command":
        print(command(packages(metadata()), argv[1], argv[2:]))
        return None
    if argv[:2] == ["select", "--"]:
        words, files = select(packages(metadata(argv[2:])), argv[2:])
        for word in words:
            print(f"arg\t{word}")
        for root, name in files:
            print(f"file\t{root}\t{name}")
        return None
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
