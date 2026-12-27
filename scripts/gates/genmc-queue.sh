#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: genmc-queue.yml
#
# The C11 and C++ queues under GenMC: layer 3 of the queue kind's verification
# (SCE Protocol-Synthesis RFC §synth-5-P). GenMC explores every execution the C11
# memory model allows, where a stress run samples the few a machine gives. The
# harnesses named broadcast_log_* are the bounded broadcast log's (ADR 0062
# section 6), and the ones named inbox_* and engine_inbox_* are the C11 and C++
# inboxes of ADR 0084 (ADR 0147, D5), read by the same loops and mutants.
#
# TWO CLAIMS, and the second is what makes the first worth reading:
#
#   1. Each harness in backends/c/forge-runtime/tests/genmc/ and
#      backends/cpp/forge-runtime/tests/genmc/ passes: no execution of the real
#      runtime loses, duplicates or tears an element.
#   2. Each MUTANT is caught. A mutant is the runtime's atomics with ONE ordering
#      weakened to relaxed, read through the same harness: for C the hosted atomics
#      (`backends/c/forge-runtime/tests/conformance/sce_atomic_host.c`), for C++ a
#      copy of the queue headers whose `std::memory_order_*` is rewritten. A check
#      that cannot tell a weakened ordering from the real one checks nothing, and
#      the first harness of this gate did exactly that: it reported "No errors were
#      detected" for the runtime with every ordering weakened to relaxed, for a
#      reason GenMC's own output made plain (measured 2026-10-10, below).
#
# WHAT THE FIRST HARNESS GOT WRONG, written down because each cost a measurement:
#
#   * `--unroll=4` is too small. The runtime's `ring_init` loops over the 2R
#     entries, GenMC cuts a loop at the bound and kills the execution, and the
#     main thread never reached `pthread_create`: the graph held one thread and
#     a KILL, and "No errors were detected" described an execution with no
#     concurrency in it. The bound here is `UNROLL`, and the gate checks the
#     graph for both thread-create events, so the verdict cannot rest on a
#     program that never started its threads.
#   * A variable-length `memcpy` is not a memory event to GenMC ("Cannot
#     promote non-constant-length mem intrinsic!"), so the slot an element is
#     written to was invisible. The harness writes the copy out word by word.
#
# THE C++ HARNESSES read the runtime as it ships, `std::atomic` and all, and not a
# model of it. GenMC's own <pthread.h> is the C one, so libstdc++'s thread layer
# (`gthr-default.h`, pulled in by <atomic> and <memory>) finds 20 names undeclared
# and clang stops (measured 2026-10-11: 3 types and 17 functions, none of which
# the queue calls). `genmc_cxx_shim.h`, force-included below, declares them and
# nothing else; `genmc_cxx_support.h`, which a harness includes, defines the three
# symbols the interpreter cannot resolve (`__dso_handle`, `__cxa_atexit`, and a
# word-by-word `memcpy`, for the reason above).
#
# WHAT A LANE KEEPS (docs/adr/0250). On its own this gate makes every run and
# reads no other's answer. The hosted lane names a directory of the checkout in
# SCE_GENMC_QUEUE_KEPT, and the gate then runs in one of two ways:
#
#   * to PLAN, with no SCE_GENMC_QUEUE_PART: every run is named with its key,
#     one the store (`store/`) answers is judged from the output kept there,
#     and the rest are shared out into parts (`plan/`). GenMC is not started.
#   * as a PART, SCE_GENMC_QUEUE_PART its number: the runs of
#     `plan/part-<number>` are made and judged, and each that ended in an
#     answer is left as a record (`made/`).
#
# Run on a host that has GenMC (`scripts/install_genmc.sh`); the pinned
# revision's install path derives from the pin, so a host with another
# revision has no install at all rather than one mistaken for current.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

GENMC_REV="$(sed -n 's/^GENMC_REV="\(.*\)"$/\1/p' scripts/install_genmc.sh)"
GENMC_ROOT="${GENMC_ROOT:-$HOME/.local/genmc/$GENMC_REV}"
GENMC="$GENMC_ROOT/bin/genmc"
[[ -x "$GENMC" ]] || sce_gate_fail "genmc $GENMC_REV is not installed at $GENMC; run scripts/install_genmc.sh on this host"

# The harnesses are listed by glob, and a part of the runs is chosen by its place
# in that list (IN PARTS, below), so the list is sorted the same way on every
# machine.
LC_COLLATE=C

