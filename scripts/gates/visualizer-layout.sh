#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: deploy-visualizer.yml
#
# The diagram's geometry, judged without a browser.
#
# ## Why there is anything to judge
#
# A rendered diagram is not bytes a test can diff, and that has been taken to
# mean the visualizer cannot be checked at all. The LAYOUT behind it is data:
# node boxes, bend points, label rectangles. Every defect this gate exists for
# was found in those numbers and none of them had a test:
#
#   - ELK's routes were deleted 23 lines after being stored, so the branch
#     consuming them was unreachable — and had rotted into `M NaN NaN`
#   - a container ELK sized was shrunk afterwards, stranding two edges 20px
#     outside it
#   - a cross-hierarchy route arrived in an ancestor's coordinate frame and
#     drew 753px from the states it joins
#   - collapsing a compound left eight edges touching nothing, because the
#     edges redirected to the collapsed ancestor were never given to ELK
#
# ## What it asserts, and what it only reports
#
# ⭐ INVARIANTS fail the gate. They are not matters of degree: an edge that
# does not reach its states, a label with no coordinate, two unrelated states
# sharing area, a node the layout never placed. Each is a drawing that is
# wrong rather than crowded.
#
# The crowding numbers are REPORTED, not asserted. Their thresholds
# ("within 24px over a 25px run") were chosen because a label is about that
# tall, and nobody has checked that a diagram scoring better on them reads
# better to a person. A gate that failed on them would be enforcing a number
# whose meaning is unestablished — see web/visualizer/LAYOUT_MEASUREMENT.md,
# which also records the axis this measurement structurally cannot see.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The measurements run the visualizer module `visualizer-wasm` built, so they
# run it on the node its SDK ships (`sce_gate_emscripten_node` says why).
sce_gate_emscripten_node \
    || sce_gate_cannot_run "the layout measurement runs the visualizer on the node its emscripten SDK ships, and no active SDK names one"
NODE="$SCE_GATE_EMSCRIPTEN_NODE"
sce_gate_step "node: $("$NODE" --version) ($NODE)"

[[ -f web/visualizer/vendor/elkjs/elk.bundled.js ]] \
    || sce_gate_cannot_run "the vendored layout engine is missing; nothing can be laid out"

[[ -f web/visualizer/visualizer.js ]] \
    || sce_gate_cannot_run "the engine WASM glue is missing, so the Rust structure has nothing to be compared against"

[[ -f web/visualizer/wasm/sce_build.js ]] \
    || sce_gate_cannot_run "the codegen WASM (visualizer-wasm builds it) is missing, so no document can be turned into the structure the page draws"

# The fixtures, and the reason each one is here, live beside the measurement
# in a file of their own.
#
# ⚠ An earlier version DERIVED them — every tracked `.scxml`, largest first.
# That reads like this repository's own discipline and was wrong for a reason
# the registry's self-test stated better than this comment could: it made the
# gate's inputs the whole repository while the workflow running it watches
# only `web/visualizer/**`, so a commit touching a document elsewhere would be
# told this lane judges it and the lane would never run. The list is pinned,
# and `fixtures.txt` carries what that costs.
FIXTURE_LIST="web/visualizer/measure/fixtures.txt"
[[ -f "$FIXTURE_LIST" ]] || sce_gate_fail "$FIXTURE_LIST is missing; there is nothing to draw"

mapfile -t FIXTURES < <(grep -vE '^\s*(#|$)' "$FIXTURE_LIST")

