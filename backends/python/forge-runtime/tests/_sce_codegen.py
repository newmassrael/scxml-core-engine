# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Single source of truth for locating the sce-codegen binary from the
# Python harnesses.
#
# Search order is debug first, release second — the same order
# scripts/lib/sce_codegen.sh, cmake/SCEFindCodegen.cmake and the Gradle
# builds use. Debug leads because that is the profile every build path
# in this repository now produces: the generator's cost is process
# start-up and I/O rather than optimisation, so a release build only
# compiles the dependency tree a second time instead of sharing the one
# clippy and the test suite already produced. Release stays in the
# search path so a tree still holding an older release build keeps
# working, and it is looked at second so a stale binary cannot outrank
# a fresh one.
#
# Consumers call require() instead of naming a profile, because naming
# one is what broke: the profile was spelled out independently at ~100
# sites across five languages, and moving it moved only some of them —
# the conformance jobs then looked for a release binary CI no longer
# produced. `codegen_binary_resolution.rs` fails if a profile-specific
# path reappears outside the four ecosystem locators.
#
# A binary found is held to the checkout's sources before it is handed
# back (verify()): it answers `verify-generator` itself, as it does for
# the shell, CMake, Gradle and Bazel locators and for sce-codegen-build,
# so the comparison is written once, in the generator.

import shutil
import subprocess
from pathlib import Path

# .../backends/python/forge-runtime/tests/_sce_codegen.py → repo root
REPO_ROOT = Path(__file__).resolve().parents[4]

BUILD_COMMAND = [
    "cargo",
    "build",
    "--bin",
    "sce-codegen",
    "--features",
    "cli",
    "-p",
    "sce-build",
]


# The command of the binary that answers whether it was built from the
# sources under the tree its --root names, with the function its own build
# stamped it with, so no locator holds a second copy of the comparison.
VERIFY_COMMAND = "verify-generator"


def find(root: Path = REPO_ROOT) -> Path | None:
    """Return an existing sce-codegen binary under root, or None."""
    for profile in ("debug", "release"):
        candidate = root / "target" / profile / "sce-codegen"
        if candidate.exists():
            return candidate
    return None


def verify(binary: Path, root: Path = REPO_ROOT) -> None:
    """Refuse a binary that was not built from the sources under root.

    The code a generator writes is written for the runtimes of the
    checkout it was built from, so a binary built from other sources
    writes code these tests' runtimes were not written for, and a test
    run with it would report on a generator nobody has. The binary
    answers the question itself; any answer but yes, including "cannot
    tell", is a refusal.
    """
    answer = subprocess.run(
        [str(binary), VERIFY_COMMAND, "--root", str(root)],
        capture_output=True,
        text=True,
        check=False,
    )
    if answer.returncode != 0:
        raise RuntimeError(
            f"{binary} is not the generator of {root}: the code it would "
            "write is not the code these runtimes are written for. It "
            f"answered:\n{answer.stderr.strip()}\nBuild the generator of "
            "that checkout: "
            "`cargo build --bin sce-codegen --features cli -p sce-build`"
        )


def require(root: Path = REPO_ROOT) -> Path:
    """Return the sce-codegen binary, building it when no profile holds
    one, and refusing it when it was not built from the sources under
    root.

    Rebuilding from the current sce-build sources whenever the Rust
    toolchain is available (local dev) is what keeps a schema change in
    conformance.rs from being silently ignored by Python tests calling
    an old binary; cargo's incremental build makes it a near-instant
    no-op when nothing moved. In CI the Python job downloads a
    pre-built artifact and has no Rust toolchain, so shutil.which
    returns None and the located binary is used, once it answers that
    it was built from these sources.

    A missing binary is an error rather than a skip: it is a build
    product this function can produce, so skipping would report a green
    run for a harness that never executed.

    The binary found is then held to the sources it is to generate for
    (`verify`), whether this function built it or found a downloaded
    one: an artifact of another revision is refused, never used.
    """
    if shutil.which("cargo") is not None:
        subprocess.run(BUILD_COMMAND, cwd=str(root), check=True)
    binary = find(root)
    if binary is None:
        raise RuntimeError(
            f"sce-codegen binary not found under {root}/target/"
            "{debug,release}. Build it first: "
            "`cargo build --bin sce-codegen --features cli -p sce-build`"
        )
    verify(binary, root)
    return binary