HARNESS_DIR=backends/c/forge-runtime/tests/genmc
HOST_ATOMICS=backends/c/forge-runtime/tests/conformance/sce_atomic_host.c
CXX_HARNESS_DIR=backends/cpp/forge-runtime/tests/genmc
CXX_INCLUDE_DIR=backends/cpp/forge-runtime/include
CXX_SHIM="$CXX_HARNESS_DIR/genmc_cxx_shim.h"
# The headers a C++ mutant rewrites; every other header is read as it is.
# broadcast_log.h is the bounded broadcast log's (ADR 0062); the harnesses named
# broadcast_log_* read it, and a mutant of theirs is a rewrite of its orderings.
CXX_MUTATED_HEADERS=(queue.h queue_segmented.h broadcast_log.h)
UNROLL=20
WORK="$(mktemp -d)"

# How the gate runs, as the header says: whole, plan or part.
KEPT_RUNS=scripts/lib/kept_runs.py
KEPT="${SCE_GENMC_QUEUE_KEPT:-}"
PART="${SCE_GENMC_QUEUE_PART:-}"
if [[ -z "$KEPT" ]]; then
    [[ -z "$PART" ]] || sce_gate_fail "SCE_GENMC_QUEUE_PART names part $PART and SCE_GENMC_QUEUE_KEPT no directory its plan is in"
    MODE=whole
elif [[ -z "$PART" ]]; then
    MODE=plan
else
    MODE=part
fi

# On the way out, end the GenMC runs still going (a failure before the final
# `wait` leaves them; see THE RUNS, SIDE BY SIDE), then remove the work tree.
# Registered with lib.sh rather than as a `trap` of this script's own: a second
# EXIT trap replaces lib.sh's, whose runner keeps a cleanup's status from
# becoming the gate's. Under the replaced trap a kill of a run that had already
# ended failed with `set -e` on, and the gate exited 123 after every verdict
# had passed. Only running jobs are named; one that ends between the listing
# and the kill is the failure that is expected, and the runner ignores it.
genmc_cleanup() {
    local running
    running="$(jobs -pr)"
    if [[ -n "$running" ]]; then
        # shellcheck disable=SC2086 # one pid per word
        kill $running 2>/dev/null
    fi
    rm -rf "$WORK"
}
sce_gate_on_exit genmc_cleanup

# The options every run shares. The model is RC11, GenMC's default, named so a
# change of default is not a change of what is checked.
GENMC_OPTIONS=(--rc11 "--unroll=$UNROLL" --disable-estimation --print-exec-graphs)
# The C runtime's own include directory holds `sce/text.h`, which declares the
# memory functions the queue copies with through `sce/mem.h` (docs/adr/0110,
# D1), and the inbox the
# inbox harnesses judge (`sce/inbox.h`, with `sce/types.h` and
# `sce/portability.h`) and the token check they apply endings by
# (`sce/host_processor.h`). The harness directory itself holds `inbox_tree.h`, which the inbox harnesses
# share. It is found through the include path and not beside the harness because a
# mutant's copy of a harness is compiled from `$WORK`.
INCLUDES=(-I backends/c/forge-runtime/include -I backends/c/runtime/include -I "$HARNESS_DIR" -I "$GENMC_ROOT/include/genmc/runtime")
# C++17, and not the C++20 the runtime is built with. The two queue headers
# compile under both and write the same `std::memory_order_*` under both, and
# GenMC reads only what they write. Under C++20 <memory> pulls in <ostream> and so
# <stdlib.h>, which collides with GenMC's own `pthread_t` ("typedef redefinition
# with different types"), and <atomic> asks for `clockid_t` and
# `pthread_cond_clockwait`: declarations cannot fix a type clash (measured
# 2026-10-11, libstdc++ 14).
CXX_STANDARD=c++17
CXX_FLAGS=("-std=$CXX_STANDARD" -include "$CXX_SHIM" -I "$CXX_INCLUDE_DIR" -I "$GENMC_ROOT/include/genmc/runtime")

