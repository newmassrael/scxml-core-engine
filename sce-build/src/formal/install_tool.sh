#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Install one tool the formal judges pin (docs/adr/0146, D3): fetch it by curl,
# admit what was fetched by the sha256 its pin names, and unpack or build it.
#
#     install_tool.sh <tool> <place> [<scratch>]
#
# <tool> is tlc, java, verus, apalache, storm, tlaps, kani or cbmc. <place> is
# the directory the tool goes into. It must be absent or an
# empty directory, as a build machine's tool store gives it; a place that holds
# anything is refused rather than written into. The tool is fetched and put
# together in a directory of its own under <scratch>, which is removed when the
# script ends, and moved to <place> last, so what is at <place> is a whole
# installation or nothing. Without <scratch>, that directory is made beside
# <place>, so that the move is one rename on one file system.
#
# The pins are the toolchain.json beside this script. This is the one procedure
# that installs them: `sce-codegen formal install` carries this script and the
# pins compiled in, and runs it beside the pin it installs, and bx.toml's tool
# tables run it from the tree, with the script and the pins as their install
# inputs. The transport is not trusted; the digest is.
#
# Verus, Apalache, Storm, TLAPS, Kani and CBMC are given a program `bin/<tool>`
# that answers `--version` by itself, so a check of an installation starts no
# JVM and no Isabelle, and asks nothing of the Rust release Verus or Kani runs
# on. The Java runtime's own `bin/java` answers it.
#
# TLC is built from the source of one commit of tlaplus/tlaplus, which its pin
# names as its version, with GitHub's archive of that commit and the archive's
# digest: TLA+ publishes no release of its 1.8 line whose bytes stay (the asset
# of v1.8.0 is replaced in place, and Maven Central holds no 1.8 release). The
# build is the source tree's own, `customBuild.xml`'s targets compile,
# compile-test and dist, run by the Ant of the pin `ant` on the JDK of the pin
# `java`, each fetched into the scratch and admitted by its digest, in a home of
# its own; the libraries it compiles against are in the source tree, so it
# fetches nothing more. A jar built twice is not the same bytes (its entries
# carry the time of the build), so the installer records the digest of the one
# it built beside it, `tla2tools.jar.sha256`, by which the judge admits it, and
# writes `bin/tla2tools`, which answers `--version` with the commit only while
# the jar is still the one recorded.
#
# TLAPS is built from the source of one commit of tlaplus/tlapm, which its pin
# names by its full hash and by the digest of GitHub's archive of it, as tlapm's
# own build documents (DEVELOPING.md, and its workflow ci.yml): its OCaml
# packages installed by opam, the package built by the build its opam file
# states, then the steps of `make release`. Everything that build reads
# is fetched by a pin of its own and admitted by its digest: the opam program,
# the opam repository at one commit, the packages of the switch exported beside
# the pins (tlapm-switch.export), and the back ends and Community Modules
# tlapm's build fetches, which it is given by a `wget` that answers from the
# pins alone. It is built
# in a home of its own under the scratch, so nothing of the machine's own opam,
# dune or Isabelle state is read or written.
#
# What it needs and does not install: curl, sha256sum, tar, unzip (Verus,
# Apalache and TLAPS), dpkg-deb (Storm and CBMC), and access to the hosts the
# pins name. TLC's build needs git (to read the commit an archive records) and
# gzip. TLAPS's build needs them too, and make, gcc and g++, patch, pkg-config, the headers of zlib, rsync (opam
# copies a repository at a path with it), perl's shasum (Isabelle's makefile
# checks its archive), gawk and time (tlapm's tests). CBMC runs gcc to
# preprocess C, as its package's dependencies say. The Rust release Kani runs on
# is installed by scripts/install_rust.sh, as the one Verus runs on is.
set -euo pipefail

die() {
    echo "install_tool: $*" >&2
    exit 1
}

