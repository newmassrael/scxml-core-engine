#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Build TLAPS from the source of the commit its pin names, as tlapm's own build
# documents (its DEVELOPING.md, and its workflow ci.yml): its OCaml packages
# installed by opam, the package built by the build its opam file states, then the
# steps of `make release`.
#
#     tlaps.sh <version> <sources> <prefix> <scratch> <commit> <tlc> <opam-repository>
#
# The last three words are the full hashes of three commits the pins name: of
# tlaplus/tlapm, of tlaplus/tlaplus and of ocaml/opam-repository. Of <sources> it
# reads the archives of those commits, each held to its hash (tlapm.tar.gz,
# opam-repository.tar.gz, and tlaplus.tar.gz, which tlc.sh reads with
# apache-ant.tar.gz and jdk.tar.gz); the program `opam`; and what tlapm's own
# makefiles fetch: isabelle.tar.gz, z3.zip, ls4.zip and CommunityModules.jar.
# Beside this directory is tlapm-switch.export, the OCaml packages at their
# versions. What the other words are and who gives them is in ../install_tool.sh,
# "A TOOL'S PROCEDURE".
#
# It is built in a home of its own under <scratch>, so nothing of the machine's own
# opam, dune or Isabelle state is read or written. Of the network it reaches one
# thing: opam fetches the source of each OCaml package itself, by the digest the
# opam repository, pinned at its commit, gives it.
#
# It needs git and gzip (source_of_commit.sh reads with them the commit an archive
# records), make, gcc and g++, patch, unzip, pkg-config, the headers of zlib, rsync
# (opam copies a repository at a path with it), perl's shasum (Isabelle's makefile
# checks its archive), gawk and time (tlapm's tests).
set -euo pipefail

if [[ $# -ne 7 ]]; then
    echo "usage: tlaps.sh <version> <sources> <prefix> <scratch> <commit> <tlc> <opam-repository>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"
commit="$5"
tlc_commit="$6"
repository_commit="$7"
beside="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

die() {
    echo "install/tlaps.sh: $*" >&2
    exit 1
}

# What tlapm's build fetches at the commit pinned: the URL of each, as its makefile
# there writes it. The first three are what the pins of the three name, which
# the unit tests of sce-build/src/formal/toolchain.rs hold them to.
ISABELLE_URL="https://isabelle.in.tum.de/website-Isabelle2025/dist/Isabelle2025_linux.tar.gz"
Z3_URL="https://github.com/Z3Prover/z3/releases/download/z3-5.4.1/z3-5.4.1-x64-glibc-2.39.zip"
LS4_URL="https://github.com/quickbeam123/ls4/archive/v1.0.zip"

# SANY (deps/tla2tools.jar/Makefile): the asset of TLA+'s rolling release v1.8.0,
# which is replaced in place, so no digest pins it (its digest moved between
# 2026-11-28 and 2026-12-02). The build is given for it the jar tlc.sh builds
# from the commit the pin of TLC names, so tlapm's SANY is the toolchain's one
# source of TLC; the judge runs tlapm with its own parser, never `--parser sany`.
SANY_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"

# The TLA+ Community Modules (library/dune), which it installs into its standard
# library: the asset of the latest release of tlaplus/CommunityModules, which moves
# with every release, so no digest pins it. The build is given the jar of the dated
# release their pin names for it.
COMMUNITY_MODULES_URL="https://github.com/tlaplus/CommunityModules/releases/latest/download/CommunityModules.jar"

# The program `wget` tlapm's build runs with: its makefiles fetch the back ends
# by wget, and this answers each URL from a table of the URL asked and the file a
# pin admitted for it, and refuses a URL no pin names. So the build fetches
# nothing by itself, and every byte it is given was admitted by a digest.
fetcher_program() {
    cat <<'EOF'
#!/bin/sh
# Written by sce-build/src/formal/install/tlaps.sh: the bytes a pin admitted, for each URL tlapm's build asks for.
table="$(dirname "$(readlink -f "$0")")/table"
into=.
url=
for arg in "$@"; do
    case "$arg" in
        --progress=* | -nv | -q) ;;
        --directory-prefix=*) into="${arg#--directory-prefix=}" ;;
        -*)
            echo "wget: install/tlaps.sh answers no option $arg" >&2
            exit 2
            ;;
        *)
            if [ -n "$url" ]; then
                echo "wget: install/tlaps.sh answers one URL at a time" >&2
                exit 2
            fi
            url="$arg"
            ;;
    esac
done
file="$(awk -F '\t' -v url="$url" '$1 == url { print $2; exit }' "$table")"
if [ -z "$file" ]; then
    echo "wget: tlapm's build asked for $url, which no pin names" >&2
    exit 8
fi
mkdir -p "$into"
# A file of the build's own, as a fetch leaves one: what is given is read-only.
install -m 0644 "$file" "$into/$(basename "$url")"
EOF
}

