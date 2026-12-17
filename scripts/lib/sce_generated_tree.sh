#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Which files of a generated tree the generator wrote, and how a regeneration
# replaces them, so that a file the generator no longer writes leaves the tree
# with the regeneration that stopped writing it.
#
# A regeneration that only writes what the generator produces now never removes
# what it produced before. Measured 2026-10-21: when the escaping of a
# synthesized invoke id changed (`invokedChild` became `0zinvokedzuchild`),
# regenerating the W3C trees wrote `test192__sce_synth_invoke__0zinvokedzuchild_sm.rs`
# and its Kotlin twin beside the old `..._invokedChild_sm.rs` and
# `...invokedChildSm.kt`. Both old files stayed committed for days.
# `regen-reproduces` compared the files a run wrote and could not see one it no
# longer wrote; what finally refused them was a sourcemap test reading their
# markers.
#
# So a regeneration REPLACES a tree's generated set instead of writing over it,
# in one of two shapes:
#
#   * A script that generates into a fresh directory and copies the result in
#     calls `sce_generated_tree_clear` on the directory it copies into, just
#     before the copy. That replaced a `find -name <pattern> -delete` in every
#     regen script: a pattern names the files of the day, and a transition
#     function, a sourcemap or a child the pattern did not name stayed behind.
#   * A run that writes its trees in place -- `sce-codegen generate-w3c`, and
#     each step of `regen_all_committed_trees.sh` -- sets the generated files
#     of its trees aside with `sce_generated_tree_stash` first and ends with
#     `sce_generated_tree_settle`. A file the run wrote again with the same
#     bytes gets its old copy back, so its mtime still says when its bytes last
#     changed (the reason the generator leaves an unchanged file alone); a file
#     it rewrote keeps the new bytes; a file it did not write again is gone,
#     and the settle names it. A run that FAILED proves nothing about what it
#     no longer writes, so then every file is put back as it was.
#
# A file is generated when it says so, never when its name looks generated, so a
# hand-written test, harness or build file beside generated ones is not touched.
# What says so, by what each producer writes (`sce_generated_file`):
#
#   * the drift header's banner on the first line, behind the language's
#     comment prefix: `// SCE-GENERATED <dash> DO NOT EDIT`, `# ...` for Python
#     (`HEADER_BANNER` in sce-build/src/forge/drift.rs). The generator puts it
#     on every `.rs .kt .go .py .h .c .cpp` it writes;
#   * `GENERATED -- DO NOT EDIT` on the first line: the module index each Rust
#     regen script writes for its directory, and the generator's own aggregator
#     and test files that carry no drift header;
#   * `sce_sourcemap.json` holding a `"source_hash"` member: the sidecar the
#     generator writes beside every machine directory, which as JSON cannot
#     carry a comment header and states its provenance in that member instead;
#   * a `.scxml` that is exactly the stub the generator writes for a hybrid
#     invoke's child under its own name (`HybridInvokeInfo::stub_document` in
#     sce-build/src/model.rs). The stub is a document the generator reads back,
#     so it carries no header either.
#
# `a_regeneration_removes_what_it_no_longer_writes` (sce-build/tests) holds each
# rule to what the generator writes and holds every file of the committed W3C
# trees to being recognised by one of them.

