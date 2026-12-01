#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# verify_licenses.sh — drift guard for sce/sce_licenses.cmake.
#
# AGPL-3.0 section 4 (SCE itself) and MIT section 1 (third-party deps) both
# require the licence text to ride along with the distribution. The
# SSOT in sce/sce_licenses.cmake is shared by CMakeLists.txt install()
# rules and scripts/package_embed.sh; this verifier closes the drift
# loop those two consumers cannot detect by themselves.
#
# sce_licenses.cmake names SCE's own licence files by path and each
# third-party dependency by its entry in third_party/dependencies.json
# (docs/adr/0176), whose "licenses" field lists that dependency's licence
# files in its tree. The trees are read where cmake/SCEThirdParty.cmake
# puts them (the store, or the committed directory of a committed entry),
# through scripts/lib/sce_third_party.py; this script spells no dependency's
# path. Under SCE_THIRD_PARTY_OFFLINE a tree the store lacks is an error,
# as everywhere.
#
# Invariants — exit 1 on any failure:
#
#   1. SSOT-stale
#      Every SCE licence file sce_licenses.cmake lists exists.
#
#   2. dep-unknown  /  dep-unlicensed
#      Every dependency sce_licenses.cmake names is one the record holds,
#      and one the record lists licence files for, or nothing of it ships.
#
#   3. licence-missing
#      Every licence file the record lists is in its dependency's tree.
#      Catches "renamed upstream LICENSE without updating the record".
#
#   4. LICENSE-orphan
#      Every standalone LICENSE/COPYING file at the root of a dependency's
#      tree is one the record lists. Catches an upstream bump that adds a
#      licence file the record does not ship.
#
#   5. dep-unshipped
#      Every dependency the record lists licence files for is named by
#      sce_licenses.cmake. Catches "added a dependency to the record but
#      forgot to extend sce_licenses.cmake" — the silent compliance
#      violation that motivated this script.
#
#   6. dep-uncovered  /  notice-drift  /  notice-stale
#      Every dependency whose record lists no licence file is registered
#      in EMBEDDED_NOTICE_DEPS below with a header in its tree and a
#      pattern that confirms the upstream copyright block is still where
#      it was. If upstream moves the notice on a bump we want a CI
#      failure, not a silent MIT §1 violation. A registration that names
#      no dependency of the record, or one that ships licence files, is
#      stale.
#
# Intended for CI; runs in well under a second once the store holds the
# trees.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

# Isolated (-I): nothing of the working directory is on the import path, so
# the run lists no directory but the reader's.
exec python3 -I - "${SCE_ROOT}" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
sys.path.insert(0, str(root / "scripts" / "lib"))
import sce_third_party  # noqa: E402

SSOT = "sce/sce_licenses.cmake"

# Deps whose MIT/BSD notice rides embedded in a source header rather than
# as a standalone licence file in what SCE takes of upstream: the dep's
# name in the record, the header relative to its tree, and a pattern
# (re.search, case-insensitive) deliberately broad enough to survive
# upstream year/version bumps but narrow enough to flag a header that lost
# its copyright block entirely.
EMBEDDED_NOTICE_DEPS = {
    "lua": ("src/lua.h", r"Lua\.org.*PUC-Rio"),
}

errors = 0


def error(kind: str, message: str) -> None:
    global errors
    print(f"ERROR [{kind}]: {message}", file=sys.stderr)
    errors += 1


ssot_path = root / SSOT
if not ssot_path.is_file():
    print(f"ERROR: {ssot_path} not found", file=sys.stderr)
    sys.exit(1)

