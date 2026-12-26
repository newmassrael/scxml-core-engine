#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Install one tool the formal judges pin (docs/adr/0146, D3) where no tool store
# installs it: fetch by curl what its pin names, admit what was fetched by the
# sha256 the pin names, and run the tool's own procedure over it.
#
#     install_tool.sh <tool> <place> [<scratch>]
#     install_tool.sh --declared
#
# <tool> is tlc, java, verus, apalache, storm, tlaps, kani or cbmc. <place> is
# the directory the tool goes into. It must be absent or an empty directory; a
# place that holds anything is refused rather than written into. The tool is
# fetched and put together in a directory of its own under <scratch>, which is
# removed when the script ends, and moved to <place> last, so what is at <place>
# is a whole installation or nothing. Without <scratch>, that directory is made
# beside <place>, so that the move is one rename on one file system.
#
# The pins are the toolchain.json beside this script, the one place they are
# written. The transport is not trusted; the digest is.
#
# WHO RUNS IT. `sce-codegen formal install`, which carries this script, the
# procedures and the pins compiled in, and the repository rule of
# tools/bazel/seam_tools.bzl. A build machine's tool store does not: bx.toml's
# table of each tool names the files the tool is put together from as its
# `sources`, by address and sha256, which bx fetches and admits itself, and its
# `install` runs the procedure over them. So what this script does is in no store
# entry's key, and a change of it builds no tool again; nor are the pins, so a pin
# that moves builds again the tools that read it and no other.
#
# --declared prints what those tables have to say, one thing a line, from the
# pins and from the two lists below:
#
#     <tool> version <version>
#     <tool> source <name> <url> <sha256>
#     <tool> word <word>
#
# The self-test of tools/git-hooks/gate_registry.py holds bx.toml to it.
#
# A TOOL'S PROCEDURE is `install/<tool>.sh` beside this script, run as
#
#     <tool>.sh <version> <sources> <prefix> <scratch> [<word>...]
#
# by the tool store and by this script alike. It puts the tool together in
# <prefix>, an existing empty directory, from the files of the directory
# <sources>, each admitted already, read-only, and under the name `sources_of`
# gives it below. What it writes aside goes into the directory <scratch>, under
# another name than `sources`, `tmp` and `tree`, which the store keeps there. The
# three are absolute paths and the caller's, who removes <scratch>, and <prefix>
# too where the procedure fails. A <word> is a further field of the pins the tool
# is put together by (`words_of`). What it prints is the log of the build, and
# reaching the network is no part of it (but for what tlaps.sh says of opam).
#
# Each tool has a procedure of its own because a file is what a store keys a tool
# by: a change of one builds that tool again on every build machine, and no other.
# What two of them share is a file of its own beside them, and moves those two. A
# landing that moves a key is prepared before it is submitted (`bx --prepare-tools
# --at <commit>`), so that its judgement does not wait for the build.
#
# What it needs and does not install: curl, sha256sum, and what each procedure
# says at its head.
set -euo pipefail

usage() {
    echo "usage: install_tool.sh <tlc|java|verus|apalache|storm|tlaps|kani|cbmc> <place> [<scratch>]" >&2
    echo "       install_tool.sh --declared" >&2
    exit 2
}

die() {
    echo "install_tool: $*" >&2
    exit 1
}

beside="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
pins="$beside/toolchain.json"
[[ -f "$pins" ]] || die "no pins at $pins"

tools=(tlc java verus apalache storm tlaps kani cbmc)

# The files the tool `$1` is put together from, a line of each: the name its
# procedure reads it by, and the pin it is fetched by.
sources_of() {
    case "$1" in
        tlc)
            printf '%s\n' "tlaplus.tar.gz tlc" "apache-ant.tar.gz ant" "jdk.tar.gz java"
            ;;
        java) echo "jdk.tar.gz java" ;;
        verus) echo "verus.zip verus" ;;
        apalache) echo "apalache.tgz apalache" ;;
        storm) echo "storm.deb storm" ;;
        tlaps)
            printf '%s\n' "tlapm.tar.gz tlaps" "opam opam" \
                "opam-repository.tar.gz opam_repository" "isabelle.tar.gz isabelle" \
                "z3.zip z3" "ls4.zip ls4" "CommunityModules.jar community_modules"
            # What builds the SANY of its build.
            sources_of tlc
            ;;
        kani) echo "kani.tar.gz kani" ;;
        cbmc) echo "cbmc.deb cbmc" ;;
    esac
}

# The further words the procedure of the tool `$1` is given, a line of each: the
# pin and the field it is.
words_of() {
    case "$1" in
        verus | kani) echo "$1 toolchain" ;;
        tlaps) printf '%s\n' "tlaps commit" "tlc version" "opam_repository version" ;;
        tlc | java | apalache | storm | cbmc) ;;
    esac
}