# Whether FILE is generator output, by the rules above.
sce_generated_file() {
    local file="$1" first="" name stem content
    [[ -f "$file" && ! -L "$file" ]] || return 1
    IFS= read -r first < "$file" || true
    case "$first" in
        *"SCE-GENERATED "*"DO NOT EDIT"* | *"GENERATED -- DO NOT EDIT"*)
            return 0
            ;;
    esac
    name="${file##*/}"
    case "$name" in
        sce_sourcemap.json)
            grep -q '"source_hash"' -- "$file"
            return
            ;;
        *.scxml)
            stem="${name%.scxml}"
            content="$(<"$file")"
            [[ "$content" == "<?xml version=\"1.0\"?>
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" name=\"$stem\" initial=\"final\" version=\"1.0\">
  <final id=\"final\"/>
</scxml>" ]]
            return
            ;;
    esac
    return 1
}

# Print every generated file under each ROOT, one per line, in a stable order;
# with --shallow, only the files directly inside each ROOT. A ROOT that does not
# exist holds none.
sce_generated_tree_files() {
    local depth=() root file
    if [[ "${1:-}" == "--shallow" ]]; then
        depth=(-maxdepth 1)
        shift
    fi
    for root in "$@"; do
        [[ -d "$root" ]] || continue
        while IFS= read -r -d '' file; do
            if sce_generated_file "$file"; then
                printf '%s\n' "$file"
            fi
        done < <(find "$root" -mindepth 1 ${depth[@]+"${depth[@]}"} -type f -print0 | LC_ALL=C sort -z)
    done
}

# Remove every generated file directly inside each DIR; with --recursive, every
# one at any depth, and then each directory that leaves empty. The
# fresh-directory shape: called on the directory a script is about to copy a
# fresh generation into, so that the directory ends up holding what this run
# produced and what was written by hand, and nothing an earlier run produced.
sce_generated_tree_clear() {
    local scope=--shallow dir file
    if [[ "${1:-}" == "--recursive" ]]; then
        scope=""
        shift
    fi
    for dir in "$@"; do
        while IFS= read -r file; do
            rm -f -- "$file"
        done < <(sce_generated_tree_files $scope "$dir")
        if [[ -z "$scope" && -d "$dir" ]]; then
            find "$dir" -mindepth 1 -type d -empty -delete
        fi
    done
}

# The steps of `regen_all_committed_trees.sh`, one per line, in the order a run
# of every step takes them. A step owns its trees: no other step writes into
# them or reads what it writes there, so a step can run on its own, on any
# machine, and the steps can run at once. Each is run by one bx action of
# bx.toml, whose `run` is the script given that action's steps: `regen-trees`
# for the steps that have only the generator in common, `regen-<step>` for each
# other (`a_regeneration_removes_what_it_no_longer_writes` holds the two lists
# to each other). Which steps share an action is said by its `run` alone.
#
# `runtime-rust` comes first. Its tree is the one the generator is compiled
# from (the Rust runtime is a dependency of sce-build), so a step after it that
# builds the generator, or a run that began by deleting a sample of generated
# files (`regen-reproduces`), needs it written before anything compiles. A step
# that uses the generator after it resolves the generator again
# (`step_runtime_rust`), and the action `regen-trees` names it last instead, so
# that no step of a landing is ever after it.
#
# The other runtimes' engine trees (`runtime-kotlin`, `runtime-go`,
# `runtime-python`, `runtime-swift`, `runtime-c`) follow it. Nothing the
# generator is built from is among them, so each is set aside and settled like
# any other tree; they are steps of their own because each runtime is a library
# of its own, which no other step writes into.
#
# `link-runtime` follows them: the Link runtime's transmit side, the seam
# `link_tx` and the enumerations it imports (docs/adr/0170, the amendment of
# order step 3, item 12). The generator is not built from it either, so it is
# set aside and settled as they are. `seam-conformance`, the seam a statechart
# calls and its proved body (docs/adr/0170, the amendment of order step 6), is
# set aside and settled the same way.
#
# The Rust test trees have no step: they are build outputs of the crates that
# compile them (`build.rs`, docs/adr/0097 landing 1), and no checkout holds them.
# Nor have the Swift test trees: the build tool plugin of backends/swift/tests
# writes them at the start of every build (docs/adr/0097, the amendment of
# 2026-12-16). Nor have the Kotlin test trees: the build of each module that
# compiles one writes it into the module's sources before it compiles
# (gradle/sce-generated-trees.gradle.kts, docs/adr/0097, the amendment of
# 2026-12-17). Nor have the Go integration trees: generate.sh beside them
# writes them before the tests that compile them run (`go generate
# ./integration`, the same amendment).
sce_regen_steps() {
    printf '%s\n' \
        runtime-rust \
        runtime-kotlin \
        runtime-go \
        runtime-python \
        runtime-swift \
        runtime-c \
        link-runtime \
        seam-conformance \
        go-w3c \
        python-w3c \
        python-integration \
        mesh-rust \
        mesh-cpp \
        mesh-kotlin \
        mesh-swift \
        mesh-swift-wss \
        specs \
        forge-goldens \
        embed-manifest \
        formal-models
}

# The trees STEP regenerates whole, relative to the repository root, one per
# line; with no STEP, the trees of every step. Every generated file under them
# is set aside when the step starts and has to be written again by that step,
# so a tree belongs to a step only when every file of it that is generated is
# written by that step. A step that writes none whole (the forge goldens, and
# the models of docs/formal, which share their directory with modules written
# by hand) has no tree here. The embed manifest's step writes the C++ engines' standard
# engine tree before it emits: the tree is a public header directory, so the
# manifest reads it, and a step reads nothing another step writes.
#
# `backends/python/tests/integration` is not here: its two trees are declared
# and not committed (tools/codegen/trees/python-integration.toml,
# python-static-datamodel.toml), so nothing committed is at stake, and
# `materialize --replace` removes what either no longer writes.
#
# `backends/rust/runtime/generated` (step `runtime-rust`) is not here either,
# though its step writes it whole: the generator is compiled from it, and a
# stash taken before the step resolves the generator would take away a module
# the generator's build compiles whenever the binary is stale. Its step is one
# `materialize --replace`, which removes what no action writes any more after
# the generator has run, inside the outputs of the step's action
# (`a_regeneration_removes_what_it_no_longer_writes` holds every declared
# tree's files to an action's outputs).
#
# The settle is per step for the same reason the trees are: each step's trees
# are declared outputs of the bx action that runs it, which is what lets a
# removal made on a build machine come back to the tree that asked for it. A
# removal judged after another step had run would be a change the action that
# made it does not declare (`a_regeneration_removes_what_it_no_longer_writes`
# holds every step's trees to its action's outputs).
sce_generated_trees() {
    local step
    if (( $# == 0 )); then
        while IFS= read -r step; do
            sce_generated_trees "$step" || return 1
        done < <(sce_regen_steps)
        return 0
    fi
    case "$1" in
        runtime-kotlin)
            printf '%s\n' backends/kotlin/runtime/src/commonMain/kotlin/generated
            ;;
        runtime-go)
            printf '%s\n' backends/go/runtime/generated
            ;;
        runtime-python)
            printf '%s\n' backends/python/runtime/sce_runtime/generated
            ;;
        runtime-swift)
            printf '%s\n' backends/swift/runtime/Sources/SceRuntime/Generated
            ;;
        runtime-c)
            printf '%s\n' backends/c/runtime/include/sce/generated \
                backends/c/runtime/seams/generated
            ;;
        link-runtime)
            printf '%s\n' backends/rust/link-runtime/src/generated
            ;;
        seam-conformance)
            printf '%s\n' backends/rust/seam-conformance/src/generated \
                backends/rust/seam-conformance/c11/generated
            ;;
        go-w3c)
            printf '%s\n' backends/go/tests/generated
            ;;
        python-w3c)
            printf '%s\n' backends/python/tests/generated
            ;;
        mesh-rust)
            printf '%s\n' \
                backends/rust/mesh/src/generated \
                backends/rust/mesh/src/generated_rate \
                backends/rust/mesh/examples/generated
            ;;
        mesh-cpp)
            printf '%s\n' sce/src/mesh/generated
            ;;
        mesh-kotlin)
            printf '%s\n' \
                backends/kotlin/mesh/src/commonMain/kotlin/generated \
                backends/kotlin/mesh/src/jvmTest/kotlin/com/sce/generated
            ;;
        mesh-swift)
            printf '%s\n' backends/swift/mesh/Sources/SceMesh/Generated
            ;;
        mesh-swift-wss)
            printf '%s\n' backends/swift/mesh-wss/Tests/SceMeshWssTests/Generated
            ;;
        specs)
            # A glob: one tree for each machine of the specs crate.
            printf '%s\n' sce-specs/src/*/generated
            ;;
        embed-manifest)
            # The C++ engines' standard engine tree (runtime-cpp.toml), a
            # public header directory the manifest reads.
            printf '%s\n' sce/include/generated
            ;;
        runtime-rust | python-integration | forge-goldens | formal-models)
            ;;
        *)
            echo "sce_generated_trees: no step named '$1'" >&2
            return 1
            ;;
    esac
}

# What STEP writes, relative to the repository root, one path per line: the
# trees it sets aside, and what it writes outside them -- the generator's own
# tree, the module lists beside the Mesh trees, and the files of the steps
# that own no tree. A bx action of several steps declares their outputs as one
# list, so this is what says which of them each step writes: a shard of
# `regen-reproduces` that runs some of an action's steps may take from the tree
# only what those put back (scripts/lib/workspace_shards.py, `regen_outputs`).
# `a_regeneration_removes_what_it_no_longer_writes` holds each output of an
# action to exactly one of its steps by this list.
sce_regen_step_writes() {
    case "$1" in
        runtime-rust)
            printf '%s\n' backends/rust/runtime/generated
            ;;
        mesh-rust)
            printf '%s\n' backends/rust/mesh/src/generated.rs \
                backends/rust/mesh/src/generated_rate.rs
            ;;
        python-integration)
            printf '%s\n' backends/python/tests/integration
            ;;
        forge-goldens)
            printf '%s\n' tests/forge/expected
            ;;
        embed-manifest)
            printf '%s\n' embed/MANIFEST.json embed/MANIFEST.inputs
            ;;
        formal-models)
            printf '%s\n' docs/formal
            ;;
    esac
    sce_generated_trees "$1"
}

# Where `sce_generated_tree_stash` set the files aside, and the trees it took
# them from. Empty when no stash is open. Kept when this file is sourced a
# second time, so a second `source` cannot drop an open stash on the floor.
SCE_GENERATED_TREE_STASH="${SCE_GENERATED_TREE_STASH:-}"
if [[ -z "$SCE_GENERATED_TREE_STASH" ]]; then
    SCE_GENERATED_TREE_ROOTS=()
fi

# Move every generated file under each ROOT aside, into a directory outside the
# repository, until `sce_generated_tree_settle` judges what the run wrote.
#
# Outside, because a directory inside the tree would read as an untracked
# change to a run that compares the tree with git, and a build machine running
# a regen action refuses a change outside the action's declared outputs.
sce_generated_tree_stash() {
    local stash file parent made="" count=0
    if [[ -n "$SCE_GENERATED_TREE_STASH" ]]; then
        echo "sce_generated_tree_stash: a stash is already open at $SCE_GENERATED_TREE_STASH" >&2
        return 1
    fi
    stash="$(mktemp -d "${TMPDIR:-/tmp}/sce-generated-tree.XXXXXX")" || return 1
    : > "$stash/list"
    # Recorded before the first move, so that a stash that fails half way is
    # settled -- put back -- like one that completed.
    SCE_GENERATED_TREE_STASH="$stash"
    SCE_GENERATED_TREE_ROOTS=("$@")
    while IFS= read -r file; do
        # Two ROOTs that overlap list a file twice; the first move took it.
        [[ -e "$file" ]] || continue
        parent="${file%/*}"
        if [[ "$parent" != "$made" ]]; then
            mkdir -p -- "$stash/tree/$parent" || return 1
            made="$parent"
        fi
        mv -- "$file" "$stash/tree/$file" || return 1
        printf '%s\0' "$file" >> "$stash/list"
        count=$((count + 1))
    done < <(sce_generated_tree_files "$@")
    echo "sce_generated_tree: set aside $count generated file(s); the run has to write each again" >&2
}

# Judge the files `sce_generated_tree_stash` set aside against what the run
# left, given the run's exit STATUS. Prints, on stderr, each generated file the
# run did not write again; it is not put back. A failed run (STATUS other than
# 0) gets every file put back instead.
#
# Returns non-zero only when a file could not be put back; the stash is then
# kept, and its path printed, so that nothing set aside is lost.
sce_generated_tree_settle() {
    local status="${1:-0}" stash="$SCE_GENERATED_TREE_STASH" file kept root failed=0
    local -a unproduced=()
    [[ -n "$stash" ]] || return 0
    while IFS= read -r -d '' file; do
        kept="$stash/tree/$file"
        if [[ "$status" != 0 ]]; then
            if ! { mkdir -p -- "${file%/*}" && mv -f -- "$kept" "$file"; }; then
                failed=1
            fi
        elif [[ -e "$file" ]]; then
            # Written again. The same bytes get the old file back, mtime and
            # all; new bytes stay, and the old copy goes with the stash.
            if cmp -s -- "$kept" "$file" && ! mv -f -- "$kept" "$file"; then
                failed=1
            fi
        else
            unproduced+=("$file")
        fi
    done < "$stash/list"
    if [[ "$status" == 0 ]]; then
        if (( ${#unproduced[@]} > 0 )); then
            echo "sce_generated_tree: removed ${#unproduced[@]} generated file(s) the run did not write again:" >&2
            printf '  %s\n' "${unproduced[@]}" >&2
        fi
        for root in ${SCE_GENERATED_TREE_ROOTS[@]+"${SCE_GENERATED_TREE_ROOTS[@]}"}; do
            if [[ -d "$root" ]]; then
                find "$root" -mindepth 1 -type d -empty -delete 2>/dev/null || true
            fi
        done
    else
        echo "sce_generated_tree: the run failed (status $status); every generated file set aside was put back" >&2
    fi
    SCE_GENERATED_TREE_STASH=""
    SCE_GENERATED_TREE_ROOTS=()
    if (( failed )); then
        echo "sce_generated_tree: a file could not be put back; everything set aside is kept at $stash" >&2
        return 1
    fi
    rm -rf -- "$stash"
}

# For `trap sce_generated_tree_on_exit EXIT` after a stash: settle with the
# status the script is exiting with, and exit with it -- or with 1 when the
# settle itself failed, so a tree left half put back is not reported as done.
sce_generated_tree_on_exit() {
    local status=$?
    if ! sce_generated_tree_settle "$status" && (( status == 0 )); then
        status=1
    fi
    exit "$status"
}

# The tracked files missing from the work tree at DIR (default: the current
# directory). Run after a regeneration in a clean checkout, these are the
# committed generated files the regeneration no longer produces, which it
# therefore removed; `regen-reproduces` fails naming each one.
sce_generated_tree_unproduced() {
    git -C "${1:-.}" ls-files --deleted
}
