#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The stack frame of a codec's lent `decode_into`, and of a reply's encode, on
# an MCU target, measured on a stable toolchain
# (backends/rust/probes/nostd-codec-frame).
#
# A bare-metal client measured a put's `decode_into` frame at 1,416 bytes on
# thumbv7em: the decode read a group's lists into locals and built the arm
# from them, so the frame held a copy of each inline list and more for each
# move (docs/adr/0065 §6, amendment of 2026-11-05). The decode now builds each
# list where the arm holds it. After that the client's worst static path still
# joined a lent reply decode and an encode of about 1.5 KB each (docs/adr/0077
# §7, note of 2026-11-05), so a reply's decode and its encode are read too.
# This script reads what those claims rest on.
#
# It stages the committed codec goldens into the probe, builds the probe's
# staticlib for thumbv7em-none-eabihf at the client's profile (opt-level s,
# lto), disassembles it, and reads each entry point's frame from its prologue
# (`push`, `vpush`, `sub sp`) with `tools/mcu_stack/worst_case_stack.py`, the
# reader the MCU footprint gate uses. For each of the nine entry points it
# prints its own frame, the worst-case stack of the chain below it, and every
# frame on that chain, and it refuses any of those frames that is not shorter
# than one inline list of the codec. The length of a list is the probe's own
# number: each `SCE_CODEC_FRAME_<SHAPE>_LIST` symbol is that many bytes, read
# with `nm --print-size`.
#
# An encode writes a byte string from a run its sender may walk
# (`FrameRun::walked`, docs/adr/0204), through a `&dyn RunWalk`: a call with
# no callee in the disassembly. The stack below it is read all the same, with
# no allowance guessed for it. The runtime makes that call in one function,
# and the script states what it reaches (`--dyn`, the WALKED list below): every
# `RunWalk::each` of the image, which hands each slice back to that write. The
# probe holds a walker of its own, a chain of chunks, and encodes through it
# (`sce_codec_frame_reply_walked_encode`), so the call has an implementation
# to be followed into. A call through a pointer that the list does not state
# still fails the run, naming its function.
#
# Two more entry points take a lent value into an owned one, the chain codec's
# and the paired one's (`sce_codec_frame_<shape>_try_into_owned`). Each walks
# a list by value and, where an entry does not fit, stops and drops the
# entries it did not reach; a walk whose drop indexes its slots puts the
# bounds-check panic in every such projection (docs/adr/0180, D2). The script
# reads every call they reach with the same reader (`--refuse-callee`) and
# refuses one that reaches `core::panicking::panic_bounds_check` or a slice's
# index failure, once a control that indexes a slice
# (`sce_codec_frame_control_index`) has shown the reading finds that call.
#
# Four more read the views of the bodies set (`sce_codec_frame_bodies_*_decode`,
# docs/adr/0225, D7, fourth amendment of 2026-12-20): over each of two entry
# codecs, a chain that reads a body by a codec and one that reads none, all
# handed one hook. They are read for the image's symbols, not their stacks:
# the chains over each entry codec are walked by one instance of the runtime's
# walker for the hook, two in all, beside one judgement of an admission and one
# read of a body out of the walk for the set's bodies, and the bytes of the
# walks and the judgement are printed. Two more read the chains that read a
# body handed a hook whose body hooks are empty, as a consumer's are
# (`sce_codec_frame_bodies_*_quiet_decode`, fifth amendment of 2026-12-20): the
# image holds no read of a body generic over that hook. The crate is built a
# second time at the profile a consumer builds its x86_64 image at (fat LTO,
# opt-level 3), read for the same instances, and both images' bytes by section
# and the relocations of their read-only data are printed, the data of the
# chains' site rules held to none.
#
# Two more read the chains that read a body by the document's own set, an
# admission the read names as a type (`sce_codec_frame_bodies_*_by_document_decode`,
# `ByDocument`, docs/adr/0225, D7, ninth amendment): the chains over each
# entry codec are walked by one instance of the straight read and by no
# instance of the walker, and neither entry point reaches the walker or the
# judgement of a set, which the reads handed `Quiet` reach.
#
# Every walk out of line of the x86_64 image is read for its loop besides
# (docs/adr/0225, D7, thirteenth amendment): its code calls the judgement of an
# entry, or the rank of one, at one place, so the loop stands in it once. A
# state of the loop that the first turn alone finds as it is makes the compiler
# take that turn out of it, and the walk holds the read, the judgement and the
# show of an entry twice.
#
# Sixteen more read the chains of the walks set
# (`sce_codec_frame_walks_*_decode`, fifth amendment of 2026-12-20), the
# shapes a consumer's chains take: two entry codecs whose header holds an
# identity, a mark and an encoding whose 0b11 is reserved; twelve chains over
# the first and four over the second, which hands each entry one input; most
# reading no body and some reading one, some keeping entries in slots, one
# noting a kind and one held to a law. Each is handed a hook that reads each
# entry's header and body and stores them, as a consumer's admission observer
# does, and whose `BodyHook`s are empty. Of the twelve, two keep the body of the
# stamp as its view, one keeps the body of the origin, and nine keep none; the
# script holds that the twelve are walked by one instance of the walker, as they
# are where no view keeps a body: which bodies a view keeps, and where, is data
# its read hands the walk (docs/adr/0225, D7, amendment of 2026-12-25). The four
# are handed an input, so each names a walk of its own, and it holds them to
# one instance each. It holds that the image holds
# no read of a body generic over that hook either, and prints, at both
# profiles, each instance of the walker, the admission's judgement, the
# known entry's answer and the reads and judgements of a body, with its bytes.
# Three more read one chain that knows one identity
# (`sce_codec_frame_sole_*_decode`, docs/adr/0173, decision 4, amendment of
# 2026-12-25): by the walker, by the straight read out of line, and by the site
# of a chain its build names, which no golden holds one of and which reads the
# chain's one last entry in place and any other frame by that straight read
# (docs/adr/0225, D7, fifteenth amendment). The last two reach no walker and no
# judgement of a set, and both the straight read out of line, and the three are
# printed among the walks.
#
# Two more read one message of many chains, the shape of a consumer's image
# (`sce_codec_frame_message_*_decode`, docs/adr/0225, D7, eleventh amendment):
# one dispatch over eight codecs of the walks set, each with a table of
# identities of its own, two on the build's hot path, one with the last entry of
# its chain read in place and five cold. No golden is generated with a build's lists, so the
# script generates this set from `documents/` of the probe, by the generator of
# these sources (`scripts/lib/sce_codegen.sh`). One reads by the document's own
# set and one by the walker its sites share. The script holds the chains to one
# walk out of line in each, what the read by the document holds in place to one
# entry for each chain the build names, and the bytes of its reads, its walk and
# its judgement of a body to the figures of the probe's `message.budget`, in
# both directions and at both profiles.
#
# With `SCE_PROBE_DUMP=1` it prints the disassembly of each of those
# functions at both profiles too, each between a line `=== SCE_PROBE_DUMP
# BEGIN <profile> <name> ===` and its `END` line, on stdout.
#
# No root may reach a panic at all (docs/adr/0219, D5). A stop of the runtime
# for a fact no type states (a proven index read, a counted walk, a walked
# run's write) panics only where debug assertions are on, and the probe is
# built for release, so every root the script reads is followed for a call of
# any panic entry point and refused where it finds one: the decodes, the
# encodes, the writes of a gated list, the projections, and an algorithm
# (`sce_codec_frame_algorithm_bytes_equal`, the committed
# `algorithm_bytes_equal` golden staged as the codecs are), whose loop reads
# two indexes the interval analysis proved in range. The same control shows
# that reading finds a panic where there is one.
#
# Whether a proven read is a call is the build's optimization level's to
# decide (docs/adr/0219, D4 as amended); what the probe holds is that none of
# the algorithm's reads can stop (D7). The generated Rust compares each index
# with the length of the slice it reads in `usize`, so the release build that
# copies the read removes its bounds test, and the algorithm's root must reach
# no stop of the runtime (`sce_forge_runtime::stop::`), the call a bounds test
# of a proven read makes where it stays. A control that reads a slice by
# `proven::at` at an index nothing bounds
# (`sce_codec_frame_control_proven_read`) must reach that stop, so a reading
# that finds none proves something.
#
# The disassembler is binutils for ARM (`arm-none-eabi-objdump`) when the
# machine has it, else LLVM's `llvm-objdump` from the `llvm-tools` the Rust
# release is declared with, and the symbol reader the `nm` beside it (`arm-none-eabi-nm`,
# `llvm-nm`), else the host's `nm`. The script prints which it used.
#
# Usage (from the repository root):
#   scripts/codec_frame_probe.sh            measure the goldens of the tree, and
#                                           refuse a frame that holds a list, a
#                                           projection that reaches a bounds
#                                           check, a root that reaches a panic,
#                                           an algorithm whose proven read can
#                                           stop, or a message of many chains
#                                           whose bytes moved
#   scripts/codec_frame_probe.sh --at REV   measure the goldens committed at REV
#                                           and print what it finds without
#                                           refusing (the shape an earlier
#                                           commit took)
#   SCE_PROBE_DUMP=1 scripts/codec_frame_probe.sh
#                                           as above, and print the
#                                           disassembly of the walks, the
#                                           judgements and the reads of a
#                                           body at both profiles
#
# The runtime is the tree's in both, and so is the message's set, which no commit
# holds generated. It builds an earlier commit's goldens where
# nothing they name of it has moved since; the goldens of a commit before
# docs/adr/0225, D7, amendment of 2026-12-25 it does not build, and that commit
# is measured by the script in a checkout of it.

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"

