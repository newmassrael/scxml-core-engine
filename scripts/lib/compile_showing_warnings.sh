#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Compile, and where a warning alone refused it and the caller asks for warnings
# shown, compile again without the refusal.
#
#   compile_showing_warnings.sh [<compiler cache>] <compiler> <argument>...
#
# A CMake compiler launcher (CMAKE_<LANG>_COMPILER_LAUNCHER), which
# scripts/prepare_ctest_tree.sh puts in front of the compilers of the tree the
# mutation rounds build in. SCE's own C and C++ is compiled with -Werror. A round
# asks whether a test notices a mutation, and a mutant that leaves a variable
# unread would be refused by a lint before a test ran (docs/adr/0053, the
# amendment on mutation rounds).
#
# Only where SCE_COMPILER_WARNINGS=shown, which scripts/mutate sets for what a
# round starts. Without it this runs the command it is given and nothing more,
# so a gate that builds in a tree a round prepared refuses what it always does.
#
# WHY THE COMPILE IS TRIED AS IT STANDS FIRST. A compile cache answers for the
# same arguments. The true code's arguments are those the gates compile it with,
# so what a round builds of it, which is nearly everything it builds, is in the
# cache the C++ suite filled. A tree configured without -Werror would share none
# of that. A mutant that warns is compiled twice.

[[ "${SCE_COMPILER_WARNINGS:-}" == shown ]] || exec "$@"

said="$(mktemp)" || exit 1
trap 'rm -f "$said"' EXIT

status=0
"$@" 2>"$said" || status=$?

# What GCC and Clang print behind a warning they made an error:
# [-Werror=unused-variable], [-Werror,-Wunused-variable].
if (( status != 0 )) && grep -q -F -e '[-Werror' "$said"; then
    again=()
    for word in "$@"; do
        case "$word" in
            -Werror | -Werror=*) ;;
            *) again+=("$word") ;;
        esac
    done
    status=0
    "${again[@]}" 2>"$said" || status=$?
fi

cat "$said" >&2
exit "$status"