# The field `$2` of the pin `$1`, held to the shape its use has. The pins hold
# one object under each name, of strings with no object inside it, which the unit
# tests of sce-build/src/formal/toolchain.rs hold them to.
field_of() {
    local pin value
    pin="$(grep -oE "\"$1\": *\\{[^}]*\\}" "$pins" || true)"
    if [[ -z "$pin" || "$pin" == *$'\n'* ]]; then
        die "$pins holds no one pin of $1"
    fi
    value="$(sed -nE "s/.*\"$2\": *\"([^\"]*)\".*/\\1/p" <<<"$pin")"
    case "$1 $2" in
        "tlc version" | "tlaps commit" | "opam_repository version")
            # Each is built, or installed from, the source of one commit.
            [[ "$value" =~ ^[0-9a-f]{40}$ ]] ||
                die "the pin of $1 in $pins names no commit of 40 lowercase hex digits as its $2"
            ;;
        *" sha256")
            [[ "$value" =~ ^[0-9a-f]{64}$ ]] ||
                die "the pin of $1 in $pins names no sha256 of 64 lowercase hex digits"
            ;;
        *)
            [[ -n "$value" ]] || die "the pin of $1 in $pins names no $2"
            ;;
    esac
    printf '%s\n' "$value"
}

# What the pins say of the tool `$1`, all of it read before anything is fetched:
# its version, its words, and of each of its files the name, the pin, the URL and
# the digest.
read_pins() {
    local key field name value
    version="$(field_of "$1" version)"
    words=()
    while read -r key field; do
        value="$(field_of "$key" "$field")"
        words+=("$value")
    done < <(words_of "$1")
    names=()
    keys=()
    urls=()
    digests=()
    while read -r name key; do
        names+=("$name")
        keys+=("$key")
        value="$(field_of "$key" url)"
        urls+=("$value")
        value="$(field_of "$key" sha256)"
        digests+=("$value")
    done < <(sources_of "$1")
}

if [[ $# -eq 1 && "$1" == --declared ]]; then
    for tool in "${tools[@]}"; do
        read_pins "$tool"
        echo "$tool version $version"
        for at in "${!names[@]}"; do
            echo "$tool source ${names[at]} ${urls[at]} ${digests[at]}"
        done
        for word in "${words[@]}"; do
            echo "$tool word $word"
        done
    done
    exit 0
fi

[[ $# -ge 2 && $# -le 3 && -n "$2" ]] || usage
tool="$1"
place="$2"
scratch_root="${3:-}"
if [[ " ${tools[*]} " != *" $tool "* ]]; then
    echo "install_tool: '$tool' is no tool the formal judges pin" >&2
    exit 2
fi
read_pins "$tool"

if [[ -L "$place" ]] || [[ -e "$place" && ! -d "$place" ]]; then
    die "$place is there already: a tool is installed into an absent place or an empty directory"
fi
if [[ -d "$place" && -n "$(ls -A "$place")" ]]; then
    die "$place is not empty: a tool is installed into an absent place or an empty directory"
fi

parent="$(dirname "$place")"
mkdir -p "$parent"
if [[ -n "$scratch_root" ]]; then
    mkdir -p "$scratch_root"
    scratch="$(mktemp -d "$scratch_root/install-$tool.XXXXXX")"
else
    scratch="$(mktemp -d "$parent/.install-$tool.XXXXXX")"
fi
# Absolute, since a build runs in a directory of the source and is given paths
# under the scratch.
scratch="$(cd "$scratch" && pwd)"
# A build can leave files its owner may not write (opam and dune mark what they
# install read-only), so the scratch is made writable before it is removed.
trap 'chmod -R u+w "$scratch" 2>/dev/null || true; rm -rf "$scratch"' EXIT

# Fetch `$2` into `$3` and admit it by the sha256 `$4`, which the pin of `$1`
# names, read-only as a tool store gives it. A fetch that fails is made again from
# its start, up to five times, whatever it failed by: `--retry` alone asks again
# after a timeout and a few statuses of HTTP, and ends at a connection that is
# reset while it is read (curl's status 56).
fetch_admitted() {
    local key="$1" from="$2" into="$3" pinned="$4" actual
    curl --fail --silent --show-error --location --retry 5 --retry-all-errors \
        --output "$into" "$from" ||
        die "curl could not fetch $from"
    actual="$(sha256sum "$into")"
    actual="${actual%% *}"
    [[ "$actual" == "$pinned" ]] ||
        die "$from is not the $key this judge pins (sha256 $actual, pinned $pinned)"
    chmod a-w "$into"
}

mkdir "$scratch/sources" "$scratch/prefix" "$scratch/tmp"
for at in "${!names[@]}"; do
    fetch_admitted "${keys[at]}" "${urls[at]}" "$scratch/sources/${names[at]}" "${digests[at]}"
done

# The scratch is removed on exit, so what a procedure that failed printed is said
# whole where it is short, and kept beside the place where it is long: a build's
# step that failed is rarely in its last lines, since dune prints each rule's
# output when the rule ends.
log="$scratch/procedure.log"
kept_log="$parent/$tool-$version.install.log"
rm -f "$kept_log"
if ! TMPDIR="$scratch/tmp" bash "$beside/install/$tool.sh" "$version" "$scratch/sources" \
    "$scratch/prefix" "$scratch" "${words[@]}" </dev/null >"$log" 2>&1; then
    if [[ "$(wc -l <"$log")" -le 20 ]]; then
        die "$tool $version was not put together: $(<"$log")"
    fi
    cp "$log" "$kept_log"
    die "$tool $version was not put together; its whole log is at $kept_log, and ends: $(tail -n 20 "$log")"
fi

if [[ -d "$place" ]]; then
    rmdir "$place"
fi
mv -T "$scratch/prefix" "$place"
echo "$tool $version fetched, admitted by its sha256, at $place"