if [[ $# -lt 2 || $# -gt 3 || -z "$2" ]]; then
    echo "usage: install_tool.sh <tlc|java|verus|apalache|storm|tlaps|kani|cbmc> <place> [<scratch>]" >&2
    exit 2
fi
tool="$1"
place="$2"
scratch_root="${3:-}"
case "$tool" in
    tlc | java | verus | apalache | storm | tlaps | kani | cbmc) ;;
    *)
        echo "install_tool: '$tool' is no tool the formal judges pin" >&2
        exit 2
        ;;
esac

pins="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/toolchain.json"
[[ -f "$pins" ]] || die "no pins at $pins"

# A pin, the one object the pins hold under its name, and its fields. Each pin
# is an object of strings with no object inside it, which the unit tests of
# sce-build/src/formal/toolchain.rs hold the pins to.
pin_of() {
    local found
    found="$(grep -oE "\"$1\": *\\{[^}]*\\}" "$pins" || true)"
    if [[ -z "$found" || "$found" == *$'\n'* ]]; then
        die "$pins holds no one pin of $1"
    fi
    printf '%s\n' "$found"
}
field_of() {
    sed -nE "s/.*\"$2\": *\"([^\"]*)\".*/\\1/p" <<<"$1"
}
pin="$(pin_of "$tool")"
field() {
    field_of "$pin" "$1"
}
version="$(field version)"
url="$(field url)"
sha256="$(field sha256)"
[[ -n "$version" && -n "$url" ]] || die "the pin of $tool in $pins names no version or no url"
[[ "$sha256" =~ ^[0-9a-f]{64}$ ]] || die "the pin of $tool in $pins names no sha256 of 64 lowercase hex digits"
if [[ "$tool" == tlc ]]; then
    [[ "$version" =~ ^[0-9a-f]{40}$ ]] ||
        die "the pin of tlc in $pins names no commit of 40 lowercase hex digits as its version: TLC is built from the source of one commit of tlaplus/tlaplus, and its pin names that commit's full hash"
fi
if [[ "$tool" == tlaps ]]; then
    commit="$(field commit)"
    [[ "$commit" =~ ^[0-9a-f]{40}$ ]] ||
        die "the pin of tlaps in $pins names no commit of 40 lowercase hex digits: TLAPS is built from the source of one commit of tlaplus/tlapm, and its pin names that commit's full hash"
fi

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
# names. A fetch that fails is made again from its start, up to five times,
# whatever it failed by: `--retry` alone asks again after a timeout and a few
# statuses of HTTP, and ends at a connection that is reset while it is read
# (curl's status 56).
fetch_admitted() {
    local key="$1" from="$2" into="$3" pinned="$4" actual
    curl --fail --silent --show-error --location --retry 5 --retry-all-errors \
        --output "$into" "$from" ||
        die "curl could not fetch $from"
    actual="$(sha256sum "$into")"
    actual="${actual%% *}"
    [[ "$actual" == "$pinned" ]] ||
        die "$from is not the $key this judge pins (sha256 $actual, pinned $pinned)"
}

# Fetch what the pin of `$1` names into `$2`, admitted by that pin's sha256.
fetch_pinned() {
    local key="$1" into="$2" other from pinned
    other="$(pin_of "$key")"
    from="$(field_of "$other" url)"
    pinned="$(field_of "$other" sha256)"
    [[ -n "$from" ]] || die "the pin of $key in $pins names no url"
    [[ "$pinned" =~ ^[0-9a-f]{64}$ ]] ||
        die "the pin of $key in $pins names no sha256 of 64 lowercase hex digits"
    fetch_admitted "$key" "$from" "$into" "$pinned"
}

# The commit the gzipped source archive `$1` was made from, as `git archive`
# records it in the archive's header (GitHub's archive of a commit is one), or
# nothing where it records none. The archive is decompressed into `$2`, which is
# then unpacked from.
recorded_commit() {
    gzip -dc "$1" >"$2" || die "gzip could not read $1"
    git get-tar-commit-id <"$2" || true
}

