#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: sce-rust-runtime-no-std.yml
#
# no_std MCU-target mirror (sce-rust-runtime-no-std.yml).
#
# `clippy` only lints the host target with default features, so it never
# sees the `heapless`-sized types the runtime selects without its `std`
# feature — a regression
# that compiles on host but breaks the bare-metal build (a reintroduced
# `std::*` import, an alloc-coupled emission, or a no_std-only clippy lint
# like result_large_err) slips every host-target gate and surfaces only on
# the cloud no_std workflow. This mirrors that workflow: build + clippy the
# runtime for thumbv7em, then generate and compile the allocator-free probe
# machines. Both MCU targets, and the llvm-tools the size and stack readers
# fall back on, are part of the Rust release's declaration
# (`[platform.linux.tools.rust]` in bx.toml), so the gate checks them and adds
# nothing; a machine without one ends the gate as "could not run" rather than
# skipping it (`sce_gate_require_rust_target` in lib.sh).

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

CODEGEN="$(sce_gate_codegen)"

sce_gate_require_rust_target thumbv7em-none-eabihf

# The bare-metal profile is the runtime without its `std` feature
# (docs/adr/0053): no features at all.
part_runtime() {
    sce_gate_step "no_std runtime build + clippy"
    sce_gate_tested -- cargo build -p sce-rust-runtime --no-default-features \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "no_std runtime build"
    sce_gate_tested -- cargo clippy --keep-going -p sce-rust-runtime --no-default-features \
        --target=thumbv7em-none-eabihf -- --cap-lints warn \
        || sce_gate_fail "no_std runtime clippy"
}

# The one JSON text writer (docs/adr/0163, D13) is `no_std` with no heap. The
# runtime's bare-metal profile does not hold it (only `std` asks for it), so it
# is built for the target on its own, without its `alloc` feature: a writer
# that a device's codec or reply calls has no path into `std` or an allocator.
part_json_text() {
    sce_gate_step "no_std JSON text writer build + clippy"
    sce_gate_tested -- cargo build -p sce-json-text --target=thumbv7em-none-eabihf \
        || sce_gate_fail "no_std JSON text writer build"
    sce_gate_tested -- cargo clippy --keep-going -p sce-json-text --target=thumbv7em-none-eabihf -- --cap-lints warn \
        || sce_gate_fail "no_std JSON text writer clippy"
}

# The `std` profile with none of the features that add to it (docs/adr/0053):
# no `http-send`, so no BasicHTTP processor, no `macrostep-diagnostics`, and
# no `log`, so no facade under the `sce_log_*!` macros.
# Every other build of the runtime in this repository has both, through
# `default` or through the workspace's union, so a `cfg` that only this build
# reads — the refusal of a BasicHTTP send, the bound without its report on a
# host — is compiled, linted and run nowhere else. The tests that read the
# refusal (`a_basic_http_send_needs_the_http_send_feature`,
# `helpers::send`'s `supported_send_types`) run their other half here. So does
# the take step of a test component (`test-component`, docs/SCE_TEST_PROFILE.md
# §4.4): the workspace's union turns it on for the crates that compile test
# components, and only here is the runtime built without it, where
# `microstep_algorithms`'s `a_build_without_the_test_component_feature` holds
# that the machine a microstep drives has no take step to call. So does the
# half of `the_runtime_logs_only_with_the_log_feature` without the runtime's
# `log` feature: the `sce_log_*!` macros then write nothing and evaluate
# none of their arguments.
part_std_lints() {
    sce_gate_step "std runtime without http-send or the macrostep report: clippy"
    sce_gate_tested -- cargo clippy --keep-going -p sce-rust-runtime --no-default-features --features std \
        --all-targets -- --cap-lints warn \
        || sce_gate_fail "std runtime without http-send, clippy"
}
part_std_tests() {
    sce_gate_step "std runtime without http-send or the macrostep report: tests"
    sce_gate_tested -- cargo test -p sce-rust-runtime --no-default-features --features std \
        ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} \
        || sce_gate_fail "std runtime without http-send, tests"
}

# The forge runtime on a target whose atomics are loads and stores alone (ARMv6-M). The queue algorithms
# need compare-and-swap, swap or fetch-add, which that target does not have, so a queue module that needs
# one must be absent there and not fail inside: a consumer that builds the runtime with no default features
# for thumbv6m (a firmware codec crate) found out from its own CI, after a pin moved, that `queue::hazard`
# was compiled on every target. thumbv7em, the target above, has the compare-and-swap and cannot show it.
part_no_read_modify_write() {
    sce_gate_step "forge runtime, no read-modify-write atomics (thumbv6m)"
    sce_gate_require_rust_target thumbv6m-none-eabi
    sce_gate_tested -- cargo build -p sce-forge-runtime --no-default-features --target=thumbv6m-none-eabi \
        || sce_gate_fail "forge runtime build for thumbv6m"
    sce_gate_tested -- cargo clippy --keep-going -p sce-forge-runtime --no-default-features --target=thumbv6m-none-eabi -- --cap-lints warn \
        || sce_gate_fail "forge runtime clippy for thumbv6m"
}

part_allocator_free_probe() {
    sce_gate_step "allocator-free probe machine"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-build/src \
        sce-build/tests/fixtures/no_std/parallel_history_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "no_std probe generation"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/nostd-build/src sce-build/tests/fixtures/no_std/parallel_history_probe.scxml" \
        -- cargo build --manifest-path backends/rust/probes/nostd-build/Cargo.toml \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "no_std probe compile"
}