if [[ ${#FIXTURES[@]} -eq 0 ]]; then
    sce_gate_fail \
        "$FIXTURE_LIST names no document.
  An empty fixture list is not a clean result: it is a gate that measures nothing
  and reports success, which is the failure this whole measurement exists to catch."
fi

# Every one must exist. A renamed fixture would otherwise shrink the
# population silently, one document at a time.
missing=0
for f in "${FIXTURES[@]}"; do
    [[ -f "$f" ]] || { printf 'ERROR: fixture not in the tree: %s\n' "$f" >&2; missing=$((missing + 1)); }
done
[[ $missing -eq 0 ]] || sce_gate_fail \
    "$missing fixture(s) named in $FIXTURE_LIST are not in the tree; the list owes an update"

printf 'visualizer-layout: %d fixture(s)\n' "${#FIXTURES[@]}"

part_census() {
    "$NODE" web/visualizer/measure/census.js "${FIXTURES[@]}" \
        || sce_gate_fail "the layout census reported a broken drawing; its output above names which"
}

# The interaction half. Everything above is one frame — the layout as first
# computed — and a gesture is where geometry changes, which is where every
# defect in the header came from. The first fixture is the nested `<parallel>`
# one; a flat document exercises neither the collapse redirect nor container
# sizing, so it is taken from the list rather than chosen here.
part_interaction() {
    "$NODE" web/visualizer/measure/interaction.js "${FIXTURES[0]}" \
        || sce_gate_fail "the drawing did not survive a drag or a collapse; its output above names which"
}

# The marks half: an author's `sce:unresolved` / `sce:assumed` and a
# transition's `sce:req` must reach the element drawn for them. A mark
# that is dropped does not fail to draw — the element is drawn plain, which
# reads as "nothing open here" — so it is asserted rather than looked at.
part_marks() {
    "$NODE" web/visualizer/measure/marks.js \
        || sce_gate_fail "a mark the document carries did not reach the element drawn for it; its output above names which"
}

# The stress half: the same gestures, but MANY of them, in a seeded random
# order, over every fixture.
#
# ⚠ It exists because the probe above performs one drag and one collapse in a
# fixed order, and a reader does not. Its first run found ELK routes ending 16
# to 18px short of a state on every seed it tried — always just after a
# collapse, which is a sequence no fixed-order probe reaches.
#
# ⚠⚠ The operation count is deliberately modest here. Sixty operations over
# ten documents takes ~33s against this gate's ~6s, and a gate nobody wants to
# wait for is one that gets skipped. `SCE_STRESS_OPS` raises it for a hunt,
# and `SCE_STRESS_SEED` replays exactly what failed — per document, so
# narrowing a run to one fixture reproduces the same sequence.
# ⚠⚠⚠ The SEED IS PINNED here, and that is the important line.
#
# Left to itself the probe seeds from the clock, which explores more — and
# makes a red non-reproducible. A gate that fails on a sequence the next run
# does not generate is flaky in the way this repository has been bitten by
# before: the second run is green, the red is filed as noise, and the defect
# stays. Pinned, this lane is a regression fence: the same twenty-five
# gestures per document, every run, and a red is always replayable.
#
# ⭐ Exploring is still worth doing — it is how the 16-to-18px routes were
# found — but deliberately, not as a lottery inside a gate:
#     for s in $(seq 1 20); do SCE_STRESS_SEED=$s SCE_STRESS_OPS=60 \
#         node web/visualizer/measure/stress.js || break; done
# A seed that finds something belongs here, as another pinned run.
part_stress() {
    SCE_STRESS_SEED="${SCE_STRESS_SEED:-20260918}" \
    SCE_STRESS_OPS="${SCE_STRESS_OPS:-25}" \
        "$NODE" web/visualizer/measure/stress.js \
        || sce_gate_fail "the drawing did not survive a run of random gestures; its output above names the seed to replay"
}

# The structure half. The GUI draws what `sce_build::gui_structure` builds from
# the Rust model while the C++ engine runs the machine, and the live highlight
# joins the two by state id and by (source, sourceIndex). A difference neither
# declared nor explained lights the wrong state or arrow; the declared ones, and
# why each is right, are in the script.
STRUCTURE_LIST="web/visualizer/measure/structure-fixtures.txt"
part_structure() {
    [[ -f "$STRUCTURE_LIST" ]] || sce_gate_fail "$STRUCTURE_LIST is missing; there is nothing to compare"
    mapfile -t STRUCTURES < <(grep -vE '^\s*(#|$)' "$STRUCTURE_LIST")
    [[ ${#STRUCTURES[@]} -gt 0 ]] \
        || sce_gate_fail "$STRUCTURE_LIST names no document; an empty comparison is not a clean one"
    "$NODE" web/visualizer/measure/structure-parity.js "${STRUCTURES[@]}" \
        || sce_gate_fail "the Rust structure and the C++ engine's disagree beyond what is declared; its output above names where"
}

# The scenario half. A `sce-static` statechart reaches the browser's Interpreter
# by being lowered in the codegen WASM first, and every other lane that replays
# the scenario corpus runs a native binary. This runs the pair the page runs —
# the lowering as the page calls it, on the engine as the page loads it — on the
# scenarios every backend replays, so a change that broke only the browser's path
# is not left to a person who opens the page. What the runner cannot replay (time,
# a dispatcher, a host) is skipped by name and counted, and the replayed count has
# a floor.
#
# ⚠ It needs the engine built from THIS tree. A `web/visualizer/visualizer.wasm`
# left from an earlier build failed five of the 31 scenarios it replays (measured
# 2026-10-13, an engine 64 commits behind), for the engine's age and not for the
# lowering; the lane builds the engine in the step before this gate.
part_scenarios() {
    "$NODE" web/visualizer/measure/scenario-replay.js \
        || sce_gate_fail "the browser's Interpreter disagrees with the scenarios every backend replays; its output above names which"
}

sce_gate_parts census interaction marks stress structure scenarios