PROBE="backends/rust/probes/nostd-codec-frame"
TARGET="thumbv7em-none-eabihf"
LIB="$PROBE/target/$TARGET/release/libsce_nostd_codec_frame_probe.a"
# The consumer's image: an x86_64 no_std staticlib at fat LTO and opt-level 3
# (`[profile.consumer]` of the probe's manifest).
CONSUMER_TARGET="x86_64-unknown-linux-gnu"
CONSUMER_LIB="$PROBE/target/$CONSUMER_TARGET/consumer/libsce_nostd_codec_frame_probe.a"
# The goldens the probe's own entry points name: the codecs it decodes and
# encodes. Every module they reach is staged with them (below), so the bodies
# the set shares (docs/adr/0225, D6) and the codecs those bodies read come with
# whatever names them, and no list here has to know what the generator shares.
CODECS=(
    codec_bodies_one_plain
    codec_bodies_one_reading
    codec_bodies_two_plain
    codec_bodies_two_reading
    codec_chain_has_envelope
    codec_chain_has_marker
    codec_chain_has_marker_slice
    codec_chain_has_slice
    codec_repeat_elem
    codec_repeat_unconditional_count
    codec_walks_one_a
    codec_walks_one_b
    codec_walks_one_c
    codec_walks_one_d
    codec_walks_one_e
    codec_walks_one_f
    codec_walks_one_g
    codec_walks_one_h
    codec_walks_one_i
    codec_walks_one_j
    codec_walks_one_k
    codec_walks_one_l
    codec_walks_two_a
    codec_walks_two_b
    codec_walks_two_c
    codec_walks_two_d
    codec_zenoh_del
    codec_zenoh_encoding
    codec_zenoh_err
    codec_zenoh_ext_entry
    codec_zenoh_ext_unit
    codec_zenoh_ext_zbuf
    codec_zenoh_ext_zint
    codec_zenoh_push_body
    codec_zenoh_put
    codec_zenoh_reply
    codec_zenoh_response
)
# The algorithm goldens the probe's modules name: one whose body reads proven
# indexes, for the reach of a panic and of a proven read's stop.
ALGORITHMS=(
    algorithm_bytes_equal
)
# The message of many chains, the lists its build gives (`MESSAGE_HOT`,
# `MESSAGE_IN_PLACE`, `MESSAGE_PRINTED`) and the figures its bytes are held to
# (docs/adr/0225, D7, eleventh amendment).
MESSAGE_DOCUMENT="$PROBE/documents/codec_walks_message.scxml"
MESSAGE_LISTS="$PROBE/documents/message.lists"
MESSAGE_BUDGET="$PROBE/message.budget"
# shellcheck source=/dev/null
source "$MESSAGE_LISTS"
# shellcheck source=/dev/null
source "$MESSAGE_BUDGET"
# Each entry point as `<shape>:<operation>`, read from the probe's
# `sce_codec_frame_<shape>_<operation>` and held to its
# `SCE_CODEC_FRAME_<SHAPE>_LIST`: the three group shapes' lent decodes, and a
# reply's lent decode, its encode and the encode of one of its entries from a
# byte body its sender walks, which share the reply's list, and the three
# writes of a gated list (`Maybe`) generated code makes, held to the list they
# write.
ENTRIES=(chain:decode_into placed:decode_into paired:decode_into reply:decode_into reply:encode
         reply:walked_encode maybe:fill maybe:insert maybe:set)
# What a call through a walker reaches (docs/adr/0204, decision 8), as
# `caller=callees` pairs of regular expressions over the names the
# disassembly prints, each call followed into every function its callees name
# and the worst of them taken.
#
# The runtime calls through a `&dyn RunWalk` on an encode in one function, the
# write of a walked run, out of line and one copy for every sink: it reaches
# every `RunWalk::each` of the image, the probe's walker among them. A walk's
# `each` hands each slice to the callback it was given (`OnBytes`, docs/adr/0204,
# amendment of 2026-12-22), which calls the one function made for the closure
# it lends, and below these roots the write of a walked run alone lends one, so
# it reaches that function for that write's closure. The function, or the
# closure where it is not inlined into it, writes the slice through the one
# slot of the sink's presentation (`ByteSink::put_bytes`, docs/adr/0228): the
# presentation of each sink the image writes a walked run into, which hands
# the slice to that sink's own write.
#
# A run's own `each` (`FrameRun` is a walk too) calls on through a walker it
# may hold; a cold body's write of a run reaches it (`cold::put_run`), and no
# golden holds one. The second pair leaves it out, so a build that does reach
# it is refused by name and not read short.
#
# A walked run keeps the length its walker answered where the run was made,
# so no write of these goldens asks a walker for it. The entry point that
# makes the walked run is where that length is asked, which the last pair
# states for a build that leaves the ask a call through the walker.
RUN_WALK='\sas\ssce_forge_runtime::table::layout::RunWalk>::'
WALKED_WRITE='^sce_forge_runtime::bounded::write_walked'
WALKED_CLOSURE='sce_forge_runtime::bounded::write_walked::\{closure#[0-9]+\}'
HAND='sce_forge_runtime::table::layout::hand::<'
A_RUN='sce_forge_runtime::table::layout::FrameRun\s'
BYTE_SINK='\sas\ssce_forge_runtime::codec::ByteSink>::put_bytes$'
WALKED=(
    --dyn "${WALKED_WRITE}\$=${RUN_WALK}each\$"
    --dyn "^<(?!${A_RUN}).*${RUN_WALK}each\$=^${HAND}${WALKED_CLOSURE}>\$"
    --dyn "^(?:${HAND})?${WALKED_CLOSURE}>?\$=${BYTE_SINK}"
    --dyn "^sce_codec_frame_reply_walked_encode\$=${RUN_WALK}len\$"
)
# The shapes whose owned projection is read for the calls it reaches, each
# `sce_codec_frame_<shape>_try_into_owned`, and the callees none may reach:
# the bounds-check panic and a slice's index failures, whatever the release
# names them.
PROJECTIONS=(chain paired)
REFUSED=(
    --refuse-callee '^core::panicking::panic_bounds_check'
    --refuse-callee '^core::slice::index::\w*fail'
)
# Every panic entry point the release names (docs/adr/0219, D5): the panics of
# `core`, a slice's index failures, an `unwrap` or an `expect` of nothing, a
# cell borrowed twice, and the handler a panic ends in.
PANICS=(
    --refuse-callee '^core::panicking::'
    --refuse-callee '^core::slice::index::\w*fail'
    --refuse-callee '^core::option::(?:unwrap|expect)_failed'
    --refuse-callee '^core::result::unwrap_failed'
    --refuse-callee '^core::cell::panic_'
    --refuse-callee '^rust_begin_unwind$'
)
# The algorithm's root, and the stop of the runtime a proven read calls where
# its bounds test stays (docs/adr/0219, D7), which it must not reach.
ALGORITHM_ROOT=sce_codec_frame_algorithm_bytes_equal
PROVEN_READ_STOP='^sce_forge_runtime::stop::'