# The native-action probe: a machine whose `<sce:action>` lowers to a
# host call has to compile under no_std on the MCU target too. CI ran
# this and the gate did not, so the push-time check was the weaker of
# the two — the asymmetry `hook_ci_parity` exists to catch, and the one
# it could not see: both sides spell the step `cargo build
# --manifest-path ...`, and which source was generated into that crate
# is not a token the extractor compares.
part_native_action_probe() {
    sce_gate_step "native-action probe (no_std thumb)"
    NATIVE_ACTION_OUT="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$NATIVE_ACTION_OUT'"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir "$NATIVE_ACTION_OUT" \
        sce-build/tests/fixtures/event_schema/statechart_native_action.scxml >/dev/null 2>&1 \
        || sce_gate_fail "native-action probe generation"
    cp "$NATIVE_ACTION_OUT/statechart_native_action_sm.rs" \
        backends/rust/probes/nostd-build/src/parallel_history_probe_sm.rs \
        || sce_gate_fail "native-action probe staging"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir target/native-action-probe sce-build/tests/fixtures/event_schema/statechart_native_action.scxml" \
        --first "cp target/native-action-probe/statechart_native_action_sm.rs backends/rust/probes/nostd-build/src/parallel_history_probe_sm.rs" \
        -- cargo build --manifest-path backends/rust/probes/nostd-build/Cargo.toml \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "native-action probe compile"
}

# The composed-payload probe: a machine that reads a payload of lists of
# records that hold lists of texts, and takes a list whole into a variable,
# holds every one of them in `BoundedList<T, N, SceStorage>`,
# `SceString<N, SceStorage>` and `SceBytes<N, SceStorage>`, its storage the
# `Inline` a machine generated with no deployment declares, which never
# allocates (docs/adr/0086, sections 7.4 and 16.3). The host tests run where an allocator is, so only this build shows that
# the generated machine names no `Vec` and no `String`. A crate of its own, so
# the steps that stage other machines into `nostd-build` cannot replace it.
part_composed_payload_probe() {
    sce_gate_step "composed-payload probe (no_std thumb)"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-composed/src \
        sce-build/tests/fixtures/static_datamodel/static_composed_payload.scxml >/dev/null 2>&1 \
        || sce_gate_fail "composed-payload probe generation"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/nostd-composed/src sce-build/tests/fixtures/static_datamodel/static_composed_payload.scxml" \
        -- cargo build --manifest-path backends/rust/probes/nostd-composed/Cargo.toml \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "composed-payload probe compile"
}

# The delay probe: a machine whose states keep deadlines computed by a
# `delayexpr` (docs/adr/0134). A count joined to its unit is computed from the
# count, and a delay that joins texts is written into a buffer on the stack the
# build sizes, so the machine names no `format!` and no `String`; only this
# build, which has no allocator, shows that. A crate of its own, as the
# composed-payload probe's is, so the steps that stage other machines into
# `nostd-build` cannot replace it.
part_delay_probe() {
    sce_gate_step "delay probe (no_std thumb)"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-delay/src \
        sce-build/tests/fixtures/no_std/session_deadline_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "delay probe generation"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/nostd-delay/src sce-build/tests/fixtures/no_std/session_deadline_probe.scxml" \
        -- cargo build --manifest-path backends/rust/probes/nostd-delay/Cargo.toml \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "delay probe compile"
}

# One workspace holding a bare-metal crate and an application crate, as a
# downstream workspace does (docs/adr/0053). Cargo builds one runtime for both
# with the union of their features; when `no_std` refused `http-send`, this
# host check stopped at the runtime although each crate built alone, and the
# application crate reads the macrostep report, which a removing feature
# (`no_macrostep_diagnostics`, now the additive `macrostep-diagnostics`) took
# away from the whole build. The
# bare-metal crate holds the `--no-std` emission generated here (the
# portable-emit machine), so the host check is also the single-emit
# portability gate on the std side (the bytes-field `E0433: cannot find
# heapless in sce_rust_runtime` regression), and the thumb build of that crate
# alone is the same gate on the bare-metal side and proves no feature of the
# application crate leaks into it.
part_one_workspace() {
    sce_gate_step "one workspace, an MCU crate and an AP crate (std host + MCU thumb)"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/portable-emit/src \
        sce-build/tests/fixtures/no_std/portable_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "portability probe generation"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/portable-emit/src sce-build/tests/fixtures/no_std/portable_probe.scxml" \
        -- cargo check --manifest-path backends/rust/probes/feature-unification/Cargo.toml --workspace \
        || sce_gate_fail "MCU and AP crates in one host build"
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/portable-emit/src sce-build/tests/fixtures/no_std/portable_probe.scxml" \
        -- cargo build --manifest-path backends/rust/probes/feature-unification/Cargo.toml \
        -p sce-feature-unification-mcu --target=thumbv7em-none-eabihf \
        || sce_gate_fail "MCU crate alone, bare-metal runtime, thumb"
}

