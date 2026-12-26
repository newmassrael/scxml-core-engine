#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Build TLC, and SANY, its parser, from the source of the commit its pin names,
# into one jar.
#
#     tlc.sh <commit> <sources> <prefix> <scratch>
#
# Of <sources> it reads `tlaplus.tar.gz`, GitHub's archive of that commit of
# tlaplus/tlaplus, `apache-ant.tar.gz` and `jdk.tar.gz`. The version of the pin is
# the commit: TLA+ publishes no release of its 1.8 line whose bytes stay (the asset
# of v1.8.0 is replaced in place, and Maven Central holds no 1.8 release). What
# the other words are and who gives them is in ../install_tool.sh, "A TOOL'S
# PROCEDURE". It needs git (source_of_commit.sh reads with it the commit an
# archive records) and gzip.
#
# The build is the source tree's own: the targets compile, compile-test (the jar
# packs classes of the tests) and dist of its `customBuild.xml`, run by the pinned
# Ant on the pinned JDK. The libraries it compiles against are in the source tree,
# so it fetches nothing. It runs in a home of its own and reads no configuration
# of the machine's Ant (`--noconfig`), no library of a user's (`-nouserlib`) and
# no class path of the environment's (`-noclasspath`). A jar that does not hold
# TLC and SANY is refused.
#
# A jar built twice is not the same bytes (its entries carry the time of the
# build), so the digest of the one built is recorded beside it,
# `tla2tools.jar.sha256`, by which the judge admits it.
#
# tlaps.sh runs this too: the SANY of its build is the jar this makes. So a change
# of it builds TLAPS again as well, for tens of minutes on every build machine, and
# a landing that carries one is prepared before it is submitted (`bx
# --prepare-tools --at <commit>`).
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: tlc.sh <commit> <sources> <prefix> <scratch>" >&2
    exit 2
fi
commit="$1"
sources="$2"
prefix="$3"
scratch="$4"
beside="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

die() {
    echo "install/tlc.sh: $*" >&2
    exit 1
}

# The program `bin/tla2tools`: it answers `--version` with the commit the jar
# beside it was built from, and only while the jar is the one the build
# recorded. The judge runs the jar with the pinned Java, never this program.
tla2tools_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/tlc.sh: the tla2tools.jar of TLC built from commit $commit.
here="\$(dirname "\$(readlink -f "\$0")")/.."
if [ "\$1" = --version ]; then
    if (cd "\$here" && sha256sum --check --status tla2tools.jar.sha256); then
        echo "tla2tools $commit"
        exit 0
    fi
    echo "tla2tools: \$here/tla2tools.jar is not the jar built from $commit" >&2
    exit 1
fi
echo "tla2tools: answers --version alone; the judge runs \$here/tla2tools.jar with the pinned Java" >&2
exit 2
EOF
}

# Unpack the archive `$1` of <sources> into the directory `$2`, which it makes,
# and say where the one directory it unpacks as is.
unpacked() {
    local held
    mkdir "$2"
    tar -xzf "$sources/$1" -C "$2" || die "tar could not unpack $1"
    held=("$2"/*)
    [[ ${#held[@]} -eq 1 && -d "${held[0]}" ]] || die "$1 does not unpack as one directory"
    printf '%s\n' "${held[0]}"
}

work="$scratch/tlc"
mkdir "$work"
bash "$beside/source_of_commit.sh" "$sources/tlaplus.tar.gz" "$commit" "$work/tlaplus-$commit"
tools="$work/tlaplus-$commit/tlatools/org.lamport.tlatools"
[[ -f "$tools/customBuild.xml" ]] ||
    die "tlaplus.tar.gz holds no tlatools/org.lamport.tlatools/customBuild.xml"
ant="$(unpacked apache-ant.tar.gz "$work/ant")"
jdk="$(unpacked jdk.tar.gz "$work/jdk")"
[[ -f "$ant/bin/ant" ]] || die "apache-ant.tar.gz holds no bin/ant"
for needed in java javac jar; do
    [[ -x "$jdk/bin/$needed" ]] || die "jdk.tar.gz holds no bin/$needed"
done

home="$work/home"
mkdir "$home"
(cd "$tools" && env HOME="$home" JAVA_HOME="$jdk" ANT_HOME="$ant" PATH="$jdk/bin:$PATH" \
    ANT_OPTS="-Duser.home=$home" ANT_ARGS= CLASSPATH= JAVACMD= \
    sh "$ant/bin/ant" --noconfig -noinput -nouserlib -noclasspath -q \
    -f customBuild.xml compile compile-test dist) ||
    die "the build of TLC $commit failed"
jar="$tools/dist/tla2tools.jar"
[[ -f "$jar" ]] || die "the build of TLC $commit made no dist/tla2tools.jar"
listing="$("$jdk/bin/jar" tf "$jar")" || die "the pinned JDK could not read the jar TLC $commit built"
for class in tlc2/TLC.class tla2sany/SANY.class; do
    grep -qxF "$class" <<<"$listing" || die "the jar TLC $commit built holds no $class"
done

mv "$jar" "$prefix/tla2tools.jar"
(cd "$prefix" && sha256sum tla2tools.jar >tla2tools.jar.sha256) ||
    die "sha256sum could not record the digest of the jar TLC $commit built"
mkdir "$prefix/bin"
tla2tools_wrapper >"$prefix/bin/tla2tools"
chmod 0755 "$prefix/bin/tla2tools"