# Every set(SCE_LICENSE_FILES_*) and set(SCE_LICENSE_DEPS_*) block, one item
# per non-blank line. A comment ends at its line and may hold a
# parenthesis, so the comments go before the blocks are found.
code = "\n".join(line.split("#", 1)[0] for line in ssot_path.read_text(encoding="utf-8").splitlines())
groups = {
    name: [word.strip('"') for word in body.split()]
    for name, body in re.findall(r"set\((SCE_LICENSE_(?:FILES|DEPS)_\w+)\s+(.*?)\)", code, re.S)
}
sce_files = [f for name, items in groups.items() if name.startswith("SCE_LICENSE_FILES_") for f in items]
named_deps = {d for name, items in groups.items() if name.startswith("SCE_LICENSE_DEPS_") for d in items}
if not sce_files or not named_deps:
    print(f"ERROR: parsed no SCE licence file or no dependency from {ssot_path}", file=sys.stderr)
    sys.exit(1)

record = sce_third_party.entries()

# Invariant 1: every SCE licence file exists.
for f in sce_files:
    if not (root / f).is_file():
        error("SSOT-stale", f"{SSOT} lists {f} but the file is missing on disk")

# Invariant 2: every named dependency is in the record, with licence files.
for dep in sorted(named_deps):
    if dep not in record:
        error("dep-unknown", f"{SSOT} names {dep}, which {sce_third_party.RECORD} does not hold")
    elif not record[dep]["licenses"]:
        error("dep-unlicensed", f"{SSOT} names {dep}, whose record entry lists no licence file, "
              "so nothing of it ships")

STANDALONE = re.compile(r"^(LICENSE|COPYING)(\..*)?$", re.I)

for dep, entry in sorted(record.items()):
    listed = entry["licenses"]
    tree = sce_third_party.tree(dep)

    # Invariant 3: every listed licence file is in the tree.
    for f in listed:
        if not (tree / f).is_file():
            error("licence-missing", f"{sce_third_party.RECORD} lists {f} for {dep}, "
                  f"and its tree {tree} has no such file")

    # Invariant 4: every standalone licence file at the tree's root is listed.
    for child in sorted(tree.iterdir()):
        if child.is_file() and STANDALONE.match(child.name) and child.name not in listed:
            error("LICENSE-orphan", f"{dep}'s tree holds {child.name}, which its entry in "
                  f"{sce_third_party.RECORD} does not list")

    # Invariant 5: a dependency with licence files is shipped by the SSOT.
    if listed and dep not in named_deps:
        error("dep-unshipped", f"{sce_third_party.RECORD} lists licence files for {dep}, "
              f"and {SSOT} names it in no tier")

    # Invariant 6: a dependency with none carries a registered notice.
    if not listed:
        notice = EMBEDDED_NOTICE_DEPS.get(dep)
        if notice is None:
            error("dep-uncovered", f"{dep} ships in the build, and its record entry lists no "
                  "licence file and this script registers no embedded notice for it; list its "
                  f"licence files in {sce_third_party.RECORD} or register it in "
                  "EMBEDDED_NOTICE_DEPS in scripts/verify_licenses.sh")
            continue
        header, pattern = notice
        if not (tree / header).is_file():
            error("notice-stale", f"{dep} embedded-notice header {header} is missing from {tree}")
        elif not re.search(pattern, (tree / header).read_text(encoding="utf-8", errors="replace"), re.I):
            error("notice-drift", f"{dep} embedded notice no longer matches /{pattern}/i in {header} "
                  "(upstream may have moved or removed the copyright block)")

for dep in sorted(EMBEDDED_NOTICE_DEPS):
    if dep not in record:
        error("notice-stale", f"EMBEDDED_NOTICE_DEPS registers {dep}, which "
              f"{sce_third_party.RECORD} does not hold")
    elif record[dep]["licenses"]:
        error("notice-stale", f"EMBEDDED_NOTICE_DEPS registers {dep}, whose record entry "
              "lists licence files, which ship instead")

if errors:
    print(f"\nLicense drift detected ({errors} error(s)). See the header of {SSOT} "
          "for the SSOT pattern.", file=sys.stderr)
    sys.exit(1)

print(f"OK: {len(sce_files)} SCE licence files, {len(record)} dependencies, "
      f"{len(EMBEDDED_NOTICE_DEPS)} embedded-notice entries verified.")
PY