# Per-machine event-queue sizing: a `<scxml sce:capacity="2">` machine must
# size its no_std queues to depth 2, not the crate-global depth-64 default.
# The const size assertion catches a silent revert of the per-machine
# `StatePolicy::EventQueue` to the bare (depth-64) form — which a plain
# compile gate misses, since the bare form still compiles. This is the
# downstream MCU SRAM blocker class.
generate_queue_size_probe() {
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-queue-size/machine/src \
        sce-build/tests/fixtures/no_std/event_queue_capacity_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "queue-size probe generation"
}
part_queue_size() {
    sce_gate_step "per-machine event-queue sizing"
    generate_queue_size_probe
    sce_gate_tested \
        --first "target/debug/sce-codegen --workspace-root . generate -l rust --no-std --output-dir backends/rust/probes/nostd-queue-size/machine/src sce-build/tests/fixtures/no_std/event_queue_capacity_probe.scxml" \
        -- cargo build --manifest-path backends/rust/probes/nostd-queue-size/Cargo.toml \
        --target=thumbv7em-none-eabihf \
        || sce_gate_fail "queue-size gate — const size assertion"
}

# What the engine COSTS an MCU image, which every step above this line is
# blind to. They ask whether generated code compiles without an allocator; a
# generic function that nothing instantiates compiles fine and weighs nothing,
# so `Engine<P>` had never been monomorphised for an MCU target in this
# repository at all — `nm` on the probe rlib returns zero engine symbols.
#
# The consequence was measured from outside on 2026-08-21: a bare-metal
# consumer reported `Engine<..>::run_main_event_loop` growing 60-198 bytes per
# instantiation across two SCE pins, multiplied by the five machines its image
# holds, and no gate here could confirm or deny a byte of it. Their firmware
# was the only witness in existence.
#
# `nostd-footprint` is a staticlib that actually drives an engine, so the code
# exists and can be weighed. Appendix D runs once per program over a document's
# tables (docs/adr/0064), so the algorithm's code carries no machine's name, and
# weighing the symbols that do would read the algorithm moving into the shared
# core as a shrink. The instrument links one machine and then two different
# ones, and holds three figures, each in BOTH directions (a drop is a failure
# too: the probe's first shape emitted LLVM bitcode and `nm` saw nothing, which
# a one-sided gate would have called green forever):
#
#   1. what one more machine costs — the image of two minus the image of one,
#      `.text` plus `.rodata`: the figure a consumer multiplies by its machines;
#   2. what the program pays once — the shared core's `.text`, by module path;
#   3. that the core is not instantiated per machine — no core symbol carries a
#      probe machine's type;
#   4. that a program pays for the Appendix D features its documents use
#      (docs/adr/0066): the procedures only a `<history>` or a `<parallel>`
#      reaches are linked when the first machine uses both, and absent from a
#      third configuration, `plain-documents`, whose two machines use neither.
part_footprint() {
    sce_gate_step "MCU footprint budget (what a machine costs, what the core costs)"
    # Regenerated here rather than trusted: the native-action probe stages a
    # DIFFERENT machine into this same path, so whichever ran last decides what
    # the probe crate is. The instrument names `ParallelHistoryProbePolicy`, and
    # the second machine is the queue-size probe's.
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-build/src \
        sce-build/tests/fixtures/no_std/parallel_history_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "footprint probe generation"
    generate_queue_size_probe
    # The first machine of the `plain-documents` configuration: neither a `<history>` nor a
    # `<parallel>` (docs/adr/0066, decision 4).
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-footprint/plain-machine/src \
        sce-build/tests/fixtures/no_std/plain_footprint_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "footprint probe generation (plain documents)"
    sce_gate_parts diagnostics_on diagnostics_off plain_documents compiled_documents log_seam
}

FOOTPRINT_LIB="backends/rust/probes/nostd-footprint/target/thumbv7em-none-eabihf/release/libsce_nostd_footprint_probe.a"
FOOTPRINT_BUDGET="backends/rust/probes/nostd-footprint/footprint.budget"
# shellcheck source=/dev/null
source "$FOOTPRINT_BUDGET"

# A section-size reader for ARM objects: binutils for ARM when the machine has
# it, else LLVM's, from the release's llvm-tools as the disassembler below is.
sce_footprint_size_tool() {
    if command -v arm-none-eabi-size >/dev/null 2>&1; then
        command -v arm-none-eabi-size
        return
    fi
    sce_gate_rust_llvm_tool llvm-size
}

# Build the probe with the features given and print its `.text` plus `.rodata`.
sce_footprint_image() {
    local label="$1"; shift
    cargo build --release --manifest-path backends/rust/probes/nostd-footprint/Cargo.toml \
        --target=thumbv7em-none-eabihf "$@" >&2 \
        || sce_gate_fail "footprint probe compile ($label)"
    [[ -f "$FOOTPRINT_LIB" ]] \
        || sce_gate_fail "footprint probe produced no staticlib at $FOOTPRINT_LIB ($label)"
    local tool
    tool="$(sce_footprint_size_tool)"
    [[ -n "$tool" ]] || sce_gate_fail "no ARM size reader: arm-none-eabi-size, or llvm-size from the llvm-tools the Rust release is declared with"
    "$tool" -A -d "$FOOTPRINT_LIB" 2>/dev/null |
        awk '$1 ~ /^\.(text|rodata)/ { s += $2 } END { printf "%d\n", s }'
}