AT=""
while (( $# > 0 )); do
    case "$1" in
        --at)
            [[ $# -ge 2 ]] || { echo "codec_frame_probe: --at needs a revision" >&2; exit 2; }
            AT="$2"
            shift 2
            ;;
        -h|--help)
            sed -n '2,/^set -euo/p' "$0" | sed '$d'
            exit 0
            ;;
        *)
            echo "codec_frame_probe: unknown argument $1" >&2
            exit 2
            ;;
    esac
done

# The goldens, from the tree or from the revision asked for: the roots, and
# every sibling a staged golden names (`super::<module>`), until none is new.
# A golden names its siblings as modules of the crate root, and the module of
# the set's shared bodies names the codecs its bodies read (docs/adr/0225, D6:
# the codecs an item reads are compiled wherever the module is), so the closure
# is what compiles. The crate declares exactly the staged modules
# (`src/staged_modules.rs`, which its root includes).
golden_exists() {
    if [[ -n "$AT" ]]; then
        git cat-file -e "$AT:tests/forge/expected/$1.rs" 2>/dev/null
    else
        [[ -f "tests/forge/expected/$1.rs" ]]
    fi
}
stage_golden() {
    if [[ -n "$AT" ]]; then
        git show "$AT:tests/forge/expected/$1.rs" >"$PROBE/src/$1.rs" \
            || { echo "codec_frame_probe: $1.rs is not committed at $AT" >&2; exit 2; }
    else
        cp "tests/forge/expected/$1.rs" "$PROBE/src/$1.rs" \
            || { echo "codec_frame_probe: $1.rs is not in tests/forge/expected" >&2; exit 2; }
    fi
}
declare -A STAGED_SEEN=()
STAGED=()
pending=("${CODECS[@]}" "${ALGORITHMS[@]}")
while ((${#pending[@]})); do
    module="${pending[0]}"
    pending=("${pending[@]:1}")
    [[ -n "${STAGED_SEEN[$module]:-}" ]] && continue
    STAGED_SEEN[$module]=1
    stage_golden "$module"
    STAGED+=("$module")
    for sibling in $(grep -oE 'super::[a-z][a-z0-9_]*' "$PROBE/src/$module.rs" | sed 's/^super:://' | sort -u || true); do
        [[ -n "${STAGED_SEEN[$sibling]:-}" ]] && continue
        golden_exists "$sibling" && pending+=("$sibling")
    done
done
# The message's set, generated as a build generates it, with its lists, by the
# generator of these sources: a tree of its own, the module `message` of the
# crate.
# shellcheck source=scripts/lib/sce_codegen.sh
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"
CODEGEN="$(sce_codegen_require_where_built "$REPO_ROOT" scripts/codec_frame_probe.sh)"
rm -rf "$PROBE/src/message"
mkdir -p "$PROBE/src/message"
"$CODEGEN" --workspace-root "$REPO_ROOT" generate -l rust --with-imports --views \
    --inline-decode-for "$MESSAGE_HOT" --inline-chain "$MESSAGE_IN_PLACE" --printed "$MESSAGE_PRINTED" \
    --output-dir "$PROBE/src/message" "$MESSAGE_DOCUMENT" >"$PROBE/src/message/generated.txt" \
    || { echo "codec_frame_probe: the message's set was not generated" >&2; exit 1; }
{
    echo "// The set scripts/codec_frame_probe.sh generated into this directory. Written"
    echo "// by the script before each build; not committed."
    for unit in "$PROBE"/src/message/*.rs; do
        echo "pub mod $(basename "$unit" .rs);"
    done
} >"$PROBE/src/message/modules.txt"
mv "$PROBE/src/message/modules.txt" "$PROBE/src/message/mod.rs"
{
    echo "// The modules scripts/codec_frame_probe.sh staged into this directory: the"
    echo "// goldens the probe names and every sibling they reach, and the message's set."
    echo "// Written by the script before each build; not committed."
    for module in "${STAGED[@]}"; do
        echo "#[path = \"$module.rs\"]"
        echo "pub mod $module;"
    done
    echo "#[path = \"message/mod.rs\"]"
    echo "pub mod message;"
} >"$PROBE/src/staged_modules.rs"

# The target and llvm-tools are part of the Rust release's declaration
# (`[platform.linux.tools.rust]` in bx.toml), and `nostd-mcu`, which runs this,
# has checked the target already. Nothing is added to a toolchain here: what is
# missing is said, with the install that carries it.
[[ -d "$(rustc --print target-libdir --target "$TARGET" 2>/dev/null)" ]] \
    || { echo "codec_frame_probe: $(rustc --version 2>/dev/null || echo 'the Rust on PATH') has no $TARGET standard library; the pinned release carries it (scripts/install_rust.sh --declared with the SCE_RUST_RELEASE of scripts/lib/rust_toolchains.sh)" >&2; exit 1; }
cargo build --release --manifest-path "$PROBE/Cargo.toml" --target "$TARGET" >&2 \
    || { echo "codec_frame_probe: the probe did not build" >&2; exit 1; }
[[ -f "$LIB" ]] || { echo "codec_frame_probe: no staticlib at $LIB" >&2; exit 1; }
# The same crate at the profile a consumer builds its x86_64 image at
# (`consumer` in the probe's manifest: fat LTO at opt-level 3), for the host's
# x86_64 target, whose standard library every Rust on an x86_64 machine
# carries. Its bytes and its instances are read, not its frames
# (docs/adr/0225, D7, fifth amendment of 2026-12-20).
[[ -d "$(rustc --print target-libdir --target "$CONSUMER_TARGET" 2>/dev/null)" ]] \
    || { echo "codec_frame_probe: $(rustc --version 2>/dev/null || echo 'the Rust on PATH') has no $CONSUMER_TARGET library: the consumer's profile is read on an x86_64 machine" >&2; exit 1; }
cargo build --profile consumer --manifest-path "$PROBE/Cargo.toml" --target "$CONSUMER_TARGET" >&2 \
    || { echo "codec_frame_probe: the probe did not build at the consumer's profile" >&2; exit 1; }
[[ -f "$CONSUMER_LIB" ]] || { echo "codec_frame_probe: no staticlib at $CONSUMER_LIB" >&2; exit 1; }

# A tool for the objects of a target: its binutils (`gnu`) when present,
# else LLVM's from the llvm-tools of the Rust on PATH, else (`host`) the
# host's. ARM objects are read by binutils for ARM where the machine has them;
# the consumer's x86_64 image by LLVM's first, whose names are demangled as
# the Rust release mangles them.
object_tool() {
    local gnu="$1" llvm="$2" host="${3:-}"
    if [[ -n "$gnu" ]] && command -v "$gnu" >/dev/null 2>&1; then
        command -v "$gnu"
        return
    fi
    local candidate
    candidate="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/$llvm"
    if [[ -x "$candidate" ]]; then
        printf '%s\n' "$candidate"
        return
    fi
    if [[ -n "$host" ]] && command -v "$host" >/dev/null 2>&1; then
        command -v "$host"
    fi
}

OBJDUMP="$(object_tool arm-none-eabi-objdump llvm-objdump)"
NM="$(object_tool arm-none-eabi-nm llvm-nm nm)"
[[ -n "$OBJDUMP" ]] \
    || { echo "codec_frame_probe: no ARM disassembler: arm-none-eabi-objdump, or llvm-objdump from the llvm-tools the Rust release is declared with" >&2; exit 1; }
[[ -n "$NM" ]] || { echo "codec_frame_probe: no symbol reader" >&2; exit 1; }
CONSUMER_OBJDUMP="$(object_tool '' llvm-objdump objdump)"
CONSUMER_NM="$(object_tool '' llvm-nm nm)"
[[ -n "$CONSUMER_OBJDUMP" && -n "$CONSUMER_NM" ]] \
    || { echo "codec_frame_probe: no reader of the $CONSUMER_TARGET image: llvm-objdump and llvm-nm from the llvm-tools the Rust release is declared with, or the host's objdump and nm" >&2; exit 1; }
echo "codec_frame_probe: $(rustc --version); disassembler $OBJDUMP; symbols $NM"
echo "codec_frame_probe: the $CONSUMER_TARGET image read by $CONSUMER_OBJDUMP and $CONSUMER_NM"
if [[ -n "$AT" ]]; then
    echo "codec_frame_probe: goldens committed at $AT (recorded, not refused)"
else
    echo "codec_frame_probe: goldens of the tree"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# The length of one inline list of each shape, from the probe's own symbols.
"$NM" --print-size "$LIB" >"$WORK/symbols" 2>/dev/null \
    || { echo "codec_frame_probe: $NM could not read $LIB" >&2; exit 1; }
list_bytes() {
    local symbol="$1" size
    size="$(awk -v name="$symbol" '$NF == name && NF >= 4 { print $2; exit }' "$WORK/symbols")"
    [[ -n "$size" ]] || return 1
    printf '%d\n' "$((16#$size))"
}

# The writes a sink is made with (docs/adr/0228), read off the image's
# function symbols by their demangled names. No sink's write of a QUIC
# variable-length integer or of a fixed-width integer is in the image: no
# printed codec of the probe's set writes one, and no sink is made a trait
# object whose table would link it. The image writes a table whose value holds
# a QUIC field (`sce_codec_frame_table_encode`), through the one encoder of
# every table, which presents its sink by the one-slot face and encodes each
# number where it writes it: that adds no sink's write of one, and the encoding
# (`codec::encode_quic_varint`) once, generic over nothing. The encoder holds
# the write of every form for every table, so a set whose tables hold no QUIC
# field holds the same. A walked run is written into two sinks, the reply's
# window (`sce_codec_frame_reply_walked_encode`) and a counter by the cold
# write of a run (`sce_codec_frame_cold_run_count`): each sink is presented by
# one function of its own, which is the reading's control that two sinks are
# written, and the slices are written by one function for both, the table
# encoder's byte strings among them. The cold write of a run is one function,
# for its one sink.
# Each function's name of the image `$2` as `$1` reads it, its address and
# type cut off (a demangled name holds spaces), into `$3`.
functions_of() {
    "$1" --defined-only -C "$2" >"$3.demangled" 2>/dev/null \
        || { echo "codec_frame_probe: $1 could not read the names of $2" >&2; exit 1; }
    awk '$2 ~ /^[tTwW]$/ { sub(/^[0-9A-Fa-f]+ [A-Za-z] /, ""); print }' "$3.demangled" \
        | sort >"$3"
}
functions_of "$NM" "$LIB" "$WORK/functions"
functions_of "$CONSUMER_NM" "$CONSUMER_LIB" "$WORK/consumer.functions"
# The functions the holds below read: the MCU image's, but where they say.
FUNCTIONS="$WORK/functions"
functions_named() {
    grep -cE "$1" "$FUNCTIONS" || true
}
writes_refused=0
held_writes=(
    'presentations of a sink to a walked run'"'"'s write:^sce_forge_runtime::bounded::write_walked_into::<.*>$:2'
    'writes of a walked run'"'"'s slices:^sce_forge_runtime::bounded::write_walked$:1'
    'cold writes of a run:^sce_forge_runtime::cold::put_run(::<.*>)?$:1'
    'encodings of a QUIC variable-length integer:^sce_forge_runtime::codec::encode_quic_varint$:1'
)
# Hold the image to as many functions as an entry `what:pattern:want` says,
# their names matching `pattern`: print the count, and where it is another,
# each such function under `tag`, and answer non-zero.
hold_count() {
    local tag="$1" held="$2" what rest pattern want found
    what="${held%%:*}"
    rest="${held#*:}"
    pattern="${rest%:*}"
    want="${rest##*:}"
    found="$(functions_named "$pattern")"
    printf '  %-48s %d (held to %d)\n' "$what" "$found" "$want"
    if (( found != want )); then
        printf '  [%s] %d %s, not %d:\n' "$tag" "$found" "$what" "$want" >&2
        grep -E "$pattern" "$FUNCTIONS" >&2 || true
        return 1
    fi
}
for held in "${held_writes[@]}"; do
    hold_count sink-writes "$held" || writes_refused=1
done
# The walks of the chains of a set over one entry codec (docs/adr/0225, D7,
# fourth and fifth amendments of 2026-12-20): every chain over the entry that
# states an admission, one that reads a body and one that reads none, is
# walked by one instance of the runtime's walker for each entry codec and
# hook. The four reads of the bodies set handed `Lender`, which looks at the
# bodies, hold two, and the two handed `Quiet`, whose `BodyHook`s are empty,
# two more. The admission's judgement is one function, generic over nothing;
# the read of a body out of the walk is one for the set's bodies and the hook
# that looks at them, and the judgement of a body no hook looks at one for the
# set's bodies, generic over no hook. An image whose hook looks at no body
# holds no read of a body generic over it: no instance of the body's read, its
# show or the set's `ChainBodiesShown` over `Quiet`, or over `Observer`, the
# hook the walks set's chains are handed, and no `BodyHook` method of either.
# The one read over `Lender` is the control that the reading finds such an
# instance where there is one. The patterns are written from the
# runtime's source paths, in the v0 names the patterns above read.
BODIES_WALK='^sce_forge_runtime::chain::walk_chain_with::<([^,<>]*, )?[^,<>]*::codec_bodies_entry_(one|two)::CodecBodiesEntry(One|Two)Walk, [^,<>]*::'
SHOWN_WALKS="${BODIES_WALK}Lender, "
QUIET_WALKS="${BODIES_WALK}Quiet, "
ADMISSION_JUDGE='^<sce_forge_runtime::chain::ChainAdmit>::admit_judged$'
BODY_READS='^sce_forge_runtime::chain::read_entry_body::<[^,<>]*::shared_bodies::SetBodies, [^,<>]*::Lender>$'
BODY_JUDGES='^sce_forge_runtime::chain::judge_entry_body::<[^,<>:]*::shared_bodies::SetBodies>$'
QUIET_READS='(read_entry_body|show_body|ChainBodiesShown|BodyHook).*::(Quiet|Observer|MessageObserver)[,>]|::(Quiet|Observer|MessageObserver) as [^ ]*BodyHook'
# The reads of the two chains that read a body by the document's own set, an
# admission the read names as a type (`ByDocument`, docs/adr/0225, D7, ninth
# amendment), handed `Documented`, a hook as empty as `Quiet`: the chains
# over each entry codec are walked by one instance of the straight read out of
# line for the hook, two in all, and by no instance of the walker.
DOCUMENT_WALKS='^sce_forge_runtime::chain::walk_chain_by_document::<.*::Documented>, '
DOCUMENT_WALKERS='^sce_forge_runtime::chain::walk_chain_with::<.*::Documented>, '
# The walks of the walks set's chains, all handed `Observer` (fifth amendment
# of 2026-12-20). `ENTRY_WALK` reads those of the twelve chains over
# `codec_walks_entry`. Three of them keep the body of an identity as its view,
# two of the stamp and one of the origin, and nine keep none. They are walked by
# one instance of the walker, one by its types: one walk, one hook, one
# admission, and one type the set's views keep bodies in (amendment of
# 2026-12-25). A type of each view's made an instance for each chain that keeps
# one, and a step of its body beside it; a downstream consumer measured its
# images 5,792 to 8,048 bytes larger.
#
# `WALKS_WALK` reads every walk handed `Observer`, whatever the type of the walk
# is called. It is held to five, by type: the one above and four over
# `codec_walks_handed_entry`. That entry is handed an input, so its walk is a
# type of each chain (`CodecWalksTwoAExtensionsWalk`), and its four chains ask
# for four instances. Each has one site, whose rule is a constant of its read,
# so the compiler writes the site's places into the walk and no two of the four
# are equal code (docs/adr/0225, D7, eleventh and fourteenth amendments). It was
# held to three while a site made its rule anew: the three that state an
# admission were equal code then, and the compiler folded them.
#
# And what the reading prints of each instance at both profiles: the walker, the
# admission's judgement and its count of a rank (docs/adr/0225, D7, twelfth
# amendment), the keep of an entry a judge is handed or held apart,
# the finding of a known body and a set's number for it, and the judgements and
# reads of a body (sixth amendment of 2026-12-21).
ENTRY_WALK='^sce_forge_runtime::chain::walk_chain_with::<([^,<>]*, )?[^,<>]*::codec_walks_entry::CodecWalksEntryWalk, [^,<>]*::Observer, '
WALKS_WALK='^sce_forge_runtime::chain::walk_chain_with::<.*::Observer, '
# The straight read out of line and the three reads of the chain of one identity
# are printed beside them, the site that reads one entry in place among them. So
# is every function of the two reads of the message.
READ_FUNCTIONS='^sce_forge_runtime::chain::(walk_chain_with|walk_chain_by_document|judge_entry_body|read_entry_body|read_known_body)::<|^<sce_forge_runtime::chain::ChainAdmit>::(admit_judged|rank_counted|known_body)(::<.*>)?$|^<sce_forge_runtime::records::AdmissionSet>::body_number$|^sce_codec_frame_(sole|message)_[a-z_]+_decode$|::MessageObserver[,>]'
# The two reads of the message of many chains, both handed `MessageObserver`
# (docs/adr/0225, D7, eleventh amendment). Read plain, its chains are walked by
# one instance of the walker. Read by the document's own set, whose hook is
# `JudgedBy` of the same one, they are walked by one instance of the straight
# read and none of the walker, whichever codecs its build declares hot, the
# chain the build names among them where its frame holds another entry than the
# one its site reads in place. Its bodies are judged out of line by one function
# for its set, whoever reads.
MESSAGE_PLAIN_WALK='^sce_forge_runtime::chain::walk_chain_with::<.*::MessageObserver, '
MESSAGE_DOCUMENT_WALK='^sce_forge_runtime::chain::walk_chain_by_document::<.*::MessageObserver>, '
MESSAGE_DOCUMENT_WALKER='^sce_forge_runtime::chain::walk_chain_with::<.*::MessageObserver>, '
MESSAGE_JUDGES='^sce_forge_runtime::chain::judge_entry_body::<[^,<>]*::message::shared_bodies::SetBodies>$'
# The functions made for each of the two reads, the walk out of line left out:
# the entry point, and every other that names the hook of the read. The hook's
# own method is one for both and is counted with neither.
MESSAGE_PLAIN_READS='::MessageObserver[,>]|^sce_codec_frame_message_walked_decode$'
MESSAGE_PLAIN_BESIDES='JudgedBy<|chain::walk_chain_|::MessageObserver as '
MESSAGE_DOCUMENT_READS='JudgedBy<.*::MessageObserver>|^sce_codec_frame_message_by_document_decode$'
MESSAGE_DOCUMENT_BESIDES='chain::walk_chain_'
held_walks=(
    'walks of the chains handed a hook of bodies:'"$SHOWN_WALKS"':2'
    'walks of the chains handed an empty hook:'"$QUIET_WALKS"':2'
    'walks of one entry, three chains keeping a body:'"$ENTRY_WALK"':1'
    'walks handed an observer, one by type:'"$WALKS_WALK"':5'
    'judgements of an admission:'"$ADMISSION_JUDGE"':1'
    'reads of a body shown to a hook:'"$BODY_READS"':1'
    'judgements of a body no hook looks at:'"$BODY_JUDGES"':1'
    'reads of a body generic over an empty hook:'"$QUIET_READS"':0'
    'straight reads by the document:'"$DOCUMENT_WALKS"':2'
    'walkers of a read by the document:'"$DOCUMENT_WALKERS"':0'
    'walks of the message read plain:'"$MESSAGE_PLAIN_WALK"':1'
    'straight walks of the message by the document:'"$MESSAGE_DOCUMENT_WALK"':1'
    'walkers of the message by the document:'"$MESSAGE_DOCUMENT_WALKER"':0'
    'judgements of the bodies of the message:'"$MESSAGE_JUDGES"':1'
)
walks_refused=0
# Hold the functions `$FUNCTIONS` names to `held_walks`.
hold_walks() {
    local held
    for held in "${held_walks[@]}"; do
        hold_count chain-walks "$held" || walks_refused=1
    done
    printf '  %-48s %d\n' "instances of the walker in the image" \
        "$(functions_named '^sce_forge_runtime::chain::walk_chain_with::<')"
}
# The bytes of the symbols of `$1` (`nm --print-size`, each name demangled as
# the reading above reads it) whose type matches `$2` and whose name matches
# `$3` and not `$4`, where one is given.
CODE='^[tTwW]$'
DATA='^[bBdDrRvV]$'
sized_bytes() {
    local total=0 size
    while IFS= read -r size; do
        total=$((total + 16#$size))
    done < <(awk -v types="$2" -v pattern="$3" -v besides="${4:-}" '$3 ~ types {
        name = $0
        sub(/^[0-9A-Fa-f]+ [0-9A-Fa-f]+ [A-Za-z] /, "", name)
        if (name ~ pattern && (besides == "" || name !~ besides)) print $2
    }' "$1")
    printf '%d\n' "$total"
}
# The sections of the image `$2` as `$1` reads their headers, each as its kind
# and its size in hex: code, read-only data, read-only data the loader
# relocates (`.data.rel.ro`, where a position-independent build puts a
# constant that holds a pointer), data and zeroed data. The compiler's
# builtins are left out: an object of its own the build does not optimize
# with the rest, the same in every image.
section_sizes() {
    "$1" -h "$2" 2>/dev/null | awk '
        /file format/ { skip = ($0 ~ /compiler_builtins/); next }
        skip || $1 !~ /^[0-9]+$/ || $2 !~ /^\./ { next }
        $2 ~ /^\.text/ { print "text", $3; next }
        $2 ~ /^\.rodata/ { print "rodata", $3; next }
        $2 ~ /^\.data\.rel\.ro/ { print "data.rel.ro", $3; next }
        $2 ~ /^\.data/ { print "data", $3; next }
        $2 ~ /^\.bss/ { print "bss", $3; next }
    '
}
# The relocations of the image `$2` that `$1` reads in its read-only data the
# loader relocates (`.data.rel.ro`): each a pointer a constant holds. A chain's
# site and its rule hold none, the site a number of its names and the rule
# numbers (docs/adr/0225, D7, sixteenth amendment), so what is counted here is
# the image's other pointers: the tables of a trait object, a slice of names.
# The compiler's builtins are left out as they are of the sections' sizes.
data_relocations() {
    "$1" -r "$2" 2>/dev/null | awk '
        /file format/ { skip = ($0 ~ /compiler_builtins/); data = 0; next }
        /^RELOCATION RECORDS FOR \[/ { data = (!skip && $0 ~ /\[\.data\.rel\.ro/); next }
        data && NF >= 3 && $1 ~ /^[0-9A-Fa-f]+$/ { count++ }
        END { print count + 0 }
    '
}
# The data of a site rule of a chain, or of a scan or an admission of its own:
# what a rule held when it was a static (the rule, its scan, its admission
# and the set's shared scans and admissions, each by its name). A rule is a
# constant of its site and its places in its set's tables now, so an image
# holds none (docs/adr/0225, D7, fifth amendment of 2026-12-20).
RULE_DATA='::[A-Z][A-Z0-9_]*_(SITE_RULE|SCAN|ADMIT|RULES)$|::CHAIN_(SCAN|ADMIT)_[0-9A-F]+$'
rules_refused=0
# Print the bytes of the image `$5` at the profile `$2`, read by the symbol
# reader `$3` and the section reader `$4`, its sizes kept as `$1`: the walks,
# the judgements and the read of a body, the image by section and the
# relocations of its read-only data, and the data of the site rules, which is
# held to none.
read_bytes() {
    local label="$2" nm="$3" objdump="$4" lib="$5"
    local sized="$WORK/$1.sized" kind size rules relocations
    "$nm" --print-size --defined-only -C "$lib" >"$sized" 2>/dev/null \
        || { echo "codec_frame_probe: $nm could not read the sizes of $lib" >&2; exit 1; }
    printf '  %s:\n' "$label"
    printf '    %-46s %d B\n' "the two walks handed a hook of bodies" \
        "$(sized_bytes "$sized" "$CODE" "$SHOWN_WALKS")"
    printf '    %-46s %d B\n' "the two walks handed an empty hook" \
        "$(sized_bytes "$sized" "$CODE" "$QUIET_WALKS")"
    printf '    %-46s %d B\n' "the judgement of an admission" \
        "$(sized_bytes "$sized" "$CODE" "$ADMISSION_JUDGE")"
    printf '    %-46s %d B\n' "the read of a body shown to a hook" \
        "$(sized_bytes "$sized" "$CODE" "$BODY_READS")"
    printf '    %-46s %d B\n' "the judgement of a body no hook looks at" \
        "$(sized_bytes "$sized" "$CODE" "$BODY_JUDGES")"
    printf '    %-46s %d B\n' "the walks of the walks set handed an observer" \
        "$(sized_bytes "$sized" "$CODE" "$WALKS_WALK")"
    printf '    %s\n' "each walk, judgement and read of a body:"
    local name
    while IFS=$'\t' read -r size name; do
        printf '      %6d B  %s\n' "$((16#$size))" "$name"
    done < <(awk -v types="$CODE" -v pattern="$READ_FUNCTIONS" '$3 ~ types {
        name = $0
        sub(/^[0-9A-Fa-f]+ [0-9A-Fa-f]+ [A-Za-z] /, "", name)
        if (name ~ pattern) printf "%s\t%s\n", $2, name
    }' "$sized" | sort -t $'\t' -k2)
    local -A sections=([text]=0 [rodata]=0 [data.rel.ro]=0 [data]=0 [bss]=0)
    while read -r kind size; do
        sections[$kind]=$((${sections[$kind]} + 16#$size))
    done < <(section_sizes "$objdump" "$lib")
    (( ${sections[text]} > 0 )) \
        || { echo "codec_frame_probe: $objdump read no code in the sections of $lib" >&2; exit 1; }
    printf '    %-46s text %d B, rodata %d B, data.rel.ro %d B, data %d B, bss %d B\n' \
        "the image by section" "${sections[text]}" "${sections[rodata]}" \
        "${sections[data.rel.ro]}" "${sections[data]}" "${sections[bss]}"
    relocations="$(data_relocations "$objdump" "$lib")" \
        || { echo "codec_frame_probe: $objdump could not read the relocations of $lib" >&2; exit 1; }
    printf '    %-46s %d\n' "relocations of its .data.rel.ro" "$relocations"
    rules="$(sized_bytes "$sized" "$DATA" "$RULE_DATA")"
    printf '    %-46s %d B (held to 0)\n' "the data of the chains' site rules" "$rules"
    if (( rules != 0 )); then
        printf '  [rule-data] %s: the site rules of the chains hold %d B of data:\n' \
            "$label" "$rules" >&2
        awk -v types="$DATA" -v pattern="$RULE_DATA" '$3 ~ types {
            name = $0
            sub(/^[0-9A-Fa-f]+ [0-9A-Fa-f]+ [A-Za-z] /, "", name)
            if (name ~ pattern) print "    " name
        }' "$sized" >&2
        rules_refused=1
    fi
}
# The bytes of the message of many chains in the image read as `$1` at the
# profile `$2` (docs/adr/0225, D7, eleventh amendment).
#
# A relation first, which needs no figure. A read by the document's own set
# differs from the plain read of the same frame in the walk its sites call and
# in the entries its build has it read in place. Such an entry is one turn of the
# straight walk with its site's rule a constant, so it is no longer than that
# walk out of line, and the reads by the document are larger than the plain ones
# by at most one such walk for each chain the build names. A loop held at a site,
# or an entry read in place at one no build names, stands past that.
#
# Then the figures: what stands in both reads alike no relation between them
# shows, so each class is held to `message.budget`, in both directions.
message_refused=0
budget_refused=0
UNMEASURED=()
hold_budget() {
    local what="$1" var="$2" got="$3" want="${!2:-unmeasured}" lo hi
    if [[ "$want" == unmeasured ]]; then
        printf '    %-46s %d B (not measured yet: %s)\n' "$what" "$got" "$var"
        UNMEASURED+=("$var=$got")
        return
    fi
    lo=$((want - TOLERANCE_BYTES))
    hi=$((want + TOLERANCE_BYTES))
    printf '    %-46s %d B (budget %d, band %d..%d)\n' "$what" "$got" "$want" "$lo" "$hi"
    if (( got > hi || got < lo )); then
        printf '  [message] %s is %d B, %+d of its budget %s=%d\n' \
            "$what" "$got" "$((got - want))" "$var" "$want" >&2
        budget_refused=1
    fi
}
weigh_message() {
    local sized="$WORK/$1.sized" label="$2" at="${1^^}"
    local plain document walk judge limit
    local -a named
    IFS=, read -r -a named <<<"$MESSAGE_IN_PLACE"
    plain="$(sized_bytes "$sized" "$CODE" "$MESSAGE_PLAIN_READS" "$MESSAGE_PLAIN_BESIDES")"
    document="$(sized_bytes "$sized" "$CODE" "$MESSAGE_DOCUMENT_READS" "$MESSAGE_DOCUMENT_BESIDES")"
    walk="$(sized_bytes "$sized" "$CODE" "$MESSAGE_DOCUMENT_WALK")"
    judge="$(sized_bytes "$sized" "$CODE" "$MESSAGE_JUDGES")"
    (( plain > 0 && document > 0 && walk > 0 && judge > 0 )) \
        || { echo "codec_frame_probe: $label: a class of the message holds no code (reads $plain and $document B, walk $walk B, judgement $judge B): its reading is blind" >&2; exit 1; }
    printf '  %s, a message of many chains:\n' "$label"
    printf '    %-46s %d B\n' "its plain reads" "$plain"
    hold_budget "its reads by the document" "MESSAGE_READS_$at" "$document"
    hold_budget "the straight walk its chains share" "MESSAGE_WALK_$at" "$walk"
    hold_budget "the judgement of its bodies" "MESSAGE_JUDGE_$at" "$judge"
    limit=$((plain + ${#named[@]} * walk))
    printf '    %-46s %+d B (at most %d for %d chain(s) named)\n' \
        "by the document over plain" "$((document - plain))" "$((limit - plain))" "${#named[@]}"
    if (( document > limit )); then
        printf '  [message] %s: the reads by the document hold %d B more than the plain ones, past the %d chain(s) the build names\n' \
            "$label" "$((document - plain))" "${#named[@]}" >&2
        message_refused=1
    fi
}
hold_walks
read_bytes mcu "$TARGET, opt-level s, lto" "$NM" "$OBJDUMP" "$LIB"
weigh_message mcu "$TARGET, opt-level s, lto"
# The consumer's image: the same holds, and its bytes.
printf '  %s:\n' "the instances at the consumer's profile"
FUNCTIONS="$WORK/consumer.functions"
hold_walks
FUNCTIONS="$WORK/functions"
read_bytes consumer "$CONSUMER_TARGET, opt-level 3, fat lto" "$CONSUMER_NM" "$CONSUMER_OBJDUMP" "$CONSUMER_LIB"
weigh_message consumer "$CONSUMER_TARGET, opt-level 3, fat lto"
unused_writes="$(grep -E 'write_quic_varint|write_u(16|32|64)_(le|be)' "$WORK/functions" || true)"
if [[ -n "$unused_writes" ]]; then
    printf '  [sink-writes] a write no codec of the set makes is in the image:\n%s\n' "$unused_writes" >&2
    writes_refused=1
else
    printf '  %-48s none\n' "sinks' writes of a QUIC or fixed-width integer"
fi

"$OBJDUMP" -d -r -C --no-show-raw-insn "$LIB" >"$WORK/disassembly" 2>/dev/null \
    || { echo "codec_frame_probe: $OBJDUMP could not disassemble $LIB" >&2; exit 1; }
"$CONSUMER_OBJDUMP" -d -r -C --no-show-raw-insn "$CONSUMER_LIB" >"$WORK/consumer.disassembly" 2>/dev/null \
    || { echo "codec_frame_probe: $CONSUMER_OBJDUMP could not disassemble $CONSUMER_LIB" >&2; exit 1; }

# The loop of a walk out of line stands in it once (docs/adr/0225, D7,
# thirteenth amendment). The walk's body names one call that each turn makes
# once: the walker's the judgement of an entry by a set (`admit_judged`), the
# straight read's the rank of one (`rank_counted`). More of them in one walk
# are copies of its loop, which the compiler makes where a state of the loop is
# one thing in its first turn and another in every later one: the count of the
# entries, asked whether this is the first, or whether the entry before declared
# another, on a chain that ends on a flag (fourteenth amendment). It takes that
# turn out, and the walk is nearly twice as large for a test the later turns no
# longer make. The image read is the one at opt-level 3;
# at opt-level s no turn is taken out. A walk of a chain that states no
# admission makes neither call and says nothing. A call is read off its
# relocation, whose symbol holds the function's name in either form a compiler
# writes it, the function's own or its section's. The control is that some walk
# of each kind makes its call: none read is a reading that is blind.
WALK_LOOPS=(
    'walk_chain_with:admit_judged'
    'walk_chain_by_document:rank_counted'
)
# The calls of a function named `$2` that each function whose name matches `$1`
# makes in the disassembly `$3`, a line each: the count and the name.
calls_in() {
    awk -v walks="$1" -v callee="$2" '
        /^[0-9A-Fa-f]+ <.*>:$/ {
            name = $0
            sub(/^[0-9A-Fa-f]+ </, "", name)
            sub(/>:$/, "", name)
            reading = (name ~ walks)
            if (reading) {
                names[++read] = name
                calls[read] = 0
            }
            next
        }
        reading && /R_[0-9A-Z]+_/ && index($0, callee) { calls[read]++ }
        END { for (at = 1; at <= read; at++) printf "%d %s\n", calls[at], names[at] }
    ' "$3"
}
loops_refused=0
for loop in "${WALK_LOOPS[@]}"; do
    walk="${loop%%:*}"
    callee="${loop#*:}"
    calls_in "^sce_forge_runtime::chain::${walk}::<" "$callee" "$WORK/consumer.disassembly" >"$WORK/$walk.loops"
    calling="$(awk '$1 > 0' "$WORK/$walk.loops" | wc -l)"
    copied="$(awk '$1 > 1' "$WORK/$walk.loops")"
    if (( calling == 0 )); then
        echo "codec_frame_probe: no $walk of the $CONSUMER_TARGET image is read as a call of $callee: the reading of a walk's loop is blind" >&2
        exit 1
    fi
    if [[ -n "$copied" ]]; then
        printf '  [walk-loop] a walk calls %s at more places than one, a copy of its loop each:\n%s\n' "$callee" "$copied" >&2
        loops_refused=1
    else
        printf '  %-48s %d (each held to one)\n' "loops of $walk, by $callee" "$calling"
    fi
done

# With SCE_PROBE_DUMP=1, the disassembly of each function `READ_FUNCTIONS`
# names in the image whose disassembly is `$2`, at the profile `$1`: each
# function from its label to the blank line that ends it, between a BEGIN and
# an END line that name the profile and the function, on stdout.
dump_functions() {
    awk -v profile="$1" -v pattern="$READ_FUNCTIONS" '
        /^[0-9A-Fa-f]+ <.*>:$/ {
            if (dumping) {
                printf "=== SCE_PROBE_DUMP END %s %s ===\n", profile, dumped
                dumping = 0
            }
            name = $0
            sub(/^[0-9A-Fa-f]+ </, "", name)
            sub(/>:$/, "", name)
            if (name ~ pattern) {
                dumping = 1
                dumped = name
                printf "=== SCE_PROBE_DUMP BEGIN %s %s ===\n", profile, dumped
            }
        }
        dumping && /^$/ {
            printf "=== SCE_PROBE_DUMP END %s %s ===\n", profile, dumped
            dumping = 0
            next
        }
        dumping { print }
        END {
            if (dumping) printf "=== SCE_PROBE_DUMP END %s %s ===\n", profile, dumped
        }
    ' "$2"
}
if [[ "${SCE_PROBE_DUMP:-}" == 1 ]]; then
    dump_functions "$TARGET,opt-level=s,lto" "$WORK/disassembly"
    dump_functions "$CONSUMER_TARGET,opt-level=3,fat-lto" "$WORK/consumer.disassembly"
fi

refused=0
for entry in "${ENTRIES[@]}"; do
    shape="${entry%%:*}"
    root="sce_codec_frame_${shape}_${entry#*:}"
    report="$WORK/$root.report"
    marker="SCE_CODEC_FRAME_$(tr '[:lower:]' '[:upper:]' <<<"$shape")_LIST"
    if ! ceiling="$(list_bytes "$marker")"; then
        echo "codec_frame_probe: no symbol $marker in $LIB: the instrument is not reading its own list" >&2
        exit 1
    fi
    if ! python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${WALKED[@]}" --report \
        >"$report" 2>"$WORK/$root.err"; then
        echo "codec_frame_probe: $root: the stack could not be read:" >&2
        cat "$WORK/$root.err" >&2
        exit 1
    fi
    # The report's lines: `<bytes>  <root>`, then the chain one function a line,
    # each `<name> [<frame>]`, then the `worst-case-stack` summary.
    chain_bytes="$(awk -v root="$root" '$2 == root { print $1; exit }' "$report")"
    own="$(awk -v root="$root" 'index($0, root " [") { sub(/.*\[/, ""); sub(/\].*/, ""); print; exit }' "$report")"
    [[ "$chain_bytes" =~ ^[0-9]+$ && "$own" =~ ^[0-9]+$ ]] \
        || { echo "codec_frame_probe: $root: no frame in the report" >&2; cat "$report" >&2; exit 1; }
    printf '  %-6s %-36s own frame %5d B, worst-case stack %5d B, one inline list %5d B\n' \
        "$shape" "$root" "$own" "$chain_bytes" "$ceiling"
    # Every frame on the chain, the entry point's first: none may hold a list.
    while IFS= read -r line; do
        [[ "$line" =~ ^[[:space:]]+(.*)\ \[([0-9]+)(\ \+\ [0-9]+\ assumed)?\]$ ]] || continue
        name="${BASH_REMATCH[1]}"
        frame="${BASH_REMATCH[2]}"
        printf '         %6d B  %s\n' "$frame" "$name"
        if (( frame >= ceiling )); then
            printf '  [codec-frame] %s: %s takes %d B, not below one inline list (%d B)\n' \
                "$shape" "$name" "$frame" "$ceiling" >&2
            refused=1
        fi
    done < <(sed -n '2,$p' "$report" | sed '/^worst-case-stack /,$d' | sed '/^ *[0-9][0-9]*  /,$d')
done

# The control first: an index the call does not bound must be read as a call
# of the bounds-check panic, or a projection read as clear proves nothing.
control_rc=0
python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
    --root sce_codec_frame_control_index --min-functions 3 "${REFUSED[@]}" \
    >"$WORK/control.report" 2>"$WORK/control.err" || control_rc=$?
if (( control_rc != 4 )); then
    echo "codec_frame_probe: the control's index is not read as a bounds check (exit $control_rc): the reading of the projections is blind" >&2
    cat "$WORK/control.err" >&2
    exit 1
fi
# ... and as a call of a panic, by the patterns every root is read with.
control_rc=0
python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
    --root sce_codec_frame_control_index --min-functions 3 "${PANICS[@]}" \
    >"$WORK/control_panic.report" 2>"$WORK/control_panic.err" || control_rc=$?
if (( control_rc != 4 )); then
    echo "codec_frame_probe: the control's index is not read as a panic (exit $control_rc): the reading of the roots for a panic is blind" >&2
    cat "$WORK/control_panic.err" >&2
    exit 1
fi

panicking=0
for shape in "${PROJECTIONS[@]}"; do
    root="sce_codec_frame_${shape}_try_into_owned"
    rc=0
    python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${REFUSED[@]}" \
        >"$WORK/$root.report" 2>"$WORK/$root.err" || rc=$?
    case "$rc" in
        0)
            printf '  %-6s %-36s reaches no bounds check\n' "$shape" "$root"
            ;;
        4)
            printf '  [codec-projection] %s: %s reaches a bounds check:\n' "$shape" "$root" >&2
            cat "$WORK/$root.err" >&2
            panicking=1
            ;;
        *)
            echo "codec_frame_probe: $root: the calls could not be read:" >&2
            cat "$WORK/$root.err" >&2
            exit 1
            ;;
    esac
