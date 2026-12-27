# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# A directory whose every file can be produced again is tagged as a cache by
# the Cache Directory Tagging Specification (https://bford.info/cachedir/): a
# file named `CACHEDIR.TAG` whose first line is the signature below, the file
# cargo writes into `target/`. sce-build's action store tags its root the same
# way (`CACHEDIR_TAG_SIGNATURE` in sce-build/crates/commands/src/action/store.rs).
#
# Two readers act on the tag:
#   * bx links the checkout's tagged ignored directories into the copy a
#     narrowed unit runs in (bx RFC 0020 5.2, RFC 0026 4.5), so the unit
#     builds incrementally;
#   * bx records what a unit read and wrote outside its copy and makes no
#     record line for a tagged directory under the home, since a run that
#     adds to a cache wrote nothing the next run depends on.

SCE_CACHEDIR_SIGNATURE="Signature: 8a477f597d28d172789f06886806bc55"

# Make directory `$1` and tag it as a cache unless it is tagged; the further
# arguments are comment lines that say whose cache it is.
sce_cachedir_tag() {
    local dir="$1"
    shift
    mkdir -p "$dir" || return 1
    [[ -f "$dir/CACHEDIR.TAG" ]] && return 0
    {
        printf '%s\n' "$SCE_CACHEDIR_SIGNATURE"
        printf '# %s\n' "$@"
    } >"$dir/CACHEDIR.TAG"
}