# The shared core's code symbols, `size name` in decimal, one per line — the
# one selection the sum, the floor and the breakdown read. A core symbol is one
# whose own path starts in a core module; a machine's implementation of the
# core's trait names the trait inside its `<.. as ..>` and is not one.
#
# `-t d` rather than converting hex in awk: `strtonum` is a GNU extension, and
# this machine's /usr/bin/awk is mawk. Measured the hard way — the gate was
# written and verified on a build host where awk is gawk, and the first push it
# guarded died with `function strtonum never defined` after every earlier gate
# had passed. Letting nm print decimal needs no awk dialect.
sce_footprint_core_symbols() {
    nm --print-size --size-sort -t d -C "$FOOTPRINT_LIB" 2>/dev/null |
        awk -v core="$CORE_SYMBOLS" \
            '$3 ~ /^[tTwW]$/ { name = substr($0, index($0, $4)); if (name ~ core) print $2 + 0, name }'
}

# The code symbols the image links whose demangled names the extended regular expression $1 matches
# whole, one name per line: the procedures only a `<history>` or a `<parallel>` reaches
# (FEATURE_PROCEDURE_PATTERN), and the general and the row walk's (GENERAL_WALK_PATTERN,
# ROW_WALK_PATTERN).
sce_footprint_linked() {
    nm -C "$FOOTPRINT_LIB" 2>/dev/null |
        awk -v pattern="^${1}\$" \
            '$2 ~ /^[tTwW]$/ { name = substr($0, index($0, $3)); if (name ~ pattern) print name }' |
        sort -u
}