# One mutant per ordering the SCQ algorithm depends on, and one with all of
# them weakened. Each line is `name|sed program`; the program rewrites ONE
# ordering in the hosted atomics.
MUTANTS=(
    "load_acquire|s/__atomic_load_n(p0, __ATOMIC_ACQUIRE)/__atomic_load_n(p0, __ATOMIC_RELAXED)/"
    "load_seq_cst|s/__atomic_load_n(p0, __ATOMIC_SEQ_CST)/__atomic_load_n(p0, __ATOMIC_RELAXED)/"
    "store_seq_cst|s/__atomic_store_n(p0, p1, __ATOMIC_SEQ_CST)/__atomic_store_n(p0, p1, __ATOMIC_RELAXED)/"
    "store_release|s/__atomic_store_n(p0, p1, __ATOMIC_RELEASE)/__atomic_store_n(p0, p1, __ATOMIC_RELAXED)/"
    "cas|s/__ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)/__ATOMIC_RELAXED, __ATOMIC_RELAXED)/"
    "fetch_add|s/__atomic_fetch_add(p0, p1, __ATOMIC_ACQ_REL)/__atomic_fetch_add(p0, p1, __ATOMIC_RELAXED)/"
    "fetch_or|s/__atomic_fetch_or(p0, p1, __ATOMIC_ACQ_REL)/__atomic_fetch_or(p0, p1, __ATOMIC_RELAXED)/"
    # The one fence the segmented queues use (the hazard domain's handshake). It
    # is the only mutant that weakens it alone: `all` weakens it with every other
    # ordering, which a harness can catch for a reason that has nothing to do
    # with the fence. Measured 2026-10-11 on `hazard_keeps_a_named_node`: the
    # fence weakened alone is caught, so it is not redundant with the
    # sequentially consistent accesses around it.
    "fence|s/__atomic_thread_fence(__ATOMIC_SEQ_CST)/__atomic_thread_fence(__ATOMIC_RELAXED)/"
    # The two fences the broadcast log's seqlock needs (ADR 0062 section 4): the
    # release fence between the busy stamp and the words, and the acquire fence
    # between the copy and the second stamp load. `all` weakens them with every
    # other ordering, which a harness can catch for a reason that has nothing to do
    # with a fence, so each is weakened alone. Only the broadcast_log_* harnesses
    # use them; for every other harness these two change nothing that runs.
    "fence_acquire|s/__atomic_thread_fence(__ATOMIC_ACQUIRE)/__atomic_thread_fence(__ATOMIC_RELAXED)/"
    "fence_release|s/__atomic_thread_fence(__ATOMIC_RELEASE)/__atomic_thread_fence(__ATOMIC_RELAXED)/"
    # Orderings that may be redundant ONE AT A TIME because another provides the
    # hand-over, so each GROUP that could be the sole provider is weakened too.
    "threshold|s/__atomic_load_n(p0, __ATOMIC_SEQ_CST)/__atomic_load_n(p0, __ATOMIC_RELAXED)/;s/__atomic_store_n(p0, p1, __ATOMIC_SEQ_CST)/__atomic_store_n(p0, p1, __ATOMIC_RELAXED)/"
    "rmw|s/__ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)/__ATOMIC_RELAXED, __ATOMIC_RELAXED)/;s/__atomic_fetch_add(p0, p1, __ATOMIC_ACQ_REL)/__atomic_fetch_add(p0, p1, __ATOMIC_RELAXED)/;s/__atomic_fetch_or(p0, p1, __ATOMIC_ACQ_REL)/__atomic_fetch_or(p0, p1, __ATOMIC_RELAXED)/"
    "acquire_release|s/__atomic_load_n(p0, __ATOMIC_ACQUIRE)/__atomic_load_n(p0, __ATOMIC_RELAXED)/;s/__atomic_store_n(p0, p1, __ATOMIC_RELEASE)/__atomic_store_n(p0, p1, __ATOMIC_RELAXED)/"
    "all|s/__ATOMIC_ACQ_REL/__ATOMIC_RELAXED/g;s/__ATOMIC_ACQUIRE/__ATOMIC_RELAXED/g;s/__ATOMIC_RELEASE/__ATOMIC_RELAXED/g;s/__ATOMIC_SEQ_CST/__ATOMIC_RELAXED/g"
)

# The C++ runtime has no hosted-atomics layer to weaken: its orderings are the
# `std::memory_order_*` written at each call. A mutant therefore rewrites those in
# a copy of the queue headers. The names are not the C names, because the sets are
# not the same: `acquire` weakens every acquire the runtime writes, the loads and
# the failure order of a compare-and-swap together, where the C `load_acquire`
# weakens a family of functions and leaves the compare-and-swap alone.
CXX_MUTANTS=(
    "acquire|s/std::memory_order_acquire/std::memory_order_relaxed/g"
    "release|s/std::memory_order_release/std::memory_order_relaxed/g"
    "acq_rel|s/std::memory_order_acq_rel/std::memory_order_relaxed/g"
    "seq_cst|s/std::memory_order_seq_cst/std::memory_order_relaxed/g"
    "acquire_release|s/std::memory_order_acquire/std::memory_order_relaxed/g;s/std::memory_order_release/std::memory_order_relaxed/g"
    # The broadcast log's two fences alone (see the C `fence_acquire` and
    # `fence_release`): `acquire` and `release` above weaken them together with
    # the loads and stores, which can be caught for a reason that has nothing to do
    # with a fence.
    "fence_acquire|s/atomic_thread_fence(std::memory_order_acquire)/atomic_thread_fence(std::memory_order_relaxed)/"
    "fence_release|s/atomic_thread_fence(std::memory_order_release)/atomic_thread_fence(std::memory_order_relaxed)/"
    "all|s/std::memory_order_acq_rel/std::memory_order_relaxed/g;s/std::memory_order_acquire/std::memory_order_relaxed/g;s/std::memory_order_release/std::memory_order_relaxed/g;s/std::memory_order_seq_cst/std::memory_order_relaxed/g"
)