# Build TLC's jar from the gzipped source archive `$1`, admitted by the pin of
# tlc, into `$2`. The archive is held to the commit the pin names, as the
# source of TLAPS is, and built by the source tree's own build: the targets
# compile, compile-test (the jar packs classes of the tests) and dist of
# `customBuild.xml`, run by the pinned Ant on the pinned JDK, both fetched into
# the scratch and admitted by their digests. The build runs in a home of its own
# and reads no configuration of the machine's Ant (`--noconfig`), no library of
# a user's (`-nouserlib`) and no class path of the environment's
# (`-noclasspath`). A jar that does not hold TLC and SANY is refused.
build_tla2tools() {
    local archive="$1" into="$2" commit recorded work tools ant jdk home log kept_log jar listing
    commit="$(field_of "$(pin_of tlc)" version)"
    [[ "$commit" =~ ^[0-9a-f]{40}$ ]] ||
        die "the pin of tlc in $pins names no commit of 40 lowercase hex digits as its version"
    work="$scratch/tla2tools"
    mkdir "$work"
    recorded="$(recorded_commit "$archive" "$work/source.tar")"
    [[ "$recorded" == "$commit" ]] ||
        die "the source of TLC fetched holds commit ${recorded:-none recorded}, and the pin of tlc names $commit"
    tar -xf "$work/source.tar" -C "$work" || die "tar could not unpack the source of TLC"
    rm -f "$work/source.tar"
    tools="$work/tlaplus-$commit/tlatools/org.lamport.tlatools"
    [[ -f "$tools/customBuild.xml" ]] ||
        die "the source of TLC holds no tlaplus-$commit/tlatools/org.lamport.tlatools/customBuild.xml"

    fetch_pinned ant "$work/ant.tar.gz"
    fetch_pinned java "$work/jdk.tar.gz"
    tar -xzf "$work/ant.tar.gz" -C "$work" || die "tar could not unpack the pinned Ant"
    tar -xzf "$work/jdk.tar.gz" -C "$work" || die "tar could not unpack the pinned JDK"
    rm -f "$work/ant.tar.gz" "$work/jdk.tar.gz"
    ant="$work/apache-ant-$(field_of "$(pin_of ant)" version)"
    jdk="$work/jdk-$(field_of "$(pin_of java)" version)"
    [[ -f "$ant/bin/ant" ]] || die "the pinned Ant holds no $(basename "$ant")/bin/ant"
    for needed in java javac jar; do
        [[ -x "$jdk/bin/$needed" ]] || die "the pinned JDK holds no $(basename "$jdk")/bin/$needed"
    done

    # The build's log is kept beside the place when the build fails, as
    # TLAPS's is: the scratch is removed on exit.
    home="$work/home"
    mkdir "$home"
    log="$work/build.log"
    kept_log="$parent/tla2tools-$commit.build.log"
    rm -f "$kept_log"
    (cd "$tools" && env HOME="$home" JAVA_HOME="$jdk" ANT_HOME="$ant" PATH="$jdk/bin:$PATH" \
        ANT_OPTS="-Duser.home=$home" ANT_ARGS= CLASSPATH= JAVACMD= \
        sh "$ant/bin/ant" --noconfig -noinput -nouserlib -noclasspath -q \
        -f customBuild.xml compile compile-test dist) >"$log" 2>&1 || {
        cp "$log" "$kept_log"
        die "TLC $commit was not built; its whole log is at $kept_log: $(tail -n 20 "$log")"
    }
    jar="$tools/dist/tla2tools.jar"
    [[ -f "$jar" ]] || die "the build of TLC $commit made no dist/tla2tools.jar"
    listing="$("$jdk/bin/jar" tf "$jar")" || die "the pinned JDK could not read the jar TLC $commit built"
    for class in tlc2/TLC.class tla2sany/SANY.class; do
        grep -qxF "$class" <<<"$listing" || die "the jar TLC $commit built holds no $class"
    done
    mv "$jar" "$into"
}

fetched="$scratch/fetched"
fetch_admitted "$tool" "$url" "$fetched" "$sha256"