# Whether the image links the feature procedures as its documents decide (docs/adr/0066): every
# one of them when a document uses both features (`linked`), none when no document uses either
# (`absent`). Held both ways for the reason every figure here is: a check that only ever finds
# nothing would pass on an instrument that stopped seeing.
sce_footprint_features() {
    local label="$1" expected="$2"
    local linked name missing=()
    linked="$(sce_footprint_linked "$FEATURE_PROCEDURE_PATTERN")"
    case "$expected" in
        linked)
            for name in $FEATURE_PROCEDURES; do
                grep -qx "sce_rust_runtime::helpers::microstep::$name" <<<"$linked" \
                    || missing+=("$name")
            done
            if (( ${#missing[@]} > 0 )); then
                printf '  [nostd-mcu] %s: not linked, though a document uses its feature: %s\n' \
                    "$label" "${missing[*]}" >&2
                printf '  [nostd-mcu] a renamed procedure, or a module FEATURE_PROCEDURES no longer names.\n' >&2
                sce_gate_fail "MCU feature procedures not seen ($label)"
            fi
            ;;
        absent)
            if [[ -n "$linked" ]]; then
                printf '  [nostd-mcu] %s: linked, though no document uses its feature:\n' "$label" >&2
                printf '%s\n' "$linked" >&2
                printf '  [nostd-mcu] the core reaches a feature only through the tables of a document that\n' >&2
                printf '  [nostd-mcu] uses it (docs/adr/0066); a direct call is the whole feature in every program.\n' >&2
                sce_gate_fail "MCU feature code in a program that uses no feature ($label)"
            fi
            ;;
    esac
    printf '  [nostd-mcu] %-16s feature procedures %s\n' "$label:" "$expected"
}

# Whether the image links the walks as its documents decide (docs/adr/0125): the row walk always,
# since every configuration links a document that fixes its microsteps' sets; the general walk's
# two procedures when a document does not (`linked`), and nothing of the general walk when every
# document does (`absent`). Held both ways, for the reason the features are.
sce_footprint_walks() {
    local label="$1" expected="$2"
    local linked name missing=()
    linked="$(sce_footprint_linked "$ROW_WALK_PATTERN")"
    for name in $ROW_WALK_PROCEDURES; do
        grep -qx "sce_rust_runtime::helpers::microstep::$name" <<<"$linked" \
            || missing+=("$name")
    done
    if (( ${#missing[@]} > 0 )); then
        printf '  [nostd-mcu] %s: the row walk is not linked, though a document fixes its sets: %s\n' \
            "$label" "${missing[*]}" >&2
        printf '  [nostd-mcu] a renamed procedure, or a module ROW_WALK_PROCEDURES no longer names.\n' >&2
        sce_gate_fail "MCU row walk not seen ($label)"
    fi
    linked="$(sce_footprint_linked "$GENERAL_WALK_PATTERN")"
    case "$expected" in
        linked)
            for name in $GENERAL_WALK_PROCEDURES; do
                grep -qx "sce_rust_runtime::helpers::microstep::$name" <<<"$linked" \
                    || missing+=("$name")
            done
            if (( ${#missing[@]} > 0 )); then
                printf '  [nostd-mcu] %s: the general walk is not linked, though a document needs it: %s\n' \
                    "$label" "${missing[*]}" >&2
                printf '  [nostd-mcu] a renamed procedure, or a module GENERAL_WALK_PROCEDURES no longer names.\n' >&2
                sce_gate_fail "MCU general walk not seen ($label)"
            fi
            ;;
        absent)
            if [[ -n "$linked" ]]; then
                printf '  [nostd-mcu] %s: the general walk is linked, though every document fixes its sets:\n' \
                    "$label" >&2
                printf '%s\n' "$linked" >&2
                printf '  [nostd-mcu] the core reaches the general walk only through the tables of a document\n' >&2
                printf '  [nostd-mcu] that carries it (docs/adr/0125); a direct call is the whole walk in every program.\n' >&2
                sce_gate_fail "MCU general walk in a program whose documents fix their sets ($label)"
            fi
            ;;
    esac
    printf '  [nostd-mcu] %-16s general walk %s, row walk linked\n' "$label:" "$expected"
}

# One configuration: the image with one machine, then with two, and the core
# read off the second, where it is a function of its own rather than inlined
# into the only caller. Each figure held to its budget in both directions.
sce_footprint_weigh() {
    local label="$1" machine_budget="$2" core_budget="$3" features="$4" general_walk="$5"
    local stack_roots="$6" stack_budget="$7"; shift 7
    local one two machine core_syms core_total typed lo hi
    one="$(sce_footprint_image "$label, one machine" "$@")"
    two="$(sce_footprint_image "$label, two machines" "$@" --features second-machine)"
    sce_footprint_features "$label" "$features"
    sce_footprint_walks "$label" "$general_walk"
    machine=$(( two - one ))
    read -r core_syms core_total < <(
        sce_footprint_core_symbols | awk '{ n++; s += $1 } END { printf "%d %d\n", n, s }'
    )
    typed="$(sce_footprint_core_symbols | grep -cE "$MACHINE_TYPES" || true)"

    if (( core_syms < MIN_CORE_SYMBOLS )); then
        printf '  [nostd-mcu] %s: found %d core symbol(s) matching %s, floor is %d\n' \
            "$label" "$core_syms" "$CORE_SYMBOLS" "$MIN_CORE_SYMBOLS" >&2
        printf '  [nostd-mcu] the instrument is not measuring the core — a moved module,\n' >&2
        printf '  [nostd-mcu] a bitcode staticlib, or a driver that stopped driving.\n' >&2
        printf '  [nostd-mcu] running %s; the budget was measured with %s\n' \
            "$(rustc --version)" "$MEASURED_WITH" >&2
        sce_gate_fail "MCU footprint instrument is blind ($label)"
    fi
    if (( typed > 0 )); then
        printf '  [nostd-mcu] %s: core symbol(s) instantiated for a machine:\n' "$label" >&2
        sce_footprint_core_symbols | grep -E "$MACHINE_TYPES" >&2
        printf '  [nostd-mcu] the core is compiled once for every program (docs/adr/0064);\n' >&2
        printf '  [nostd-mcu] a generic parameter added back to it is a copy per machine.\n' >&2
        sce_gate_fail "MCU core instantiated per machine ($label)"
    fi

    printf '  [nostd-mcu] %-16s images %d / %d byte(s)\n' "$label:" "$one" "$two"
    lo=$(( machine_budget - TOLERANCE_BYTES ))
    hi=$(( machine_budget + TOLERANCE_BYTES ))
    printf '  [nostd-mcu] %-16s one more machine %5d byte(s) (budget %d, band %d..%d)\n' \
        "$label:" "$machine" "$machine_budget" "$lo" "$hi"
    if (( machine > hi || machine < lo )); then
        printf '  [nostd-mcu] running %s; the budget was measured with %s\n' \
            "$(rustc --version)" "$MEASURED_WITH" >&2
        printf '  [nostd-mcu] re-pin the budget in %s if the change is meant, and say\n' \
            "$FOOTPRINT_BUDGET" >&2
        printf '  [nostd-mcu] in the commit message what the bytes bought.\n' >&2
        sce_gate_fail "MCU cost of a machine outside its budget ($label)"
    fi

    lo=$(( core_budget - TOLERANCE_BYTES ))
    hi=$(( core_budget + TOLERANCE_BYTES ))
    printf '  [nostd-mcu] %-16s shared core      %5d byte(s) over %2d symbol(s) (budget %d, band %d..%d)\n' \
        "$label:" "$core_total" "$core_syms" "$core_budget" "$lo" "$hi"
    if (( core_total > hi || core_total < lo )); then
        printf '  [nostd-mcu] per-symbol breakdown (bytes, symbol):\n' >&2
        sce_footprint_core_symbols >&2
        printf '  [nostd-mcu] running %s; the budget was measured with %s\n' \
            "$(rustc --version)" "$MEASURED_WITH" >&2
        printf '  [nostd-mcu] re-pin the budget in %s if the change is meant, and say\n' \
            "$FOOTPRINT_BUDGET" >&2
        printf '  [nostd-mcu] in the commit message what the bytes bought.\n' >&2
        sce_gate_fail "MCU shared core outside its budget ($label)"
    fi

    sce_footprint_stack "$label" "$stack_roots" "$stack_budget"
}

# A disassembler for ARM Thumb: binutils for ARM when the machine has it, else LLVM's, from the
# llvm-tools component the Rust release is declared with.
sce_stack_objdump() {
    if command -v arm-none-eabi-objdump >/dev/null 2>&1; then
        command -v arm-none-eabi-objdump
        return
    fi
    sce_gate_rust_llvm_tool llvm-objdump
}

# The stack of the deepest call chain the engine drives, which `.text` cannot say: a change can
# make a frame larger and leave the code where it was. The number is static (tools/mcu_stack):
# each function's frame from its prologue, and the largest sum along the calls of the object.
# What is not static is stated in the budget and printed, not assumed silently. Held in BOTH
# directions, for the reason the footprint is: a number that falls without a reason means the
# instrument stopped seeing.
sce_footprint_stack() {
    local label="$1" stack_roots="$2" stack_budget="$3"
    local objdump disassembly lo hi bytes report
    objdump="$(sce_stack_objdump)"
    [[ -n "$objdump" ]] \
        || sce_gate_fail "no ARM disassembler: arm-none-eabi-objdump, or llvm-objdump from the llvm-tools the Rust release is declared with"
    disassembly="$(mktemp)"
    sce_gate_on_exit "rm -f '$disassembly'"
    "$objdump" -d -r -C --no-show-raw-insn "$FOOTPRINT_LIB" >"$disassembly" 2>/dev/null \
        || sce_gate_fail "stack disassembly ($label)"

    local roots=() recursion=() assume=() dispatch=()
    local item
    for item in $stack_roots; do roots+=(--root "$item"); done
    for item in $STACK_RECURSION; do recursion+=(--recursion "$item"); done
    for item in $STACK_ASSUME; do assume+=(--assume "$item"); done
    # Split with `read`, not by an unquoted expansion: the patterns hold `?` and `[`, which the
    # shell would otherwise take as a glob against the files of the working directory.
    local dyn_items=()
    read -r -a dyn_items <<<"$STACK_DYN"
    for item in "${dyn_items[@]}"; do dispatch+=(--dyn "$item"); done

    # `${recursion[@]+...}`: the list is empty while no walk recurses, and an empty array is an
    # unbound variable to `set -u` on a bash older than 4.4.
    report="$(python3 tools/mcu_stack/worst_case_stack.py "$disassembly" \
        "${roots[@]}" ${recursion[@]+"${recursion[@]}"} "${assume[@]}" "${dispatch[@]}" \
        --dyn-complete "$STACK_DYN_COMPLETE" \
        --indirect "$STACK_INDIRECT_BYTES" \
        --root-frame-max "$STACK_ROOT_FRAME_BYTES" \
        --min-functions "$STACK_MIN_FUNCTIONS" --report)" \
        || sce_gate_fail "worst-case stack could not be computed ($label)"
    # The last line is the worst root's number; the lines above it are each root's chain.
    bytes="$(printf '%s\n' "$report" | awk '/^worst-case-stack / { print $2 }')"
    [[ "$bytes" =~ ^[0-9]+$ ]] \
        || sce_gate_fail "worst-case stack gave no number ($label)"

    lo=$(( stack_budget - STACK_TOLERANCE_BYTES ))
    hi=$(( stack_budget + STACK_TOLERANCE_BYTES ))
    printf '  [nostd-mcu] %-16s worst-case stack %5d byte(s) (budget %d, band %d..%d; static, %s assumed)\n' \
        "$label:" "$bytes" "$stack_budget" "$lo" "$hi" \
        "fmt $STACK_ASSUME, host callbacks $STACK_INDIRECT_BYTES B"

    if (( bytes > hi || bytes < lo )); then
        printf '  [nostd-mcu] each root and the chain that sets it (frame bytes in brackets):\n' >&2
        printf '%s\n' "$report" >&2
        printf '  [nostd-mcu] running %s; the budget was measured with %s\n' \
            "$(rustc --version)" "$MEASURED_WITH" >&2
        printf '  [nostd-mcu] re-pin its stack budget in %s if the change is meant, and say in the\n' \
            "$FOOTPRINT_BUDGET" >&2
        printf '  [nostd-mcu] commit message what the stack bought.\n' >&2
        sce_gate_fail "MCU worst-case stack outside its budget ($label)"
    fi
}

# With the macrostep report, which a bare-metal crate asks for by naming the
# runtime's `macrostep-diagnostics`, then as a bare-metal crate that asks for
# no feature builds it (docs/adr/0053). Both builds are weighed: a feature
# nothing builds is one that stops compiling and nobody finds out until a
# consumer sets it.
part_diagnostics_on() {
    sce_footprint_weigh "diagnostics on" "$MACHINE_BYTES" "$CORE_BYTES" linked linked \
        "$STACK_ROOTS" "$STACK_BYTES" --features macrostep-diagnostics
}
part_diagnostics_off() {
    sce_footprint_weigh "diagnostics off" "$MACHINE_BYTES_NO_DIAGNOSTICS" "$CORE_BYTES_NO_DIAGNOSTICS" \
        linked linked "$STACK_ROOTS" "$STACK_BYTES"
}
# A program none of whose documents has a `<history>` or a `<parallel>`, built as a bare-metal
# crate that asks for no feature builds it: the shape of a consumer whose machines are flat or
# nested compound states, which pays for neither feature (docs/adr/0066, decision 4), and, as both
# its documents fix their microsteps' sets, for no general walk (docs/adr/0125).
part_plain_documents() {
    sce_footprint_weigh "plain documents" "$MACHINE_BYTES_PLAIN" "$CORE_BYTES_PLAIN" absent absent \
        "$STACK_ROOTS_PLAIN" "$STACK_BYTES_PLAIN" --no-default-features --features plain-documents
}

# A program whose documents are of the compiled class (docs/adr/0159), weighed in its two forms on the
# same documents and the same calls: each machine as `Engine` over its tables, then each as its own
# transition body. The first machine is the session the differential test drives in both forms
# (tests/integration/static_class/reactive_session.scxml), the second a link machine of the class.
# Each form's image of one machine, what one more machine costs and the stack of its deepest call are
# held to budgets of their own, the tables form must link the engine (or the instrument does not see
# it) and the compiled form must link nothing of it, and the compiled form may cost no more than the
# tables form on any of the three: printing a machine as its body is taken where it is no worse on
# every axis the probe weighs.

# One form of the compiled documents: its images of one and two machines (the second enabled by the
# feature it is given), whether it links the engine as the form says, and its stack. Prints `one machine` and `one more` for the comparison.
sce_footprint_form() {
    local label="$1" image_budget="$2" machine_budget="$3" engine="$4" stack_roots="$5" stack_budget="$6"
    local second="$7"
    shift 7
    local one two machine linked lo hi
    one="$(sce_footprint_image "$label, one machine" "$@")"
    two="$(sce_footprint_image "$label, two machines" "$@" --features "$second")"
    machine=$(( two - one ))
    linked="$(sce_footprint_linked "$ENGINE_SYMBOL_PATTERN")"
    case "$engine" in
        linked)
            [[ -n "$linked" ]] || sce_gate_fail "MCU instrument does not see the engine of the tables form ($label)"
            ;;
        absent)
            if [[ -n "$linked" ]]; then
                printf '  [nostd-mcu] %s: links the engine, though every machine is its own body:\n' "$label" >&2
                printf '%s\n' "$linked" >&2
                sce_gate_fail "MCU compiled form links the engine ($label)"
            fi
            ;;
    esac
    printf '  [nostd-mcu] %-26s engine %s; images %d / %d byte(s)\n' "$label:" "$engine" "$one" "$two" >&2
    printf '  [nostd-mcu] %-26s one machine %6d byte(s) (budget %d), one more machine %5d byte(s) (budget %d)\n' \
        "$label:" "$one" "$image_budget" "$machine" "$machine_budget" >&2
    sce_footprint_stack "$label" "$stack_roots" "$stack_budget" >&2
    for pair in "$one:$image_budget:one machine" "$machine:$machine_budget:one more machine"; do
        IFS=: read -r bytes budget what <<<"$pair"
        lo=$(( budget - TOLERANCE_BYTES ))
        hi=$(( budget + TOLERANCE_BYTES ))
        if (( bytes > hi || bytes < lo )); then
            printf '  [nostd-mcu] running %s; the budget was measured with %s\n' \
                "$(rustc --version)" "$MEASURED_WITH" >&2
            printf '  [nostd-mcu] re-pin the budget in %s if the change is meant, and say\n' \
                "$FOOTPRINT_BUDGET" >&2
            printf '  [nostd-mcu] in the commit message what the bytes bought.\n' >&2
            sce_gate_fail "MCU $what outside its budget ($label: $bytes, band $lo..$hi)"
        fi
    done
    printf '%d %d\n' "$one" "$machine"
}

part_compiled_documents() {
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-footprint/compiled-machine/src \
        tests/integration/static_class/reactive_session.scxml >/dev/null 2>&1 \
        || sce_gate_fail "footprint probe generation (compiled documents)"
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate \
        -l rust --no-std --output-dir backends/rust/probes/nostd-footprint/compiled-second/src \
        sce-build/tests/fixtures/no_std/compiled_link_probe.scxml >/dev/null 2>&1 \
        || sce_gate_fail "footprint probe generation (compiled documents, second machine)"

    read -r tables_one tables_machine < <(
        sce_footprint_form "compiled documents, tables" "$IMAGE_BYTES_COMPILED_TABLES" \
            "$MACHINE_BYTES_COMPILED_TABLES" linked "$STACK_ROOTS_COMPILED_TABLES" \
            "$STACK_BYTES_COMPILED_TABLES" compiled-second-machine --no-default-features --features compiled-documents
    ) || sce_gate_fail "MCU compiled documents, tables form"
    read -r compiled_one compiled_machine < <(
        sce_footprint_form "compiled documents, bodies" "$IMAGE_BYTES_COMPILED_FORM" \
            "$MACHINE_BYTES_COMPILED_FORM" absent "$STACK_ROOTS_COMPILED_FORM" \
            "$STACK_BYTES_COMPILED_FORM" compiled-second-machine --no-default-features --features compiled-form
    ) || sce_gate_fail "MCU compiled documents, compiled form"
    [[ "$tables_one$compiled_one" =~ ^[0-9]+$ ]] || sce_gate_fail "MCU compiled documents gave no figure"
    (( STACK_BYTES_COMPILED_FORM <= STACK_BYTES_COMPILED_TABLES )) \
        || sce_gate_fail "MCU compiled form pinned at a deeper stack than the tables form"
    (( compiled_one <= tables_one && compiled_machine <= tables_machine )) \
        || sce_gate_fail "MCU compiled form larger than the tables form (one machine $compiled_one against $tables_one, one more $compiled_machine against $tables_machine)"
    printf '  [nostd-mcu] compiled documents:        bodies save %d byte(s) of one machine, %d of each machine more\n' \
        "$(( tables_one - compiled_one ))" "$(( tables_machine - compiled_machine ))"
}

# The runtime's log records (docs/adr/0244): a record is an event's number, its
# level and its values, handed to a sink, and only the runtime's `log` feature
# writes it as text, through the template of its event. So an image that asks
# for no feature, and one that installs a sink and so pays for every record the
# engine makes, must hold no template and none of the formatting the text would
# need. A template is found by its longest run of literal text in the image's
# bytes, and formatting by a symbol of `core::fmt`. The image with `log` is the
# control: it installs a logger, without which the facade's level stays `Off`
# and the optimiser drops every record, and it must hold every template and link
# formatting, or the reading finds nothing anywhere and proves nothing.
LOG_CATALOG="backends/rust/runtime/sce-runtime.log-catalog.json"
# How many of the catalog's templates the image holds, and of how many.
sce_log_templates_held() {
    python3 - "$LOG_CATALOG" "$FOOTPRINT_LIB" <<'PY'
import json
import sys

catalog = json.load(open(sys.argv[1], encoding="utf-8"))
image = open(sys.argv[2], "rb").read()
held = 0
for event in catalog["events"]:
    text, runs, run, at = event["template"], [], "", 0
    while at < len(text):
        if text.startswith("{{", at) or text.startswith("}}", at):
            run += text[at]
            at += 2
        elif text.startswith("{}", at):
            runs.append(run)
            run = ""
            at += 2
        else:
            run += text[at]
            at += 1
    runs.append(run)
    if max(runs, key=len).encode("utf-8") in image:
        held += 1
print(held, len(catalog["events"]))
PY
}
# The defined symbols of `core::fmt` the image links, but the impls of
# `compiler_builtins` for its own integers (`u256`, `i256`): the toolchain puts
# that crate whole into every staticlib, so they are in an image that makes no
# record and say nothing of one.
sce_log_formatting() {
    nm -C --defined-only "$FOOTPRINT_LIB" 2>/dev/null \
        | awk '/core::fmt::/ && !/<compiler_builtins::/ { n++ } END { print n + 0 }' || true
}
sce_log_image() {
    local label="$1"; shift
    local bytes held total formatting
    bytes="$(sce_footprint_image "log seam, $label" "$@")"
    read -r held total < <(sce_log_templates_held) \
        || sce_gate_fail "log seam: the catalog could not be read ($label)"
    formatting="$(sce_log_formatting)"
    printf '  [nostd-mcu] log seam, %-10s %d byte(s), %d of %d template(s), %d core::fmt symbol(s)\n' \
        "$label:" "$bytes" "$held" "$total" "$formatting" >&2
    echo "$bytes $held $total $formatting"
}
part_log_seam() {
    sce_gate_step "log seam (no template and no formatting without the log feature)"
    read -r plain_bytes plain_held log_total plain_fmt < <(sce_log_image "no sink") \
        || sce_gate_fail "log seam, no sink"
    read -r sink_bytes sink_held _ sink_fmt < <(sce_log_image "a sink" --features log-sink) \
        || sce_gate_fail "log seam, a sink"
    read -r _ facade_held _ facade_fmt < <(sce_log_image "log" --features log-facade) \
        || sce_gate_fail "log seam, log"
    (( log_total > 0 && facade_held == log_total && facade_fmt > 0 )) \
        || sce_gate_fail "log seam: the image with \`log\` holds $facade_held of $log_total templates and $facade_fmt core::fmt symbols; the reading is blind"
    (( plain_held == 0 && plain_fmt == 0 )) \
        || sce_gate_fail "log seam: the image with no sink holds $plain_held template(s) and $plain_fmt core::fmt symbol(s) (nm -C --defined-only $FOOTPRINT_LIB names them)"
    (( sink_held == 0 && sink_fmt == 0 )) \
        || sce_gate_fail "log seam: the image with a sink holds $sink_held template(s) and $sink_fmt core::fmt symbol(s); a record reaches it as text"
    printf '  [nostd-mcu] log seam: a sink costs %d byte(s)\n' "$(( sink_bytes - plain_bytes ))"
}

# The frame of a codec's lent decode on the target, which the engine's stack
# above does not reach: a bare-metal client measured a put's `decode_into` at
# 1,416 bytes while its group read its lists into locals, and the decode now
# builds each list where its arm holds it (docs/adr/0065 §6, amendment of
# 2026-11-05). The probe decodes four committed goldens (a chain whose kinds
# decide the arm, a bare entry's placed chain, two lists of one count, a lent
# reply whose variant's arm holds a body) and encodes the reply, and an entry
# of it from a byte body its sender walks, and the script refuses a frame on
# any of their chains that is not shorter than one inline list, a length the
# probe computes for the target (docs/adr/0077 §7, note of 2026-11-05). An
# encode's one call through a walker is stated to the reader, with no
# allowance for it (docs/adr/0204, decision 8). It also refuses an owned
# projection of the chain codec or the paired one that reaches the
# bounds-check panic, which a list's walk by value whose drop indexes its
# slots puts there (docs/adr/0180, D2), once a control has shown the reading
# finds that call. It also weighs a message of many chains, which it generates
# with a build's lists, against the figures of the probe's `message.budget`
# (docs/adr/0225, D7, eleventh amendment). The same script with `--at <rev>`
# records the frames of an earlier commit's goldens.
part_codec_frames() {
    sce_gate_step "codec frames, projections and a message's weight (no whole inline list in a frame, no bounds check in an owned projection, no loop of a chain its build does not name)"
    scripts/codec_frame_probe.sh \
        || sce_gate_fail "a codec decode's or encode's frame holds a whole inline list, an owned projection reaches a bounds check, or a message of many chains weighs other than its budget"
}

# The stack tool's own cases: a trait object's call is followed into every
# implementation it may reach, which is what the stack above rests on, and a
# refused callee is found below a root, a panic entry point among them.
part_stack_tool() {
    python3 -m unittest discover -s tools/mcu_stack/tests -q \
        || sce_gate_fail "worst-case stack tool cases"
}

sce_gate_parts runtime json_text std_lints std_tests no_read_modify_write \
    allocator_free_probe native_action_probe composed_payload_probe delay_probe \
    one_workspace queue_size footprint codec_frames stack_tool