done

# No root reaches a panic (docs/adr/0219, D5).
PANIC_ROOTS=()
for entry in "${ENTRIES[@]}"; do
    PANIC_ROOTS+=("sce_codec_frame_${entry%%:*}_${entry#*:}")
done
for shape in "${PROJECTIONS[@]}"; do
    PANIC_ROOTS+=("sce_codec_frame_${shape}_try_into_owned")
done
PANIC_ROOTS+=("$ALGORITHM_ROOT")
reaching=0
for root in "${PANIC_ROOTS[@]}"; do
    rc=0
    python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${WALKED[@]}" "${PANICS[@]}" \
        >"$WORK/$root.panic.report" 2>"$WORK/$root.panic.err" || rc=$?
    case "$rc" in
        0)
            printf '  %-44s reaches no panic\n' "$root"
            ;;
        4)
            printf '  [no-panic] %s reaches a panic:\n' "$root" >&2
            cat "$WORK/$root.panic.err" >&2
            reaching=1
            ;;
        *)
            echo "codec_frame_probe: $root: the calls could not be read for a panic:" >&2
            cat "$WORK/$root.panic.err" >&2
            exit 1
            ;;
    esac
done

# No proven read of the algorithm can stop (docs/adr/0219, D7): its root
# reaches no stop of the runtime. The control first: a proven read at an index
# nothing bounds keeps its test, which calls the stop, or a root read as clear
# proves nothing.
control_rc=0
python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
    --root sce_codec_frame_control_proven_read --min-functions 3 \
    --refuse-callee "$PROVEN_READ_STOP" \
    >"$WORK/control_stop.report" 2>"$WORK/control_stop.err" || control_rc=$?
