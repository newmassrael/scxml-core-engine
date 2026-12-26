#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Every test a module of a Rust source declares, held to have run and passed.
#
# A gate that runs one module's tests names the module, and libtest reads the
# name as a filter: one that matches nothing, or fewer tests than the module
# holds, ends 0. The gate cannot hold a count instead, because a number written
# by hand is right until the module gains a test: on 2026-12-26 a run whose
# eight models all passed was refused by a gate that waited for six. So the
# tests a run must have passed are read from the source that declares them, and
# each is looked for in the run's output by its name.
#
# Sourced by a gate script after scripts/gates/lib.sh, whose functions it
# calls:
#
#     sce_gate_module_tests_passed <log> <source> <path of the module>
#
# <log> is the output of the run, <source> the Rust file the module is written
# in, and the path is the module's as libtest writes it
# (`pool::tests::loom_models`), whose last part names the module in the source.
# Written for bash 3.2, as the gate library is.

# sce_module_tests <source> <module>: the name of each `#[test]` function
# written in the module itself, one to a line. The source is read as rustfmt
# writes it, which the pre-commit hook holds it to: the module closes on the
# first `}` at its own indentation, and an attribute has a line of its own.
sce_module_tests() {
    awk -v module="$2" '
        !within {
            opening = $0
            sub(/^ */, "", opening)
            if (opening == "mod " module " {") {
                within = 1
                closing = substr($0, 1, length($0) - length(opening)) "}"
            }
            next
        }
        $0 == closing { exit }
        /^ *#\[test\]$/ { test = 1; next }
        test && match($0, /fn [A-Za-z0-9_]+/) {
            print substr($0, RSTART + 3, RLENGTH - 3)
            test = 0
        }
    ' "$1"
}

sce_gate_module_tests_passed() {
    local log="$1" source="$2" path="$3" name declared=0 missing=""
    while IFS= read -r name; do
        declared=$((declared + 1))
        grep -qxF "test $path::$name ... ok" "$log" || missing="$missing $name"
    done < <(sce_module_tests "$source" "${path##*::}")
    (( declared > 0 )) \
        || sce_gate_fail "$source declares no test in a module ${path##*::}, so nothing says which tests of $path must have run"
    [[ -z "$missing" ]] \
        || sce_gate_fail "of the $declared test(s) $source declares in $path, these did not run and pass:$missing"
    sce_gate_step "the $declared test(s) of $path ran and passed"
}