# The program `bin/tla2tools`: it answers `--version` with the commit the jar
# beside it was built from, and only while the jar is the one the build
# recorded. The judge runs the jar with the pinned Java, never this program.
tla2tools_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: the tla2tools.jar of TLC built from commit $version.
here="\$(dirname "\$(readlink -f "\$0")")/.."
if [ "\$1" = --version ]; then
    if (cd "\$here" && sha256sum --check --status tla2tools.jar.sha256); then
        echo "tla2tools $version"
        exit 0
    fi
    echo "tla2tools: \$here/tla2tools.jar is not the jar built from $version" >&2
    exit 1
fi
echo "tla2tools: answers --version alone; the judge runs \$here/tla2tools.jar with the pinned Java" >&2
exit 2
EOF
}

# The program `bin/verus`: Verus run on the Rust release it was built with, at
# the place scripts/install_rust.sh puts every declared release, with no
# rustup, which Verus asks for its release unless told not to.
verus_wrapper() {
    local toolchain
    toolchain="$(field toolchain)"
    [[ -n "$toolchain" ]] || die "the pin of verus in $pins names no toolchain"
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: Verus $version on Rust $toolchain, with no rustup.
if [ "\$1" = --version ]; then
    echo "verus $version"
    exit 0
fi
rust="\$HOME/.local/rust/$toolchain"
VERUS_USE_RUSTUP=0 LD_LIBRARY_PATH="\$rust/lib" exec "\$(dirname "\$(readlink -f "\$0")")/../verus" --sysroot "\$rust" "\$@"
EOF
}

# The program `bin/apalache`: the release's own launcher, `bin/apalache-mc`,
# which sets the JVM's heap and collector as its authors run it.
apalache_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: Apalache $version, run by its own launcher.
if [ "\$1" = --version ]; then
    echo "apalache $version"
    exit 0
fi
exec "\$(dirname "\$(readlink -f "\$0")")/apalache-mc" "\$@"
EOF
}

# The program `bin/storm`: the package's program run with the libraries the
# package holds, which it does not find by itself (its run path names
# /usr/local/lib, where it is not unpacked). The libraries it asks of the
# system are found where the system keeps them.
storm_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: Storm $version, run with the libraries of its package.
if [ "\$1" = --version ]; then
    echo "storm $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
LD_LIBRARY_PATH="\$here/usr/lib" exec "\$here/usr/bin/storm-$version" "\$@"
EOF
}

# The program `bin/tlaps`: the release's `bin/tlapm`, with the back ends its
# build put beside it (Zenon, Z3, LS4) first on the search path, so a back end a
# machine has of its own is never the one a proof is checked by. tlapm finds its
# Isabelle under its own tree.
tlaps_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: TLAPS $version, its tlapm run with the back ends of its build.
if [ "\$1" = --version ]; then
    echo "tlaps $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
PATH="\$here/lib/tlapm/backends/bin:\$PATH" exec "\$here/bin/tlapm" "\$@"
EOF
}

# The URL tlapm's build fetches SANY from (deps/tla2tools.jar/Makefile): the
# asset of TLA+'s rolling release v1.8.0, which is replaced in place, so no
# digest pins it (its digest moved between 2026-11-28 and 2026-12-02). The build
# is given for it the jar built from the commit the pin tlc names, by the
# procedure that builds TLC, so tlapm's SANY is the toolchain's one source of
# TLC; the judge runs tlapm with its own parser, never `--parser sany`.
TLAPM_SANY_URL="https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"

# The URL tlapm's build fetches the TLA+ Community Modules from (library/dune),
# which it installs into its standard library: the asset of the latest release
# of tlaplus/CommunityModules, which moves with every release, so no digest pins
# it. The build is given the jar of the dated release the pin community_modules
# names for it.
TLAPM_COMMUNITY_MODULES_URL="https://github.com/tlaplus/CommunityModules/releases/latest/download/CommunityModules.jar"