# ── THE KEY OF A RUN (docs/adr/0250, D1) ──────────────────────────
#
# What a run's answer is a function of: GenMC and the clang it compiles with,
# each by its version and the digest of the program this gate starts; GenMC's
# options and the language's standard; and the text the preprocessor makes of
# the source with the gate's own flags. So a header moves the runs that read what
# changed in it and no other, and a comment moves none. `__FILE__` and
# `__LINE__`, which an `assert` writes into that text, are made the same
# everywhere: they say where a failure stands and not whether there is one, and
# the file is one of `$WORK`.
#
# GenMC gives clang flags of its own beside these. They are a function of its
# version, and what they can turn is a source that asks for a macro GenMC defines,
# which the text above would not show, so no source here may ask for one.
if [[ "$MODE" != whole ]]; then
    CLANG="${GENMC_CLANG:-/usr/lib/llvm-${GENMC_LLVM_MAJOR:-19}/bin/clang}"
    [[ -x "$CLANG" ]] || sce_gate_cannot_run "no clang at $CLANG, which names a run by the text it reads"
    if grep -rnE '^[[:space:]]*#.*__(CONFIG_)?GENMC' "$HARNESS_DIR" "$CXX_HARNESS_DIR" \
        backends/c/forge-runtime/include backends/c/runtime/include "$CXX_INCLUDE_DIR"; then
        sce_gate_fail "a source asks for a macro of GenMC's, which the key of a run does not hold"
    fi
    GENMC_DIGEST="$(sha256sum "$GENMC")"
    CLANG_DIGEST="$(sha256sum "$CLANG")"
    CLANG_VERSION="$("$CLANG" --version | sed -n '1p')"
    RUN_TOOLS=(--tool "genmc=$GENMC_REV@${GENMC_DIGEST%% *}" --tool "clang=$CLANG_VERSION@${CLANG_DIGEST%% *}")
fi

# The name the harness loops below gave the run that is being made (`start_run`).
RUN_ID=""

# The key of `$RUN_ID`, into `$RUN_KEY`: `$1` its source, `$2` the language and its
# standard, further arguments the compiler flags GenMC is given.
RUN_KEY=""
name_run() {
    local source="$1" standard="$2" text="$WORK/$RUN_ID.i"
    shift 2
    "$CLANG" -E -P -D__LINE__=0 '-D__FILE__=""' -Wno-builtin-macro-redefined \
        "$@" "$source" -o "$text" || sce_gate_fail "$RUN_ID: clang could not read $source"
    # Where a comment stood the preprocessor leaves the empty line it was on.
    sed -i '/^[[:space:]]*$/d' "$text"
    RUN_KEY="$(python3 "$KEPT_RUNS" key "${RUN_TOOLS[@]}" "${GENMC_OPTIONS[@]/#/--argument=}" \
        "--argument=$standard" --file "source=$text")" || sce_gate_fail "$RUN_ID: the run has no key"
}

# Whether the log `$1` holds an answer, GenMC having ended with `$GENMC_STATUS`:
# it explored and found no error, or it explored and named one. Everything else
# (a source that does not compile, an internal failure, a run that was ended) is
# no answer, and no record is made of it.
is_an_answer() {
    grep -q 'Transformation complete' "$1" || return 1
    if (( GENMC_STATUS == 0 )); then
        grep -q 'No errors were detected' "$1"
    else
        grep -qE 'Error: ' "$1"
    fi
}

