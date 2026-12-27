#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-isolation.yml
#
# Every commit of the change set changes what a formal check says by itself, with
# nothing beside it but documents, and names its reason in a bullet
# `- Spec: <why>` (docs/adr/0115, D11), so that no check is made to pass by
# changing the check. And a premise the seams manifest takes on trust at the head
# of a range is one its base took: that list only shrinks (docs/adr/0238, D3).
#
# The judge is `sce-codegen formal isolation` (docs/adr/0146, order step 5), the
# command a consumer runs over its own commits. Its own checks are its unit
# tests, which the Rust lanes run.
#
# The gate reads commits and not the tree: the ranges
# it judges are the ones the runner hands it (`SCE_GATE_CHANGE_RANGES`), which
# a push's plan carries to its unit (`--change-set`, `commits: ["CHANGES"]` in
# the registry) and the lane resolves from the last run that reached a verdict.
# The push hook and the lane therefore judge the same commits by one command.
# Handed no range (`--all`, or slugs alone), there is no commit to judge: the
# entry says so (`nothing_to_judge_without`), so a selection leaves the gate out
# and a run that names it skips, which a landing counts as could not run.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

sce_gate_requires_subject
read -r -a RANGES <<<"$SCE_GATE_CHANGE_RANGES"

# The generator `codegen-build` left, which the registry names as this gate's
# dependency. It runs here and in no image, so the libxml2 it is linked with is
# this machine's: the package libxml2-dev, which the entry asks bx for. Asked
# before the generator is looked for: that search takes a given one that does not
# start for one of other sources, and builds another.
if [[ -z "${LIBXML2:-}" ]] && ! pkg-config --exists libxml-2.0 2>/dev/null; then
    sce_gate_cannot_run "this machine has no libxml2 that pkg-config finds (libxml-2.0), which sce-codegen is linked with. A build machine has it as the package libxml2-dev, one of the packages bx.toml declares for [platform.linux]; anywhere else: apt-get install libxml2-dev pkg-config, or brew install libxml2 pkg-config (README.md)"
fi
# What the unit's account names is one figure, so the gate says what it is made
# of: this line, and the one the judge tells of its own parts.
started=$SECONDS
codegen="$(sce_gate_codegen)" \
    || sce_gate_fail "could not provide sce-codegen, which judges the commits"
found=$SECONDS
status=0
"$codegen" formal isolation "${RANGES[@]}" || status=$?
printf 'formal-isolation: %d s to have the generator, %d s for its judgement\n' \
    "$((found - started))" "$((SECONDS - found))"
case "$status" in
    0) ;;
    20) sce_gate_cannot_run "the commits of ${RANGES[*]} could not be read: is the history there?" ;;
    *) sce_gate_fail "a commit changes what a check says beside what it judges, or gives no reason (docs/adr/0115, D11), or the candidate takes a premise on trust its base does not (docs/adr/0238, D3)" ;;
esac