# The program `wget` tlapm's build runs with: its makefiles fetch the back ends
# by wget, and this answers each URL from a table of the URL asked and the file a
# pin admitted for it, and refuses a URL no pin names. So the build fetches
# nothing by itself, and every byte it is given was admitted by a digest.
fetcher_program() {
    cat <<'EOF'
#!/bin/sh
# Written by install_tool.sh: the bytes a pin admitted, for each URL tlapm's build asks for.
table="$(dirname "$(readlink -f "$0")")/table"
into=.
url=
for arg in "$@"; do
    case "$arg" in
        --progress=* | -nv | -q) ;;
        --directory-prefix=*) into="${arg#--directory-prefix=}" ;;
        -*)
            echo "wget: install_tool.sh answers no option $arg" >&2
            exit 2
            ;;
        *)
            if [ -n "$url" ]; then
                echo "wget: install_tool.sh answers one URL at a time" >&2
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
cp "$file" "$into/$(basename "$url")"
EOF
}

# The program `bin/cbmc`: the package's program, with the package's other
# programs (goto-cc, goto-instrument, goto-harness) first on the search path, so
# a step of a harness that calls one runs the release's and not a machine's.
cbmc_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: CBMC $version, run with the programs of its package.
if [ "\$1" = --version ]; then
    echo "cbmc $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
PATH="\$here/usr/bin:\$PATH" exec "\$here/usr/bin/cbmc" "\$@"
EOF
}

# The host Kani's release bundle is built for, which the bundle's
# `rust-toolchain-version` names after the Rust release.
KANI_HOST="x86_64-unknown-linux-gnu"