if (( control_rc != 4 )); then
    echo "codec_frame_probe: the control's proven read is not read as a call of the stop (exit $control_rc): the reading of the algorithm's reads is blind" >&2
    cat "$WORK/control_stop.err" >&2
    exit 1
fi
rc=0
python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
    --root "$ALGORITHM_ROOT" --min-functions 3 --refuse-callee "$PROVEN_READ_STOP" \
    >"$WORK/proven_read.report" 2>"$WORK/proven_read.err" || rc=$?
stopping=0
case "$rc" in
    0)
        printf '  %-44s reaches no stop of a proven read\n' "$ALGORITHM_ROOT"
        ;;
    4)
        echo "  [proven-read] $ALGORITHM_ROOT reaches the stop of a proven read: a bounds test stays" >&2
        cat "$WORK/proven_read.err" >&2
        stopping=1
        ;;
    *)
        echo "codec_frame_probe: $ALGORITHM_ROOT: the calls could not be read for the stop of a proven read:" >&2
        cat "$WORK/proven_read.err" >&2
        exit 1
        ;;
esac

# A read by the document's own set reaches no walker and no judgement of a set
# (docs/adr/0225, D7, ninth amendment): each
# `sce_codec_frame_bodies_*_by_document_decode` is followed for a call of
# `walk_chain_with` or `ChainAdmit::admit_judged` and refused where it finds
# one. The control first: the same chains read with `Quiet`, a hook that
# names no admission, reach both, or a root read as clear proves nothing.
WALKER_CALLS=(
    --refuse-callee '^sce_forge_runtime::chain::walk_chain_with::<'
    --refuse-callee "$ADMISSION_JUDGE"
)
for root in sce_codec_frame_bodies_one_quiet_decode sce_codec_frame_bodies_two_quiet_decode \
    sce_codec_frame_sole_walked_decode; do
    control_rc=0
    python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${WALKED[@]}" "${WALKER_CALLS[@]}" \
        >"$WORK/$root.walker.report" 2>"$WORK/$root.walker.err" || control_rc=$?
    if (( control_rc != 4 )); then
        echo "codec_frame_probe: $root is not read as a call of the walker (exit $control_rc): the reading of a read by the document's set is blind" >&2
        cat "$WORK/$root.walker.err" >&2
        exit 1
    fi
