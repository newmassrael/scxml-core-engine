#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What a gate asks the pinned Mnemosyne validator of a spec ledger with: which
# binary answers, and what a red answer says. A gate script sources it after
# scripts/gates/lib.sh, whose functions end the gate.
#
#   source "$SCE_REPO_ROOT/scripts/lib/ledger_validator.sh"
#   sce_ledger_code_refs docs/sce-ledger/mesh
#
# The gates asked as an item is submitted may call `sce_ledger_code_refs` though
# it starts a program no such gate may start by itself
# (`SUBMISSION_LIBRARY_FILES` in tools/git-hooks/gate_registry.py): the program is
# the revision a tracked workflow pins, and what is asked of it reads the tree,
# writes nothing and opens no connection. Another question of the validator is
# held to the same before it is added there.

source "$SCE_REPO_ROOT/scripts/lib/mnemosyne_pin.sh"

# The rev-pinned binary, resolved once for both stages. Two stages reading
# the pin would be two readers of one fact, and the commit stage is the one
# that would drift silently — it runs on every commit and nobody watches its
# version line. The resolution is the pin's whole point: `~/.cargo/bin` is a
# shared slot any `cargo install` overwrites, so a PATH-resolved binary makes
# this gate "whatever is installed" rather than the revision CI runs.
sce_citation_binary() {
    local rev short root bin have hint
    # The revision and the install line come from `scripts/lib/mnemosyne_pin.sh`,
    # which is the only shell reader of the pin. This function used to carry a
    # second `sed` over the same workflow line; two readers of one fact are
    # what the pin exists to prevent.
    rev="$(mnemosyne_pin_rev "$SCE_REPO_ROOT")" \
        || sce_gate_fail "no MNEMOSYNE_REV pin found in .github/workflows/spec-citations.yml"
    short="${rev:0:8}"
    root="$(mnemosyne_pin_root "$rev")"
    # Only the binary this gate RUNS is checked here, deliberately. The
    # revision root must also carry `mnemosyne-mcp` for the MCP servers, and
    # asserting that here would fail the citation gate for a reason that has
    # nothing to do with citations — the fault this gate's own header calls
    # "a status that does not carry a cause". Completeness is made true where
    # the root is filled (`scripts/install_mnemosyne_cli.sh`), not re-checked
    # by every consumer; CI installs only the CLI and passes MNEMOSYNE_BIN.
    bin="${MNEMOSYNE_BIN:-${root}/bin/mnemosyne-cli}"
    hint="$(mnemosyne_pin_install_hint "$rev")"
    # Both of these are the gate's own tooling, not the tree it judges, so they
    # exit 3 rather than 1 — see `sce_gate_cannot_run`.
    [[ -x "$bin" ]] \
        || sce_gate_cannot_run "no rev-pinned mnemosyne-cli at ${bin} — install it with: ${hint}"
    have="$("$bin" --version 2>&1 || true)"
    [[ "$have" == *"$short"* ]] \
        || sce_gate_cannot_run "${bin} reports '${have}', expected revision ${short} — reinstall with: ${hint}"
    printf '%s' "$bin"
}

# Run one validator in one workspace, and report what it reported.
#
# The tool collapses every failure into exit 1. Measured 2026-08-12 against the
# pinned binary: a missing `mnemosyne.toml`, a `--paths` value outside the
# workspace and an unknown flag all exit 1, exactly as a genuine unbound
# citation does. A status therefore does not carry a cause, and a gate that
# names one is stating something it did not measure — which is not a wording
# problem, because the author is the one who reads it. This gate did exactly
# that: when the mnemosyne pin was raised and the binary was not yet installed
# under the new revision's path, the run ended with "a staged file carries a
# citation whose binding does not hold". The citations were fine.
#
# So the verdict is left to the only party that measured it. The tool's own
# output is surfaced instead of discarded, and this gate says what it knows:
# which workspace, which validator, which status.
#
# `$BIN` is resolved by the caller, in a shell that can act on the failure. It
# used to be resolved here, per workspace, inside a command substitution inside
# a subshell — where `sce_gate_fail` ends the substitution and nothing else, so
# the empty expansion ran as a command and its 127 arrived as an author's fault.
sce_citation_run() {
    local ws="$1" out rc
    shift
    [[ -n "${BIN:-}" ]] \
        || sce_gate_fail "internal: ${ws}: \`$1\` was reached before the validator was resolved"
    out="$( cd "$SCE_REPO_ROOT/$ws" && "$BIN" "$@" 2>&1 )" && rc=0 || rc=$?
    if (( rc == 0 )); then
        return 0
    fi
    printf '%s\n' "$out" >&2
    sce_gate_fail "${ws}: \`$1\` exited ${rc} — its own report is above"
}

# Whether what the ledger in the directory `$1` claims of the tree holds: every
# cite of it in the paths it enrols names a section that binds the file, and every
# section that expects code or a test is bound to some.
sce_ledger_code_refs() {
    local BIN
    BIN="$(sce_citation_binary)"
    sce_citation_run "$1" validate-code-refs
    sce_gate_step "${1##*/}: its bindings and the tree's cites agree"
}