# Leaves the run just made as a record, after `$2` seconds, its log `$1`. One that
# is made again though the store answers it is held to its record first: how it
# ended, the error it named and the executions it explored.
keep_run() {
    local log="$1" seconds="$2" answer="$WORK/$RUN_ID.answer"
    is_an_answer "$log" || return 0
    { grep -oE 'Error: [^!]*' "$log" || true
      grep -E '^Number of (complete|blocked) executions' "$log" || true; } >"$answer"
    if [[ -e "$KEPT/plan/again/$RUN_KEY.json" ]]; then
        python3 "$KEPT_RUNS" same --store "$KEPT/plan/again" --key "$RUN_KEY" --status "$GENMC_STATUS" \
            --answer "$answer" --into "$KEPT/made" \
            || sce_gate_fail "$RUN_ID: made again, the run did not answer what its record says"
        echo "  $RUN_ID: made again, and answered what its record says"
    fi
    python3 "$KEPT_RUNS" keep --into "$KEPT/made" --key "$RUN_KEY" --name "$RUN_ID" --status "$GENMC_STATUS" \
        --seconds "$seconds" --workers 1 --answer "$answer" --output "$log" \
        || sce_gate_fail "$RUN_ID: the run could not be kept"
}

# Runs GenMC on `$1` into `$2` and leaves GenMC's exit status in `$GENMC_STATUS`.
# `$3` names the language, `c` or `cxx`; any further arguments are compiler flags
# placed BEFORE the language's own, which is how a C++ mutant's copy of the
# headers is found ahead of the real ones.
#
# A gate that plans starts no GenMC: a run the store answers is read into `$2` as
# if it had just been made, and of one it does not answer this returns 1: there is
# nothing to judge, and the run is named as missing.
run_genmc() {
    local source="$1" log="$2" language="$3" standard started kept
    local -a flags
    shift 3
    case "$language" in
        c)   standard=c; flags=("$@" "${INCLUDES[@]}") ;;
        cxx) standard="$CXX_STANDARD"; flags=("$@" "${CXX_FLAGS[@]}") ;;
        *)   sce_gate_fail "run_genmc: unknown language '$language'" ;;
    esac
    if [[ "$MODE" != whole ]]; then
        name_run "$source" "$standard" "${flags[@]}"
        echo "$RUN_KEY" >"$RUN_DIR/$RUN_ID.key"
    fi
    if [[ "$MODE" == plan ]]; then
        if ! kept="$(python3 "$KEPT_RUNS" read --store "$KEPT/store" --key "$RUN_KEY" --output "$log")"; then
            : >"$RUN_DIR/$RUN_ID.missing"
            return 1
        fi
        GENMC_STATUS="${kept%% *}"
        echo "  $RUN_ID: read, it was made at ${kept#* }"
        return 0
    fi
    if [[ "$MODE" == part && "$RUN_KEY" != "${PART_KEYS[$RUN_ID]}" ]]; then
        sce_gate_fail "$RUN_ID: the plan named ${PART_KEYS[$RUN_ID]} and this part reads $RUN_KEY: the two are not of one tree and one image"
    fi
    GENMC_STATUS=0
    started="$SECONDS"
    "$GENMC" "${GENMC_OPTIONS[@]}" -- "${flags[@]}" "$source" >"$log" 2>&1 || GENMC_STATUS=$?
    if [[ "$MODE" == part ]]; then
        keep_run "$log" "$((SECONDS - started))"
    fi
}

# The name a harness is reported under: the C ones by their file's stem, as they
# always were, and the C++ ones with `.cpp`, so that a C++ harness of the same
# name as a C one (`spsc_slot_reuse`) is not mistaken for it, in the output or in
# the logs.
harness_name() {
    local name
    name="$(basename "$1")"
    case "$name" in
        *.cpp) printf '%s\n' "$name" ;;
        *)     printf '%s\n' "${name%.c}" ;;
    esac
}

# The verdict of a run that PASSED is only worth reading if the program ran its
# threads: the graph must hold a thread-create for each thread the harness makes.
require_threads() {
    local log="$1" want="$2" got
    got="$(grep -c 'THREAD_CREATE' "$log" || true)"
    (( got >= want )) || sce_gate_fail "$log: the explored graph has $got thread-create event(s), the harness makes $want: the verdict describes a program that never started its threads"
}

# The baseline of one harness: it passes, it started its threads, and GenMC said
# it found no error. `$1` is the harness, `$2` its language; further arguments are
# compiler flags, placed as `run_genmc` places them.
check_baseline() {
    local harness="$1" language="$2" name threads
    shift 2
    name="$(harness_name "$harness")"
    threads="$(sed -n 's/^\/\* THREADS: \([0-9]*\) \*\/$/\1/p' "$harness")"
    [[ -n "$threads" ]] || sce_gate_fail "$harness has no '/* THREADS: n */' line naming the threads it makes"

    run_genmc "$harness" "$WORK/$name.log" "$language" "$@" || return 0
    (( GENMC_STATUS == 0 )) || { cat "$WORK/$name.log"; sce_gate_fail "$name: GenMC found an error in the runtime (status $GENMC_STATUS)"; }
    require_threads "$WORK/$name.log" "$threads"
    grep -q 'No errors were detected' "$WORK/$name.log" || sce_gate_fail "$name: GenMC did not say it found no errors"
}