# The programs `bin/kani` and `bin/cargo-kani`: the bundle's `kani-driver`, run
# as the proxy `cargo install kani-verifier` installs runs it (its `exec`): the
# bundle's programs first on the search path, `RUSTUP_TOOLCHAIN` naming the
# Rust release the bundle was built against, and no rustup toolchain's `lib` on
# the loader's path, where a `librustc_driver` of the same name would be loaded
# in place of the one `kani-compiler` was linked with. That Rust release's
# `bin`, through the link `toolchain`, is on the search path next, so no rustup
# proxy is reached; `kani-driver` runs its cargo through the same link. The
# driver takes a first argument `kani` as a call through cargo, so
# `bin/cargo-kani` gives it one when cargo has not.
kani_wrapper() {
    local toolchain="$1" mode="$2" through_cargo=""
    if [[ "$mode" == cargo ]]; then
        # shellcheck disable=SC2016 # expanded by the program written, not here
        through_cargo='[ "$1" = kani ] || set -- kani "$@"'
    fi
    cat <<EOF
#!/bin/sh
# Written by install_tool.sh: Kani $version on Rust $toolchain, with no rustup.
if [ "\$1" = --version ]; then
    echo "kani $version"
    exit 0
fi
$through_cargo
here="\$(dirname "\$(readlink -f "\$0")")/.."
kept=
saved="\$IFS"
IFS=:
set -f
for dir in \$LD_LIBRARY_PATH; do
    case "\$dir" in
        '' | */toolchains/*/lib | */toolchains/*/lib/) ;;
        *) kept="\${kept:+\$kept:}\$dir" ;;
    esac
done
set +f
IFS="\$saved"
if [ -n "\$kept" ]; then
    LD_LIBRARY_PATH="\$kept"
    export LD_LIBRARY_PATH
else
    unset LD_LIBRARY_PATH
fi
PATH="\$here/bin:\$here/toolchain/bin:\$PATH" RUSTUP_TOOLCHAIN="$toolchain-$KANI_HOST" exec "\$here/bin/kani-driver" "\$@"
EOF
}

unpacked="$scratch/unpacked"
mkdir "$unpacked"
case "$tool" in
    tlc)
        built="$scratch/tlc"
        mkdir -p "$built/bin"
        build_tla2tools "$fetched" "$built/tla2tools.jar"
        (cd "$built" && sha256sum tla2tools.jar >tla2tools.jar.sha256) ||
            die "sha256sum could not record the digest of the jar TLC $version built"
        tla2tools_wrapper >"$built/bin/tla2tools"
        chmod 0755 "$built/bin/tla2tools"
        ;;
    java)
        # Eclipse Temurin's JDK, which unpacks as jdk-<version>/: TLC and
        # Apalache run on its bin/java, and TLC's build compiles by its javac.
        tar -xzf "$fetched" -C "$unpacked" || die "tar could not unpack $url"
        built="$unpacked/jdk-$version"
        [[ -f "$built/bin/java" ]] || die "$url holds no jdk-$version/bin/java"
        ;;
    verus)
        # The release's x86-linux archive; unzip keeps each file's mode.
        unzip -q "$fetched" -d "$unpacked" || die "unzip could not unpack $url"
        built="$unpacked/verus-x86-linux"
        [[ -f "$built/verus" ]] || die "$url holds no verus-x86-linux/verus"
        mkdir -p "$built/bin"
        verus_wrapper >"$built/bin/verus"
        chmod 0755 "$built/bin/verus"
        ;;
    apalache)
        # The release's archive, and the standard modules Apalache and Variants
        # taken out of its jar into modules/, where TLC reads them for a model
        # that extends them.
        tar -xzf "$fetched" -C "$unpacked" || die "tar could not unpack $url"
        built="$unpacked/apalache-$version"
        for needed in bin/apalache-mc lib/apalache.jar; do
            [[ -f "$built/$needed" ]] || die "$url holds no apalache-$version/$needed"
        done
        mkdir -p "$built/modules"
        for name in Apalache Variants; do
            module="tla2sany/StandardModules/$name.tla"
            unzip -q -j -o "$built/lib/apalache.jar" "$module" -d "$built/modules" ||
                die "$url: lib/apalache.jar holds no $module"
            [[ -f "$built/modules/$name.tla" ]] || die "$url: lib/apalache.jar holds no $module"
        done
        apalache_wrapper >"$built/bin/apalache"
        chmod 0755 "$built/bin/apalache"
        ;;
    storm)
        # The Debian package, unpacked and never installed: its usr/ tree is
        # kept, and what it asks of the system it does not get by being unpacked.
        dpkg-deb -x "$fetched" "$unpacked" || die "dpkg-deb could not unpack $url"
        [[ -f "$unpacked/usr/bin/storm-$version" ]] || die "$url holds no usr/bin/storm-$version"
        built="$scratch/storm"
        mkdir -p "$built/bin"
        mv "$unpacked/usr" "$built/usr"
        storm_wrapper >"$built/bin/storm"
        chmod 0755 "$built/bin/storm"
        ;;
    tlaps)
        # The source of the commit the pin names, as GitHub archives it, by
        # `git archive`, which records the commit in the archive's header: the
        # archive is held to that commit as well as to its digest.
        recorded="$(recorded_commit "$fetched" "$scratch/source.tar")"
        [[ "$recorded" == "$commit" ]] ||
            die "$url holds the source of commit ${recorded:-none recorded}, and the pin of tlaps names $commit"
        tar -xf "$scratch/source.tar" -C "$unpacked" || die "tar could not unpack $url"
        rm -f "$scratch/source.tar"
        source_dir="$unpacked/tlapm-$commit"
        [[ -f "$source_dir/Makefile" ]] || die "$url holds no tlapm-$commit/Makefile"

        # Every other input of the build, each fetched by its own pin and
        # admitted by its digest: opam, the opam repository at the commit its pin
        # names (an archive of that commit, held to it as the source is), and the
        # back ends tlapm's makefiles fetch.
        inputs="$scratch/inputs"
        mkdir "$inputs"
        fetch_pinned opam "$inputs/opam"
        chmod 0755 "$inputs/opam"
        fetch_pinned opam_repository "$inputs/opam-repository.tar.gz"
        fetch_pinned isabelle "$inputs/isabelle"
        fetch_pinned z3 "$inputs/z3"
        fetch_pinned ls4 "$inputs/ls4"
        fetch_pinned tlc "$inputs/tla2tools-source.tar.gz"
        build_tla2tools "$inputs/tla2tools-source.tar.gz" "$inputs/tla2tools.jar"
        fetch_pinned community_modules "$inputs/CommunityModules.jar"
        repository_commit="$(field_of "$(pin_of opam_repository)" version)"
        recorded="$(recorded_commit "$inputs/opam-repository.tar.gz" "$scratch/repository.tar")"
        [[ "$recorded" == "$repository_commit" ]] ||
            die "the opam repository fetched holds commit ${recorded:-none recorded}, and its pin names $repository_commit"
        repository="$scratch/opam-repository"
        mkdir "$repository"
        tar -xf "$scratch/repository.tar" -C "$repository" --strip-components=1 ||
            die "tar could not unpack the opam repository"
        rm -f "$scratch/repository.tar"
        # The OCaml packages tlapm is built with: the switch its build was
        # measured in, exported (tlapm declares its packages and no versions).
        switch_export="$(dirname "$pins")/tlapm-switch.export"
        [[ -f "$switch_export" ]] || die "no export of tlapm's opam switch at $switch_export"

        fetcher="$scratch/fetcher"
        mkdir "$fetcher"
        {
            printf '%s\t%s\n' "$(field_of "$(pin_of isabelle)" url)" "$inputs/isabelle"
            printf '%s\t%s\n' "$(field_of "$(pin_of z3)" url)" "$inputs/z3"
            printf '%s\t%s\n' "$(field_of "$(pin_of ls4)" url)" "$inputs/ls4"
            printf '%s\t%s\n' "$TLAPM_SANY_URL" "$inputs/tla2tools.jar"
            printf '%s\t%s\n' "$TLAPM_COMMUNITY_MODULES_URL" "$inputs/CommunityModules.jar"
        } >"$fetcher/table"
        fetcher_program >"$fetcher/wget"
        chmod 0755 "$fetcher/wget"

        # The build, in a home of its own: opam's root, dune's cache and
        # Isabelle's user directory are under it, and opam asks the system for
        # no package. The switch is the exported one. The package is built by the
        # build its opam file states (`dune build -p tlapm @install`: tlapm, its
        # back ends and its standard library, and none of the tests or the
        # optional language server, whose packages are no dependency of the
        # package). `make release` then installs it relocatably, checks the
        # installation's basic proofs and its relocation, and packs it as a
        # release; `-o build` keeps it from running its own `build`, the
        # developer's `dune build` of every target, tests included.
        #
        # No jobserver of the caller reaches the build: under bx every unit is
        # given one in MAKEFLAGS, which opam and dune pass on to the `make -f
        # dune.mk` dune runs for Isabelle, and that makefile is right only run
        # serially, as tlapm's own build runs it. Its rule for the directories
        # Isabelle and Isabelle-test names both targets and not as a group, so a
        # parallel make runs it once for each at the same time: two tars unpack
        # Isabelle2025 while one of them renames it to Isabelle, and tar ends
        # "Directory renamed before its status could be extracted".
        home="$scratch/home"
        mkdir "$home"
        isolated=(env -u MAKEFLAGS -u MFLAGS -u CARGO_MAKEFLAGS HOME="$home" OPAMROOT="$home/.opam" XDG_CACHE_HOME="$home/.cache"
            XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share"
            OPAMYES=1 OPAMCOLOR=never OPAMNODEPEXTS=1 DUNE_CACHE=disabled)
        opam="$inputs/opam"
        # The build's log is kept beside the place when the build fails: the
        # scratch is removed on exit, and the step that failed is rarely in the
        # last lines, since dune prints each rule's output when the rule ends.
        log="$scratch/build.log"
        kept_log="$parent/tlaps-$commit.build.log"
        rm -f "$kept_log"
        {
            "${isolated[@]}" "$opam" init --bare --no-setup --disable-sandboxing pinned "$repository" &&
                "${isolated[@]}" "$opam" switch create tlapm --empty &&
                "${isolated[@]}" "$opam" switch import --switch tlapm "$switch_export" &&
                (cd "$source_dir" && "${isolated[@]}" PATH="$fetcher:$PATH" \
                    "$opam" exec --switch tlapm -- \
                    dune build -p tlapm --promote-install-files=false @install) &&
                (cd "$source_dir" && "${isolated[@]}" PATH="$fetcher:$PATH" \
                    "$opam" exec --switch tlapm -- make -o build release RELEASE_VERSION="$version")
        } >"$log" 2>&1 || {
            cp "$log" "$kept_log"
            die "tlapm $commit was not built; its whole log is at $kept_log: $(tail -n 20 "$log")"
        }

        release="$source_dir/_build/tlapm-$version-$(uname -m)-linux-gnu.tar.gz"
        [[ -f "$release" ]] || die "the build of tlapm $commit made no $release"
        released="$scratch/released"
        mkdir "$released"
        tar -xzf "$release" -C "$released" || die "tar could not unpack $release"
        built="$released/tlapm"
        for needed in bin/tlapm lib/tlapm/stdlib/TLAPS.tla \
            lib/tlapm/stdlib/CommunityModules.jar lib/tlapm/backends/bin/zenon \
            lib/tlapm/backends/bin/z3 lib/tlapm/backends/bin/ls4 \
            lib/tlapm/backends/Isabelle-install/heaps/TLA+; do
            [[ -e "$built/$needed" ]] || die "the release tlapm $commit built holds no tlapm/$needed"
        done
        tlaps_wrapper >"$built/bin/tlaps"
        chmod 0755 "$built/bin/tlaps"
        ;;
    kani)
        # The release bundle, unpacked as `cargo kani setup --use-local-bundle`
        # unpacks it, and the link `toolchain` it makes beside the bundle's
        # programs, to the Rust release the bundle was built against: here the
        # one scripts/install_rust.sh puts at ~/.local/rust/<release>, never a
        # rustup's. `kani-compiler` loads that release's compiler libraries
        # through the link, and `kani-driver` runs its cargo.
        toolchain="$(field toolchain)"
        [[ -n "$toolchain" ]] || die "the pin of kani in $pins names no toolchain"
        [[ -n "${HOME:-}" ]] || die "HOME is not set, and the Rust release Kani runs on is kept under it"
        tar -xzf "$fetched" -C "$unpacked" || die "tar could not unpack $url"
        built="$unpacked/kani-$version"
        for needed in bin/kani-driver bin/kani-compiler bin/cbmc rust-toolchain-version; do
            [[ -f "$built/$needed" ]] || die "$url holds no kani-$version/$needed"
        done
        bundled="$(<"$built/rust-toolchain-version")"
        [[ "$bundled" == "$toolchain-$KANI_HOST" ]] ||
            die "$url was built against Rust $bundled, and its pin names $toolchain"
        ln -s "$HOME/.local/rust/$toolchain" "$built/toolchain"
        kani_wrapper "$toolchain" standalone >"$built/bin/kani"
        kani_wrapper "$toolchain" cargo >"$built/bin/cargo-kani"
        chmod 0755 "$built/bin/kani" "$built/bin/cargo-kani"
        ;;
    cbmc)
        # The release's package for Ubuntu 24.04 on x64, unpacked and never
        # installed, as Storm's is: its usr/ tree is kept. Its programs ask the
        # system for the C and C++ runtimes alone.
        dpkg-deb -x "$fetched" "$unpacked" || die "dpkg-deb could not unpack $url"
        [[ -f "$unpacked/usr/bin/cbmc" ]] || die "$url holds no usr/bin/cbmc"
        built="$scratch/cbmc"
        mkdir -p "$built/bin"
        mv "$unpacked/usr" "$built/usr"
        cbmc_wrapper >"$built/bin/cbmc"
        chmod 0755 "$built/bin/cbmc"
        ;;
esac

if [[ -d "$place" ]]; then
    rmdir "$place"
fi
mv -T "$built" "$place"
echo "$tool $version fetched, admitted by its sha256, at $place"
