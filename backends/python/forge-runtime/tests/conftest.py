# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# pytest / unittest bootstrap for the cross-language numerical conformance
# harness. Two invocations of the sce-codegen CLI:
#
#   1. `generate-conformance --language python` renders the test harness
#      itself (test_numerical_conformance.py body) from the shared template
#      tools/codegen/templates/forge/python/conformance/harness.py.jinja2
#      and the fixture catalog tests/forge/conformance/fixtures.json. The
#      rendered file lives under target/conformance_generated/python/ and is
#      imported directly from disk — no committed Python test scaffolding
#      exists on this conformance path.
#
#   2. `generate` is invoked per fixture to compile each SCXML into a Python
#      module under the same output directory. sys.path is extended so both
#      the runtime package and the generated fixtures resolve at import time.
#
# The set of fixtures to generate comes from the manifest; adding a fixture
# means adding one entry to fixtures.json and one entry to
# numerical_reference.json — never touching this file.

from __future__ import annotations

import fcntl
import subprocess
import sys
import types
from pathlib import Path

import _sce_codegen

REPO_ROOT = _sce_codegen.REPO_ROOT
RUNTIME_SRC = REPO_ROOT / "backends" / "python" / "forge-runtime"
RESOURCE_DIR = REPO_ROOT / "tests" / "forge" / "resources"
MANIFEST = REPO_ROOT / "tests" / "forge" / "conformance" / "fixtures.json"
# Resolved by _ensure_codegen() before any generation runs; which profile
# holds the binary is _sce_codegen's business, not this harness's.
SCE_CODEGEN: Path | None = None

# Synthetic package name under which generated fixtures and the harness are
# loaded. Cross-file Forge fixtures emit canonical relative imports
# (`from . import transform_temperature`), which only resolve when the
# importing module belongs to a parent package. The output directory itself
# (`target/conformance_generated/python/`) is named for human navigation, not
# as a Python identifier, so we install a synthetic in-memory package whose
# `__path__` points at it. The leading underscore documents that the package
# is internal to the conformance harness and not part of any public API.
CONFORMANCE_PACKAGE = "_sce_conformance"


def _ensure_codegen() -> None:
    """Resolve the generator, rebuilding it from the current sce-build
    sources when the Rust toolchain is available.

    Both halves live in _sce_codegen so the round-trip harness resolves
    the binary identically; see that module for why the profile is not
    named here."""
    global SCE_CODEGEN
    SCE_CODEGEN = _sce_codegen.require()


def _load_fixture_documents() -> list[list[str]]:
    """Pull each fixture's document from sce-codegen itself so this script
    never has to know the manifest schema or where a fixture's document
    lives. The Rust binary owns both (see sce-build/crates/emit/src/conformance.rs):
    an entry is a path under RESOURCE_DIR, or the `sce:std/...` name of a
    standard document, which `generate` reads from the library it embeds.

    A fixture that gives a generic arguments runs the instance they make
    (docs/adr/0166, D6): its line is the document followed by the flags
    that give them, tab-separated (`--with-arguments`), and each entry is
    that line's parts, which `generate` is run with.

    `--language python` applies the matrix-aware filter (kind ships per
    backend; MCU-only codecs like `sce:dma-burst-align` lower to Rust +
    C11 only and would surface as a `MCU-class kind` error here without
    pre-filtering — same gate the cmake harnesses use for cpp / c11)."""
    result = subprocess.run(
        [
            str(SCE_CODEGEN),
            "list-fixtures",
            "--manifest",
            str(MANIFEST),
            "--language",
            "python",
            "--resource-dir",
            str(RESOURCE_DIR),
            "--format",
            "plain",
            "--documents",
            "--with-arguments",
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    return [
        line.strip().split("\t")
        for line in result.stdout.splitlines()
        if line.strip()
    ]


def _generate_fixtures(out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    for document_and_arguments in _load_fixture_documents():
        subprocess.run(
            [
                str(SCE_CODEGEN),
                "generate",
                *document_and_arguments,
                "--language",
                "python",
                "--output-dir",
                str(out_dir),
            ],
            check=True,
            capture_output=True,
            text=True,
        )


def _generate_harness(out_dir: Path) -> None:
    """Render the test_numerical_conformance.py body from the shared template."""
    subprocess.run(
        [
            str(SCE_CODEGEN),
            "generate-conformance",
            "--language",
            "python",
            "--manifest",
            str(MANIFEST),
            "--output-dir",
            str(out_dir),
        ],
        check=True,
        capture_output=True,
        text=True,
    )


def _conformance_out_dir() -> Path:
    return REPO_ROOT / "target" / "conformance_generated" / "python"


def pytest_configure(config):  # pragma: no cover - pytest hook
    bootstrap()


def bootstrap() -> Path:
    """Generate fixtures + harness, race-safe under pytest-xdist.

    Multiple xdist workers import this conftest concurrently and would
    otherwise race on the shared output directory — sce-codegen writes
    multiple files in sequence, so a worker can observe truncated output
    while another is still writing. We serialize bootstraps with an
    advisory POSIX file lock; the second-and-later workers block until
    the first finishes, then re-enter and find every output already in
    place (sce-codegen is idempotent for unchanged inputs)."""
    _ensure_codegen()
    out_dir = _conformance_out_dir()
    out_dir.mkdir(parents=True, exist_ok=True)
    lock_path = out_dir / ".bootstrap.lock"
    with open(lock_path, "w") as lock_file:
        fcntl.flock(lock_file.fileno(), fcntl.LOCK_EX)
        try:
            _generate_fixtures(out_dir)
            _generate_harness(out_dir)
        finally:
            fcntl.flock(lock_file.fileno(), fcntl.LOCK_UN)
    # Runtime first so fixtures can resolve `from sce_forge_runtime...` imports.
    if str(RUNTIME_SRC) not in sys.path:
        sys.path.insert(0, str(RUNTIME_SRC))
    # Install a synthetic parent package whose submodule search path is the
    # generated output directory. With this in place, every fixture file is
    # importable as `_sce_conformance.<name>` and the canonical relative
    # imports the Forge codegen emits (`from . import transform_temperature`)
    # resolve through this parent. We deliberately avoid adding `out_dir`
    # itself to `sys.path` — top-level imports of fixture names would mask
    # the package boundary and make the relative imports inert.
    if CONFORMANCE_PACKAGE not in sys.modules:
        pkg = types.ModuleType(CONFORMANCE_PACKAGE)
        pkg.__path__ = [str(out_dir)]
        sys.modules[CONFORMANCE_PACKAGE] = pkg
    return out_dir


bootstrap()