# What one mutant's run says, given that `run_genmc` has just left its status in
# `$GENMC_STATUS`. `$1` is the harness, `$2` the mutant's label, `$3` its log.
judge_mutant() {
    local harness="$1" label="$2" log="$3" name
    name="$(harness_name "$harness")"
    # ⚠ A MUTANT IS CAUGHT ONLY WHEN GENMC SAYS SO. A non-zero status is not
    # that: GenMC also exits non-zero when the program does not compile, and
    # this gate's first version read a mutant harness that could not find its
    # own host file (a path built twice) as "caught", for all seven mutants.
    # Measured 2026-10-10 by running one mutant by hand, which GenMC passed.
    # So the report must show GenMC got as far as exploring (`Transformation
    # complete`) and name an error it found. The error is looked for
    # ANYWHERE in the line, not at its start: GenMC writes it to stderr and
    # the graph to stdout, both into this one log, and a caught mutant
    # printed `(1, 13): Rna (, 0) [(1, 5)]Error: Non-atomic race!` on one
    # line (measured 2026-10-10), which `^Error` called "no error found".
    if (( GENMC_STATUS != 0 )); then
        grep -q 'Transformation complete' "$log" \
            || { cat "$log"; sce_gate_fail "$name: mutant '$label' did not even reach exploration; its failure says nothing about the runtime"; }
        grep -qE 'Error: ' "$log" \
            || { cat "$log"; sce_gate_fail "$name: mutant '$label' exited $GENMC_STATUS without reporting a memory-model error"; }
    fi
    if (( GENMC_STATUS == 0 )); then
        # Surviving is not always a hole in the harness: an ordering a
        # second one already provides is redundant for THIS scenario. The
        # gate asks only the mutants named `required` in the harness.
        if grep -q "^/\\* REQUIRED: .*\\b$label\\b" "$harness"; then
            sce_gate_fail "$name: mutant '$label' SURVIVED, and the harness says it must be caught"
        fi
        echo "  $name: mutant '$label' survived (the harness does not require it)"
    else
        echo "  $name: mutant '$label' caught"
    fi
}

# ── THE RUNS, SIDE BY SIDE ────────────────────────────────────────
#
# Every GenMC run below is independent of every other (a harness and one copy of
# the atomics or headers, each in a file of its own under `$WORK`), and GenMC
# explores on one thread. Run one after another, the 189 runs of nine C and six
# C++ harnesses held a landing's last unit for over twenty minutes on a 32-core
# machine while the unit used one core of the eight it was granted (measured
# 2026-11-24, item 413). So the runs go side by side, as many at once as the
# run was granted cores (`sce_build_jobs`). Memory does not bound it: a run
# peaked at 58 MB over 90 s of sampling the same day, against the gate's 5 GB.
#
# What can fail before a run starts (a mutant's sed program that no longer
# matches, a harness that names no thread count) is still judged here, in this
# shell, before anything is started. Each run writes its report to a file of its
# own, and the reports are printed in the order the runs were named, so the log
# reads as it did when they ran one after another; the gate fails naming every
# run that failed, not only the first.
#
# Those reports come after the last run has ended, so each run also says at once
# that it started, and that it ended with what status after how many seconds. A
# gate that is cut off is then read: the runs it was in are the ones that started
# and never ended. Before these lines a part cut at its lane's limit held one line
# of the gate, that it was running: from 2026-11-28 to 2026-12-26 no run of the
# lane reached a verdict, and none of them says which run of GenMC took the hours.
# The count of executions beside it is GenMC's own: two runs of one source that
# explore the same number are what says that GenMC takes them in one fixed order.
RUN_DIR="$WORK/runs"
mkdir -p "$RUN_DIR"
RUN_IDS=()
PARALLEL="$(sce_build_jobs)"

# ── IN PARTS (docs/adr/0250, D5) ──────────────────────────────────
#
# A part makes the runs its plan gave it, by name, and judges everything else as
# the gate does whole: every harness is read and every mutant's program is
# checked to match, in every part and in the plan. A name of the part that no
# harness here gives is a red, below.
RUNS_NAMED=0
declare -A PART_KEYS=()
if [[ "$MODE" == part ]]; then
    [[ -f "$KEPT/plan/part-$PART" ]] || sce_gate_fail "there is no part $PART in $KEPT/plan"
    while read -r key id; do
        PART_KEYS["$id"]="$key"
    done <"$KEPT/plan/part-$PART"
fi

