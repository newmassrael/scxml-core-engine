#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cbor-pin.yml
#
# Every backend's CBOR encode still writes the bytes the pin holds
# (docs/adr/0101, Landing order step 0 and section 8.3).
#
# scripts/capture_cbor_pin.sh builds the seven backends' CBOR drivers, has each
# decode and encode again every value tests/forge/cbor_pin/cases.json states,
# and holds every case tests/forge/cbor_pin/captured.json already pins: a byte
# that moved on any backend fails the run and leaves the file as it was. The
# one thing it writes is a case the file does not pin yet, and pinning one is
# an author's act: whoever adds a case to cases.json runs
# `bx --action capture-cbor-pin` and commits the captured.json it wrote. So a
# run here that changes the file found a case nobody pinned, and fails as a
# moved byte does.
#
# The file is compared with what it held before the run rather than with a
# commit, so the gate reads no commit and a checkout with an edit of its own
# is judged on that edit; on a lane the two are the same file.
#
# Until 2026-12-16 the landing queue ran the action in its derive (`[land]`
# of bx.toml), which put 14 to 32 minutes of this check on every landing whose
# change reached it. It is a check, never a derivation: it rewrites no pinned
# case. It is `ci_only`, and cbor-pin.yml runs it after landing.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

PIN="tests/forge/cbor_pin/captured.json"
BEFORE="$(mktemp)"
sce_gate_on_exit "rm -f '$BEFORE'"
cp "$PIN" "$BEFORE" || sce_gate_cannot_run "$PIN is not readable"

sce_gate_step "capturing every backend's CBOR bytes for the pinned values"
scripts/capture_cbor_pin.sh \
    || sce_gate_fail "a backend's CBOR driver failed, or moved a pinned byte (its output is above)"

if ! cmp -s "$BEFORE" "$PIN"; then
    diff -u "$BEFORE" "$PIN" | sed -n '1,60p' >&2 || true
    sce_gate_fail "the capture wrote $PIN: cases.json states a case it does not pin. Run \`bx --action capture-cbor-pin\` and commit what it writes"
fi
sce_gate_step "every pinned CBOR byte is what each of the seven backends writes"
