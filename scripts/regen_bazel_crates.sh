#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Write cargo-bazel-lock.json, what crate_universe resolves of Cargo.lock and the
# manifests MODULE.bazel gives it (docs/adr/0237, D1 and D6; docs/adr/0238, order step
# 5). Declared as the bx action `regen-bazel-crates`, which the landing queue derives;
# run it on a build machine with `bx --action regen-bazel-crates`.
#
# crate_universe writes the file itself while Bazel resolves its hub, when the
# environment asks it to resolve again (CARGO_BAZEL_REPIN), so this fetches the hub and
# builds nothing. The versions are Cargo.lock's: the module says that lock is not
# written back, and crate_universe then takes it as it stands and updates nothing.
#
# The registry it reads is the account's (CARGO_BAZEL_ISOLATED=false), as every cargo
# of this repository does, and not a copy of its own for the run, which would fetch
# each crate of Cargo.lock again every time. Bazel, the rules, the Rust release and
# crate_universe's program are the ones MODULE.bazel and scripts/lib/bazel_pins.sh pin.
#
# The heap of the Bazel server is bounded, and the server ends with the run: the
# default is a quarter of the machine's memory, and the action is given 2 GB
# (bx.toml, `[actions.regen-bazel-crates]`).

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"
source scripts/lib/bazel_pins.sh
sce_bazel_select

command -v bazel >/dev/null 2>&1 || {
    echo "regen_bazel_crates.sh: no Bazel on this machine (bx installs the pinned one as [platform.linux.tools.bazel] of bx.toml)" >&2
    exit 3
}

HEAP="--host_jvm_args=-Xmx768m"
trap 'bazel "$HEAP" shutdown >/dev/null 2>&1 || true' EXIT

# No MODULE.bazel.lock is read or written (docs/adr/0237, the amendment of 2026-12-17,
# item 7).
CARGO_BAZEL_ISOLATED=false CARGO_BAZEL_REPIN=1 \
    bazel "$HEAP" fetch --lockfile_mode=off --repo=@crates

[[ -s cargo-bazel-lock.json ]] || {
    echo "regen_bazel_crates.sh: Bazel resolved the crates and wrote no cargo-bazel-lock.json" >&2
    exit 1
}
echo "wrote cargo-bazel-lock.json: $(wc -c <cargo-bazel-lock.json) bytes"