start_run() {
    local id="$1"
    shift
    RUNS_NAMED=$((RUNS_NAMED + 1))
    if [[ "$MODE" == part && -z "${PART_KEYS[$id]:-}" ]]; then
        return 0
    fi
    RUN_IDS+=("$id")
    # Read by what the run calls, in the subshells started below.
    RUN_ID="$id"
    while (( $(jobs -pr | wc -l) >= PARALLEL )); do
        wait -n || true
    done
    if [[ "$MODE" == plan ]]; then
        {
            rc=0
            ( "$@" ) >"$RUN_DIR/$id.out" 2>&1 || rc=$?
            echo "$rc" >"$RUN_DIR/$id.rc"
        } &
        return 0
    fi
    echo "  $id: started (run $RUNS_NAMED)"
    {
        rc=0
        SECONDS=0
        ( "$@" ) >"$RUN_DIR/$id.out" 2>&1 || rc=$?
        echo "$rc" >"$RUN_DIR/$id.rc"
        explored="$(sed -n 's/^Number of complete executions explored: \([0-9]*\).*/\1/p' "$WORK/$id.log" 2>/dev/null)" || true
        said="$(wc -c 2>/dev/null <"$WORK/$id.log")" || said=0
        echo "  $id: ended with $rc after $SECONDS s${explored:+, $explored execution(s) explored}, $said byte(s) of output"
    } &
}

# One mutant's run and its verdict: `$1` the harness, `$2` the label, `$3`
# the source GenMC reads, `$4` the log, `$5` the language, and any further
# arguments the compiler flags `run_genmc` places first.
mutant_run() {
    local harness="$1" label="$2" source="$3" log="$4" language="$5"
    shift 5
    run_genmc "$source" "$log" "$language" "$@" || return 0
    judge_mutant "$harness" "$label" "$log"
}

if [[ "$MODE" == plan ]]; then
    sce_gate_step "naming the runs of the GenMC harnesses and their mutants, and reading what is kept"
else
    sce_gate_step "running the GenMC harnesses and their mutants, $PARALLEL at a time"
fi

checked=0