done
walking=0
for root in sce_codec_frame_bodies_one_by_document_decode sce_codec_frame_bodies_two_by_document_decode \
    sce_codec_frame_sole_by_document_decode sce_codec_frame_sole_last_decode; do
    rc=0
    python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${WALKED[@]}" "${WALKER_CALLS[@]}" \
        >"$WORK/$root.walker.report" 2>"$WORK/$root.walker.err" || rc=$?
    case "$rc" in
        0)
            printf '  %-44s reaches no walker and no judgement of a set\n' "$root"
            ;;
        4)
            printf '  [by-document] %s reaches the walker or the judgement of a set:\n' "$root" >&2
            cat "$WORK/$root.walker.err" >&2
            walking=1
            ;;
        *)
            echo "codec_frame_probe: $root: the calls could not be read for the walker:" >&2
            cat "$WORK/$root.walker.err" >&2
            exit 1
            ;;
    esac
done

# No site holds the loop of its chain (docs/adr/0225, D7, fifteenth
# amendment): the read of the chain of one identity reaches the straight read
# out of line at the site a build names as at one it does not, since each frame
# the named site does not read in place is walked there. The reading finds that
# read where it is reached, and none in the read by the walker, the control.
STRAIGHT_CALLS=(--refuse-callee '^sce_forge_runtime::chain::walk_chain_by_document::<')
for root in sce_codec_frame_sole_walked_decode sce_codec_frame_sole_by_document_decode \
    sce_codec_frame_sole_last_decode; do
    expected=4
    if [[ "$root" == sce_codec_frame_sole_walked_decode ]]; then
        expected=0
    fi
    rc=0
    python3 tools/mcu_stack/worst_case_stack.py "$WORK/disassembly" \
        --root "$root" --min-functions 3 "${WALKED[@]}" "${STRAIGHT_CALLS[@]}" \
        >"$WORK/$root.straight.report" 2>"$WORK/$root.straight.err" || rc=$?
    case "$rc" in
        0 | 4) ;;
        *)
            echo "codec_frame_probe: $root: the calls could not be read for the straight read:" >&2
            cat "$WORK/$root.straight.err" >&2
            exit 1
            ;;
    esac
    if (( rc == expected )); then
        if (( rc == 4 )); then
            printf '  %-44s walks its chain out of line\n' "$root"
        fi
        continue
    fi
    if [[ "$root" != sce_codec_frame_sole_last_decode ]]; then
        echo "codec_frame_probe: $root is read otherwise than it is written of the straight read out of line (exit $rc): the reading of a site a build names is blind" >&2
        cat "$WORK/$root.straight.err" >&2
        exit 1
    fi
    echo "  [held-in-place] $root reaches no straight read out of line, so its site holds the loop" >&2
    walking=1
