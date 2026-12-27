#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: forge-conformance.yml
#
# Rust arm of the forge conformance suite (forge-conformance.yml).
#
# `--release` is not incidental: the numerical conformance vectors are
# compared against optimised floating-point output, which is what ships.
# `workspace-tests` runs the workspace in debug and cannot stand in for it.
# The separate profile costs a one-time release build; afterwards it is
# incremental — near-zero on a push that does not touch the crate, which is
# most of them.
#
# Every target of `sce-forge-conformance` runs, not only the numerical one.
# The codec round-trip tests beside it moved out of `sce-forge-runtime` with
# the build script that generates their fixtures, and until then this gate
# named `--test numerical_conformance` alone while `workspace-tests` builds
# without `alloc` — so no lane ran them at all.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
source "$SCE_REPO_ROOT/scripts/lib/module_tests.sh"

# The queue arm's stress runs write the histories they recorded here, in the
# JSON form every backend writes (SCE Protocol-Synthesis RFC §synth-5-P,
# verification layer 2). They are judged below by the command the other
# backends' histories are judged by, so no backend is judged by a checker of
# its own. Under `target/`, emptied first: a file left from an earlier run
# would be judged in place of one this run did not write.
QUEUE_HISTORIES="$SCE_REPO_ROOT/target/queue-histories/rust"
rm -rf "$QUEUE_HISTORIES"
mkdir -p "$QUEUE_HISTORIES"

# The broadcast log's runs are written and judged the same way (RFC §synth-5-S,
# ADR 0062
# section 6, layer 3), in a directory of their own so that each command is
# handed only the histories of its own kind.
BROADCAST_HISTORIES="$SCE_REPO_ROOT/target/broadcast-histories/rust"
rm -rf "$BROADCAST_HISTORIES"
mkdir -p "$BROADCAST_HISTORIES"

part_conformance() {
    sce_gate_tested -- cargo test --release -p sce-forge-conformance --features alloc ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} \
        || sce_gate_fail "Rust forge conformance"
}

# What the runtimes do under the optimiser, judged by the generator's own
# checkers: the queue's and the broadcast log's runs on real threads, the
# maintained circuit of a view and the rest of `sce-rust-generator-judged`,
# a package of its own because its tests link the generator (docs/adr/0245).
part_judged() {
    sce_gate_tested -- env SCE_QUEUE_HISTORY_DIR="$QUEUE_HISTORIES" \
        SCE_BROADCAST_HISTORY_DIR="$BROADCAST_HISTORIES" \
        cargo test --release -p sce-rust-generator-judged ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} \
        || sce_gate_fail "Rust runtimes judged by the generator"
    sce_gate_parts queue_histories broadcast_histories
}