for harness in "$HARNESS_DIR"/*.c; do
    name="$(basename "$harness" .c)"
    start_run "$name" check_baseline "$harness" c

    for mutant in "${MUTANTS[@]}"; do
        label="${mutant%%|*}"
        program="${mutant#*|}"
        if [[ ! -e "$WORK/host_$label.c" ]]; then
            sed "$program" "$HOST_ATOMICS" >"$WORK/host_$label.c"
            cmp -s "$HOST_ATOMICS" "$WORK/host_$label.c" && sce_gate_fail "mutant $label changed nothing in $HOST_ATOMICS: its sed program no longer matches the file"
        fi
        # `$WORK` is already absolute (`mktemp -d`), so it is the path as it is.
        sed "s#\"../conformance/sce_atomic_host.c\"#\"$WORK/host_$label.c\"#" "$harness" >"$WORK/${name}_$label.c"
        start_run "${name}_$label" mutant_run "$harness" "$label" \
            "$WORK/${name}_$label.c" "$WORK/${name}_$label.log" c
    done
    checked=$((checked + 1))
done

(( checked > 0 )) || sce_gate_fail "no GenMC harness found under $HARNESS_DIR"

# The C++ harnesses, when there are any; the C ones above are required.
#
# A harness that carries `/* CXX_STRONG_CAS */` is run, baseline and mutants alike,
# against a copy of the queue headers whose `compare_exchange_weak` is rewritten to
# `compare_exchange_strong`. A weak compare-and-swap may fail spuriously, and GenMC
# makes every spurious failure an execution of its own: a loop that retries one,
# which the LSCQ's `catch_up` is, has an execution for each number of failures, and
# the ones past the unroll bound are KILLed, after which GenMC stops with an
# internal failure (`Internal check failed: it != result.end()` in
# `calculateReplaySchedule`) before it has explored what the harness is for
# (measured 2026-10-11, the C++ LSCQ with a single thread and no concurrency at
# all). GenMC strengthens a weak compare-and-swap itself only in the simple loop
# shape it recognises, and says when it could not. The copy is what the harness
# then judges, so what is NOT judged is a spurious failure: a strong compare-and-swap
# never fails without cause, and every loop here retries one, so the orderings the
# harness checks are the same, and a hand-over that only a spurious failure could
# break is not seen. The harness says so in its own header. Only a harness that
# needs it declares it: the others are read as they ship.
for harness in "$CXX_HARNESS_DIR"/*.cpp; do
    [[ -e "$harness" ]] || continue
    name="$(harness_name "$harness")"

    source_dir="$CXX_INCLUDE_DIR"
    baseline_flags=()
    if grep -q '^/\* CXX_STRONG_CAS \*/' "$harness"; then
        mkdir -p "$WORK/inc_strong_$name/sce/forge"
        changed=0
        for header in "${CXX_MUTATED_HEADERS[@]}"; do
            sed 's/compare_exchange_weak/compare_exchange_strong/g' "$CXX_INCLUDE_DIR/sce/forge/$header" >"$WORK/inc_strong_$name/sce/forge/$header"
            cmp -s "$CXX_INCLUDE_DIR/sce/forge/$header" "$WORK/inc_strong_$name/sce/forge/$header" || changed=1
        done
        (( changed == 1 )) || sce_gate_fail "$name declares CXX_STRONG_CAS, but ${CXX_MUTATED_HEADERS[*]} hold no compare_exchange_weak: the declaration is stale"
        source_dir="$WORK/inc_strong_$name"
        baseline_flags=(-I "$source_dir")
    fi
    start_run "$name" check_baseline "$harness" cxx "${baseline_flags[@]+"${baseline_flags[@]}"}"

    for mutant in "${CXX_MUTANTS[@]}"; do
        label="${mutant%%|*}"
        program="${mutant#*|}"
        # A copy of the queue headers under `sce/forge/`, found ahead of the real
        # include directory, with the orderings rewritten. At least one of them
        # must have changed, or the program no longer matches what the runtime
        # writes and the mutant is a copy. A harness that reads the strengthened
        # copy has its mutants made from that copy, so the baseline and the mutant
        # differ in the ordering and in nothing else.
        mkdir -p "$WORK/inc_${name}_$label/sce/forge"
        changed=0
        for header in "${CXX_MUTATED_HEADERS[@]}"; do
            sed "$program" "$source_dir/sce/forge/$header" >"$WORK/inc_${name}_$label/sce/forge/$header"
            cmp -s "$source_dir/sce/forge/$header" "$WORK/inc_${name}_$label/sce/forge/$header" || changed=1
        done
        (( changed == 1 )) || sce_gate_fail "C++ mutant $label changed nothing in ${CXX_MUTATED_HEADERS[*]}: its sed program no longer matches the headers"
        start_run "${name}_$label" mutant_run "$harness" "$label" "$harness" \
            "$WORK/${name}_$label.log" cxx -I "$WORK/inc_${name}_$label"
    done
    checked=$((checked + 1))
done

wait

failed=()
for id in "${RUN_IDS[@]}"; do
    cat "$RUN_DIR/$id.out"
    [[ "$(cat "$RUN_DIR/$id.rc" 2>/dev/null)" == 0 ]] || failed+=("$id")
done

# The plan is written before a red of what was read is said, so the parts make
# what is missing beside it.
if [[ "$MODE" == plan ]]; then
    mkdir -p "$KEPT/plan"
    for list in named missing read; do
        : >"$KEPT/plan/$list"
    done
    for id in "${RUN_IDS[@]}"; do
        [[ -s "$RUN_DIR/$id.key" ]] || sce_gate_fail "$id: the run could not be named, so nothing is planned"
        run="$(cat "$RUN_DIR/$id.key") $id"
        echo "$run" >>"$KEPT/plan/named"
        if [[ -e "$RUN_DIR/$id.missing" ]]; then
            echo "$run" >>"$KEPT/plan/missing"
        else
            echo "$run" >>"$KEPT/plan/read"
        fi
    done
    python3 "$KEPT_RUNS" plan --missing "$KEPT/plan/missing" --read "$KEPT/plan/read" \
        --store "$KEPT/store" --into "$KEPT/plan" || sce_gate_fail "the missing runs could not be shared out"
fi

(( ${#failed[@]} == 0 )) || sce_gate_fail "${#failed[@]} of ${#RUN_IDS[@]} GenMC run(s) failed: ${failed[*]}"

case "$MODE" in
    whole)
        echo "genmc-queue: $checked harness(es) pass and every required mutant is caught"
        ;;
    plan)
        echo "genmc-queue: $checked harness(es), $RUNS_NAMED run(s) named; what was read passes and catches every required mutant"
        ;;
    part)
        (( ${#RUN_IDS[@]} == ${#PART_KEYS[@]} )) \
            || sce_gate_fail "part $PART names ${#PART_KEYS[@]} run(s) and the harnesses give ${#RUN_IDS[@]} of them"
        echo "genmc-queue: part $PART, ${#RUN_IDS[@]} of the $RUNS_NAMED run(s) of $checked harness(es), pass and catch every required mutant"
        ;;
esac