done

if (( ${#UNMEASURED[@]} )); then
    printf '  [message] %s holds figures not measured yet; read on %s:\n' "$MESSAGE_BUDGET" "$(rustc --version)" >&2
    printf '    %s\n' "${UNMEASURED[@]}" >&2
    budget_refused=1
fi
if (( refused || panicking || reaching || stopping || writes_refused || walks_refused || loops_refused || rules_refused || walking || message_refused || budget_refused )); then
    if [[ -n "$AT" ]]; then
        echo "codec_frame_probe: at $AT a frame holds a whole list, a projection reaches a bounds check, a root reaches a panic, a proven read can stop, a sink's writes are made otherwise than once, the chains over an entry are walked otherwise than once, a walk holds its loop twice, a site rule holds data, a read by the document's set reaches the walker, or a message of many chains weighs other than its budget (recorded)"
        exit 0
    fi
    if (( walking )); then
        echo "codec_frame_probe: a read by the document's own set reaches the walker or the judgement of a set, or the site of a chain its build names holds the chain's loop; its admission is a type whose walk is the straight read out of line, and a site its build names reads one entry before it (docs/adr/0225, D7, ninth and fifteenth amendments)" >&2
    fi
    if (( message_refused )); then
        echo "codec_frame_probe: a read by the document's own set holds more in place than one entry of each chain its build names; a site holds no loop, a codec declared hot holds none, and an entry is read in place only where a build names its chain (docs/adr/0225, D7, eleventh and fifteenth amendments)" >&2
    fi
    if (( budget_refused )); then
        echo "codec_frame_probe: a message of many chains weighs other than $MESSAGE_BUDGET says, measured with $MEASURED_WITH: re-pin it in the commit that moved it and say there what the bytes bought, or what gave them back (docs/adr/0225, D7, eleventh amendment)" >&2
    fi
    if (( walks_refused )); then
        echo "codec_frame_probe: the chains over an entry codec that is handed no input are walked by more than one instance of the walker for a hook, or the chains over one that is handed an input by other than one instance each, its judgement or the read of a body is held in it, or a hook that looks at no body has a read of a body generic over it; every chain over the entry that states an admission admits by the set's bodies, whatever bodies its view keeps, which its read hands the walk as data of the set's one type, the judgement and the read stay out of line, and a body no hook looks at is judged by its codec alone (docs/adr/0225, D7, fourth and fifth amendments of 2026-12-20 and amendment of 2026-12-25)" >&2
    fi
    if (( loops_refused )); then
        echo "codec_frame_probe: a walk out of line holds its loop more than once; the compiler copies it where a state of the loop is one thing in its first turn and another in every later one: what the first entry asks for is held with the entry, in the keep's type, and is asked of that and not of the count, and what an entry declares of the next is read in the turn that read the entry, or after the last turn (docs/adr/0225, D7, thirteenth and fourteenth amendments)" >&2
    fi
    if (( rules_refused )); then
        echo "codec_frame_probe: a site rule of a chain holds data of its own; a rule is a constant of its site and its places in its set's tables (docs/adr/0225, D7, fifth amendment of 2026-12-20)" >&2
    fi
    if (( writes_refused )); then
        echo "codec_frame_probe: a sink's write is in the image where no codec makes it, or a run's write is made more than once; a cold write takes the sink itself and a walked run's slices are written through the one slot of its presentation (docs/adr/0228)" >&2
    fi
    if (( refused )); then
        echo "codec_frame_probe: a decode's or an encode's frame holds a whole list; it is built in a local and moved" >&2
    fi
    if (( panicking )); then
        echo "codec_frame_probe: an owned projection reaches a bounds check; a list's walk by value drops what it did not reach with no index" >&2
    fi
    if (( reaching )); then
        echo "codec_frame_probe: a root reaches a panic; a stop of the runtime panics only where debug assertions are on (docs/adr/0219, D2)" >&2
    fi
    if (( stopping )); then
        echo "codec_frame_probe: a proven read of the algorithm keeps its bounds test; the generated Rust compares the index with the slice's own usize length where it guards the read (docs/adr/0219, D7)" >&2
    fi
    exit 1
fi
echo "codec_frame_probe: no frame of the four decodes, the two encodes and the writes of a gated list holds a whole list"
echo "codec_frame_probe: no owned projection reaches a bounds check"
echo "codec_frame_probe: no root reaches a panic, and no proven read of the algorithm can stop"
echo "codec_frame_probe: a walked run's slices are written by one function for every sink, and no sink's write of a QUIC or fixed-width integer is in the image"
echo "codec_frame_probe: the chains over an entry codec that is handed no input are walked by one instance of the walker for each hook, whatever bodies their views keep, beside one judgement of an admission"
echo "codec_frame_probe: a walk out of line holds its loop once at the consumer's profile"
echo "codec_frame_probe: a hook that looks at no body has no read of a body generic over it, and no site rule holds data, at both profiles"
echo "codec_frame_probe: a read by the document's own set reaches no walker and no judgement of a set, and a site its build names holds no loop"
echo "codec_frame_probe: a message of many chains weighs what its budget says, and holds in place no more than one entry of the chain its build names, at both profiles"