# The program `bin/tlaps`: the release's `bin/tlapm`, with the back ends its
# build put beside it (Zenon, Z3, LS4) first on the search path, so a back end a
# machine has of its own is never the one a proof is checked by. tlapm finds its
# Isabelle under its own tree. It answers `--version` by itself, so a check of an
# installation starts no Isabelle.
tlaps_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/tlaps.sh: TLAPS $version, its tlapm run with the back ends of its build.
if [ "\$1" = --version ]; then
    echo "tlaps $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
PATH="\$here/lib/tlapm/backends/bin:\$PATH" exec "\$here/bin/tlapm" "\$@"
EOF
}

# The source of tlapm, and the opam repository its packages are installed from.
source_dir="$scratch/tlapm-$commit"
bash "$beside/source_of_commit.sh" "$sources/tlapm.tar.gz" "$commit" "$source_dir"
[[ -f "$source_dir/Makefile" ]] || die "tlapm.tar.gz holds no Makefile"
repository="$scratch/opam-repository"
bash "$beside/source_of_commit.sh" "$sources/opam-repository.tar.gz" "$repository_commit" "$repository"
# The OCaml packages tlapm is built with: the switch its build was measured in,
# exported (tlapm declares its packages and no versions).
switch_export="$beside/../tlapm-switch.export"
[[ -f "$switch_export" ]] || die "no export of tlapm's opam switch at $switch_export"
opam="$scratch/opam"
install -m 0755 "$sources/opam" "$opam"

sany="$scratch/sany"
mkdir "$sany"
bash "$beside/tlc.sh" "$tlc_commit" "$sources" "$sany" "$scratch"

fetcher="$scratch/fetcher"
mkdir "$fetcher"
{
    printf '%s\t%s\n' "$ISABELLE_URL" "$sources/isabelle.tar.gz"
    printf '%s\t%s\n' "$Z3_URL" "$sources/z3.zip"
    printf '%s\t%s\n' "$LS4_URL" "$sources/ls4.zip"
    printf '%s\t%s\n' "$SANY_URL" "$sany/tla2tools.jar"
    printf '%s\t%s\n' "$COMMUNITY_MODULES_URL" "$sources/CommunityModules.jar"
} >"$fetcher/table"
fetcher_program >"$fetcher/wget"
chmod 0755 "$fetcher/wget"

# The build, in a home of its own: opam's root, dune's cache and Isabelle's user
# directory are under it, and opam asks the system for no package. The switch is
# the exported one. The package is built by the build its opam file states
# (`dune build -p tlapm @install`: tlapm, its back ends and its standard library,
# and none of the tests or the optional language server, whose packages are no
# dependency of the package). `make release` then installs it relocatably, checks
# the installation's basic proofs and its relocation, and packs it as a release;
# `-o build` keeps it from running its own `build`, the developer's `dune build`
# of every target, tests included.
#
# No jobserver of the caller reaches the build: under bx every unit is given one
# in MAKEFLAGS, which opam and dune pass on to the `make -f dune.mk` dune runs for
# Isabelle, and that makefile is right only run serially, as tlapm's own build runs
# it. Its rule for the directories Isabelle and Isabelle-test names both targets
# and not as a group, so a parallel make runs it once for each at the same time:
# two tars unpack Isabelle2025 while one of them renames it to Isabelle, and tar
# ends "Directory renamed before its status could be extracted".
home="$scratch/home"
mkdir "$home"
isolated=(env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS HOME="$home" OPAMROOT="$home/.opam" XDG_CACHE_HOME="$home/.cache"
    XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share"
    OPAMYES=1 OPAMCOLOR=never OPAMNODEPEXTS=1 DUNE_CACHE=disabled)
{
    "${isolated[@]}" "$opam" init --bare --no-setup --disable-sandboxing pinned "$repository" &&
        "${isolated[@]}" "$opam" switch create tlapm --empty &&
        "${isolated[@]}" "$opam" switch import --switch tlapm "$switch_export" &&
        (cd "$source_dir" && "${isolated[@]}" PATH="$fetcher:$PATH" \
            "$opam" exec --switch tlapm -- \
            dune build -p tlapm --promote-install-files=false @install) &&
        (cd "$source_dir" && "${isolated[@]}" PATH="$fetcher:$PATH" \
            "$opam" exec --switch tlapm -- make -o build release RELEASE_VERSION="$version")
} || die "the build of tlapm $commit failed"

release="$source_dir/_build/tlapm-$version-$(uname -m)-linux-gnu.tar.gz"
[[ -f "$release" ]] || die "the build of tlapm $commit made no $release"
mkdir "$scratch/released"
tar -xzf "$release" -C "$scratch/released" || die "tar could not unpack $release"
built="$scratch/released/tlapm"
for needed in bin/tlapm lib/tlapm/stdlib/TLAPS.tla \
    lib/tlapm/stdlib/CommunityModules.jar lib/tlapm/backends/bin/zenon \
    lib/tlapm/backends/bin/z3 lib/tlapm/backends/bin/ls4 \
    lib/tlapm/backends/Isabelle-install/heaps/TLA+; do
    [[ -e "$built/$needed" ]] || die "the release tlapm $commit built holds no tlapm/$needed"
done
tlaps_wrapper >"$built/bin/tlaps"
chmod 0755 "$built/bin/tlaps"
mv -T "$built" "$prefix"
