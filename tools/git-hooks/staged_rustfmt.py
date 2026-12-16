#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Check the Rust files a commit stages with the rustfmt `cargo fmt` runs.

`cargo fmt --all -- --check` reads every crate of the workspace and took 118 s
a commit (measured 2026-12-16): the commit hook's largest cost. A commit can
only break the format of the files it stages, so this checks those: each one
`cargo fmt` would reach, with the toolchain and edition it uses. rustfmt walks
the modules a file declares, so a staged `mod.rs` checks its children too.

A staged file `cargo fmt` never reaches is left out, as `cargo fmt` leaves it:
- one whose nearest `Cargo.toml` is no member of the workspace (a fuzz crate);
- one under a `fixtures` or `expected` directory (a golden, an input);
- one a file of its crate pulls in with `include!` (not a module of its own).
CI's whole `cargo fmt` gate still reads the rest of the tree.

Exit 0 when every checked file is formatted, 1 with the list otherwise.
"""

import json
import os
import subprocess
import sys


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def main():
    staged = [p for p in git("diff", "--cached", "--name-only", "--diff-filter=ACMR", "--", "*.rs").splitlines() if p]
    if not staged:
        return 0
    root = git("rev-parse", "--show-toplevel").strip()
    meta = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"],
            check=True, capture_output=True, text=True, cwd=root,
        ).stdout
    )
    members = {os.path.dirname(p["manifest_path"]) for p in meta["packages"]}
    edition = {os.path.dirname(p["manifest_path"]): p["edition"] for p in meta["packages"]}
    checked = []
    for path in staged:
        parts = path.split("/")
        if "fixtures" in parts or "expected" in parts:
            continue
        crate = None
        here = os.path.dirname(os.path.join(root, path))
        while here.startswith(root):
            if os.path.isfile(os.path.join(here, "Cargo.toml")):
                crate = here
                break
            here = os.path.dirname(here)
        if crate not in members:
            continue
        name = os.path.basename(path)
        rel = os.path.relpath(crate, root)
        included = subprocess.run(
            ["git", "grep", "-q", "-E", r'include!\("[^"]*' + name.replace(".", r"\.") + r'"\)', "--", rel],
            capture_output=True, cwd=root,
        ).returncode == 0
        if included:
            continue
        checked.append((edition[crate], path))
    failed = []
    for ed in sorted({e for e, _ in checked}):
        files = [p for e, p in checked if e == ed]
        out = subprocess.run(
            ["rustfmt", "--check", "--edition", ed, "-l", *files],
            capture_output=True, text=True, cwd=root,
        )
        if out.returncode != 0:
            named = [l for l in out.stdout.splitlines() if l]
            failed.extend(named if named else [out.stderr.strip()])
    if failed:
        print("rustfmt: these staged files are not formatted:", file=sys.stderr)
        for f in sorted(set(failed)):
            print("  " + f, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