# Ten shapes are recorded (four Lamport capacities and six SCQ shapes). A glob
# that matched nothing would hand the command a literal pattern and fail, but a
# run that recorded three of ten would pass, so the count is held as well.
part_queue_histories() {
    shopt -s nullglob
    queue_histories=("$QUEUE_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#queue_histories[@]} >= 10 )) \
        || sce_gate_fail "Rust queue histories: ${#queue_histories[@]} written, expected at least 10"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-queue-history "${queue_histories[@]}" \
        || sce_gate_fail "Rust queue histories are not linearizable"
}

# Five shapes are recorded (two and four slots, readers opened at the oldest, at
# the head and at the first entry). The count is held for the reason the queue's is.
part_broadcast_histories() {
    shopt -s nullglob
    broadcast_histories=("$BROADCAST_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#broadcast_histories[@]} >= 5 )) \
        || sce_gate_fail "Rust broadcast-log histories: ${#broadcast_histories[@]} written, expected at least 5"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-broadcast-history "${broadcast_histories[@]}" \
        || sce_gate_fail "Rust broadcast-log histories are not linearizable"
}

# The queue runtime's loom models (SCE Protocol-Synthesis RFC §synth-5-P,
# verification layer 3). They build only under `--cfg loom` and the target is
# `test = false`, so no other lane reaches them; this is the one that does.
# The cfg goes in as a cargo `--config`, not RUSTFLAGS, so this line and the
# casefiles `an_spsc_queue_orders_every_slot_hand_over.cases` and
# `an_scq_queue_orders_every_index_hand_over.cases` spell one command each,
# and `target/loom` keeps the cfg from invalidating the release build above.
part_loom_models() {
    sce_gate_tested -- cargo test --release -p sce-forge-runtime --target-dir target/loom \
        --config 'build.rustflags=["--cfg","loom"]' ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} \
        --test loom_queue_spsc --test loom_queue_scq --test loom_queue_lscq \
        --test loom_queue_lscq_race --test loom_queue_locked --test loom_queue_wait \
        --test loom_broadcast_log --test loom_broadcast_log_narrow \
        || sce_gate_fail "Rust forge queue and broadcast-log loom models"
}

# The Rust runtime's bounded inbox queue under loom (docs/adr/0147, D5): the
# models beside the queue in `backends/rust/runtime/src/inbox/ring.rs`, built
# through the `test = false` target `loom_inbox_ring` under the same cfg and in
# the same target directory as the forge queues' above, and the command the
# casefile `a_bounded_inbox_ring_orders_every_slot_hand_over_rust.cases` spells.
# The GenMC lane reads C, so this is what checks the Rust ring's atomics.
part_loom_inbox() {
    sce_gate_tested -- cargo test --release -p sce-rust-runtime --target-dir target/loom \
        --config 'build.rustflags=["--cfg","loom"]' \
        --test loom_inbox_ring \
        || sce_gate_fail "Rust bounded inbox queue loom models"
}

# The session pool's locks, stop flags and reader's mark under loom (docs/adr/0115,
# D13; docs/adr/0116, D5; docs/adr/0113, D4 and D6): the models `loom_models` of
# `backends/rust/mesh/src/pool.rs`, which are among the crate's unit tests,
# since the pool is no file of its own, and are run by name
# under the same cfg and in the same target directory as the ring's above: the
# command the casefile `a_session_pool_decides_its_stop_with_its_table_held_rust.cases`
# spells. A name no test answers to would pass with nothing run, so each model
# the module declares is held to have passed (scripts/lib/module_tests.sh).
part_loom_pool() {
    pool_loom_log="$(mktemp)"
    sce_gate_on_exit "rm -f '$pool_loom_log'"
    sce_gate_tested --log "$pool_loom_log" -- cargo test --release -p sce-rust-mesh --target-dir target/loom \
        --config 'build.rustflags=["--cfg","loom"]' \
        --lib pool::tests::loom_models \
        || sce_gate_fail "Rust session pool loom models"
    sce_gate_module_tests_passed "$pool_loom_log" backends/rust/mesh/src/pool.rs pool::tests::loom_models
}

# The queue runtime under Miri and ThreadSanitizer (RFC §synth-5-P,
# verification layer 5). Both need a nightly, and a floating `nightly` would
# turn an unrelated compiler regression into a red here at a time nobody chose,
# so the date is pinned. Moving it is one edit; it is the date on which both
# tools were last run against `queue_threads` and the unit tests and found
# able to see a weakened release store (the SPSC producer's, measured
# 2026-10-09: Miri reports the race as undefined behaviour and ThreadSanitizer
# as a data race, the process exiting non-zero while the test prints `ok`).
# What neither sees is a lost or duplicated element, which is layers 2 and 3.
# The date itself is in `scripts/lib/queue_sanitizer.sh`, which a mutation
# casefile reads too, so that the gate and the casefile cannot disagree.
#
# The toolchain is the declared one, with Miri and rust-src
# (`[platform.linux.tools.rust-nightly]` in bx.toml), found where its
# declaration puts it; this gate installs nothing (`sce_gate_require_rust` in
# lib.sh says why). Its `bin/` goes first on PATH for the commands below and
# for none above, so cargo, cargo-miri and rustc are the nightly's own.
source "$SCE_REPO_ROOT/scripts/lib/queue_sanitizer.sh"
part_nightly() {
    sce_gate_step "queue runtime under Miri and ThreadSanitizer"
    sce_gate_require_rust "$QUEUE_SANITIZER_NIGHTLY"
    NIGHTLY_PATH="$SCE_GATE_RUST_BIN:$PATH"
    sce_gate_parts miri_queue miri_queue_threads miri_broadcast miri_broadcast_threads \
        miri_hooks miri_codec_lists miri_codec_table miri_list_by_value tsan_queue_threads
}
part_miri_queue() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime --lib queue:: \
        || sce_gate_fail "Rust forge queue unit tests under Miri"
}
# Several seeds, because Miri's weak-memory emulation picks which store a load
# sees from the seed and one seed explores one choice.
part_miri_queue_threads() {
    sce_gate_tested -- env MIRIFLAGS="-Zmiri-many-seeds=0..8" \
        PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime \
        --test queue_threads \
        || sce_gate_fail "Rust forge queue threads under Miri"
}
# The bounded broadcast log (ADR 0062 section 6, layer 5), under Miri alone. Every
# access to one of its slots is an atomic one, so ThreadSanitizer has no plain
# access to find a race on and would report nothing about a weakened order: it is
# not run on the log, and the header of `broadcast_log_threads.rs` says why. Miri
# is, with the same pinned nightly and several seeds for the same reason. Which
# weakened orders it sees is measured and recorded in the ADR ("What the thread
# tests under Miri establish"); this runs the unmodified runtime and fails on an
# undefined access or a broken contract, not on a mutant. The filter is not
# `broadcast_log::`: the algorithm is written once in `broadcast_log_core`, over the
# width of the stamp, and the filter must reach its unit tests and the narrow row's
# as well as the 64-bit alias's.
part_miri_broadcast() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime --lib broadcast_log \
        || sce_gate_fail "Rust forge broadcast log unit tests under Miri"
}
part_miri_broadcast_threads() {
    sce_gate_tested -- env MIRIFLAGS="-Zmiri-many-seeds=0..8" \
        PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime \
        --test broadcast_log_threads \
        || sce_gate_fail "Rust forge broadcast log threads under Miri"
}
# The engine's dispatch of a policy's hooks (docs/adr/0131), under Miri with the
# same pinned nightly. A hook is handed the policy and the engine's state, two
# fields borrowed apart; the dispatch that handed it a `&mut` of the policy
# beside a `&mut` of the whole engine was undefined behaviour Miri reports on
# the first entry of every machine, and `cargo test` passes it. Here because
# this gate is the one that holds the nightly with Miri, and its trigger
# (`backends/rust/**`) covers the runtime the test reads.
part_miri_hooks() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-rust-runtime \
        --test a_hook_borrows_the_policy_and_the_engine_state_apart \
        || sce_gate_fail "Rust engine hook dispatch under Miri"
}
# The lists a profile holds a codec's list in (the language's list, docs/adr/0180
# D2), as the codec runtime pushes into them, removes from them and projects
# them, under Miri with the same pinned nightly: an entry moved as its bytes is
# dropped exactly once on every path, a projection that stops part way among
# them, held aligned, and keeps the provenance of what it borrows, or Miri
# reports the access. `cargo test` sees a double drop only where a test counts
# drops, and a misaligned or provenance-less read not at all.
part_miri_codec_lists() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime \
        --features alloc --lib held_list:: \
        || sce_gate_fail "Rust forge codec lists under Miri"
}
# The interpreter over a codec's table (docs/adr/0180, D8): its unit tests,
# over tables and `#[repr(C)]` types written by hand, read and write a value
# through raw places at the offsets its table states. Every row form, a refusal
# at every row, a list's entry refused mid-read in each storage and a read in
# place over a value that owns heap storage run under Miri with the same pinned
# nightly, which reports a place read out of bounds, uninitialised or dropped
# twice that `cargo test` passes.
part_miri_codec_table() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-forge-runtime \
        --features alloc --lib table:: \
        || sce_gate_fail "Rust forge codec table interpreter under Miri"
}
# A list taken by value, in each storage, walked from either end and dropped
# with elements left: the inline walk reads each slot by its position past the
# slots' address, which `cargo test` cannot see read twice, read uninitialised
# or dropped twice where no test counts it. A codec's owned projection drops
# such a walk when an entry's projection fails.
part_miri_list_by_value() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo miri test -p sce-portable-bytes \
        --features alloc --lib taken_by_value \
        || sce_gate_fail "Rust bounded list taken by value under Miri"
}
# `-Zbuild-std` because ThreadSanitizer needs the standard library
# instrumented too, or every use of a std lock or channel reads as a race. Its
# own target directory, so the flag does not invalidate the ordinary build.
part_tsan_queue_threads() {
    sce_gate_tested -- env PATH="$NIGHTLY_PATH" cargo test -Zbuild-std \
        --target x86_64-unknown-linux-gnu --target-dir target/tsan \
        --config 'build.rustflags=["-Zsanitizer=thread"]' \
        -p sce-forge-runtime --test queue_threads \
        || sce_gate_fail "Rust forge queue threads under ThreadSanitizer"
}

sce_gate_parts conformance judged loom_models loom_inbox loom_pool nightly
