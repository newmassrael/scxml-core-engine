#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# smoke_bazel_consumer.sh [cc|rust] — build and run a Bazel consumer through each of
# SCE's Bazel channels, with Bzlmod and the pinned Bazel (scripts/lib/bazel_pins.sh):
#
#   embed      a freshly packaged embed/ tree, taken as module `sce` with
#              `local_path_override`, as a vendoring consumer does;
#   src_tree   this checkout, through scripts/sce_repo.bzl and `use_repo_rule`;
#   module     this checkout, taken as module `sce` with `local_path_override`,
#              as a consumer that builds Rust takes it (docs/adr/0238, D5).
#
# The argument names the part to run: `cc` is the first two channels, whose
# consumers are C and C++, and `rust` is the third. Without one, both are run. They
# are apart because the third builds the generator with Bazel, some fifteen minutes
# where nothing is built, and the first two are given one: the gate `embed-vendor`
# runs `cc`, and `bazel-trees`, which every source of the generator starts, runs
# `rust`.
#
# The consumer of the first two is tests/bazel_consumer/app. Bazel 9 is the pin
# because it is the major that refuses what older ones accepted (it removed the
# native C++ rules), and Bazel 7 and 8 accept the same files. Every step's output
# goes to a log that is printed when the step fails.
#
# The src_tree consumer also generates (docs/adr/0111, the amendments of
# 2026-12-08): tests/bazel_consumer/seam declares no generated file and builds
# //seam:seam_probe, C++ machines over a C11 library of three seams and their
# bodies, from plans the repository rule sce_codegen_plan asks this checkout's
# sce-codegen for (scripts/lib/sce_codegen.sh finds it, and builds it where no
# build has). The C library is compiled as ISO C11 with -Wall -Wextra
# -Wpedantic -Werror, and //seam:both_forge_runtimes_probe builds and runs the
# C++ unit that includes both forge runtimes' headers, the one the CMake tree
# compiles from backends/c/tests/unit. The packaged tree carries neither the C
# runtimes nor the rules, so the embed consumer has no such package; and where
# the toolchain's C compiler reads no 128-bit integer (MSVC, on Windows) the
# package is not built, which this script says, in its verdict line too. A plan
# asked of a generator that answers it was built from other sources than this
# checkout's is held to its refusal as well, and a generator that cannot say
# what it was built from is refused under this checkout's @sce and taken at its
# answers under the packaged one, which is no checkout (a registry's @sce has
# that shape).
#
# The module consumer is tests/bazel_consumer/rust (order step 5 of docs/adr/0238): the
# documents and the body of tests/seam_consumer, declared as a machine, the interface
# of the seam it calls, a body and a program, whose generations run the generator its
# own build builds. It names no Rust release, so it builds with the one rules_rust
# gives a root module that names none. Bazel then has to refuse what D2 leaves no edge
# for (order step 6): a target written by hand over the machine, its unit or the body,
# and the statechart with its seam undeclared, each a target of
# tests/bazel_consumer/rust/refused.BUILD. SCE's module pins its Rust and its crates for
# Linux hosts alone, so elsewhere this part is not built, which the verdict line says.
#
# SCE_BAZEL_SODIUM_PREFIX, when set, names the prefix of an installed libsodium:
# its headers in `include/`, its library in `lib/` (and its DLL in `bin/`, as
# vcpkg lays it out) or, on a multiarch system (Debian, Ubuntu), in
# `lib/<triplet>/`. The src_tree consumer then names it to
# sce_local_repository (`sodium`) and also builds and runs //app:cose_probe,
# through @sce//:sce_host_cose. Unset, the COSE probe is not built, which this
# script says, in its verdict line too: a probe not built is not reported as a
# pass. A gate that runs this smoke where a libsodium is installed names it.
#
# It runs where bash does, a Windows machine's Git Bash among them: a path
# written into a MODULE.bazel is given in the form the native Bazel reads.
#
# Exit codes: 0 every channel asked for built and its probes exited 0; 1 a channel
# failed; 2 the argument names no part; 3 no `bazel` (bazelisk) on PATH, so nothing
# could be measured.

set -euo pipefail

PART="${1:-all}"
case "${PART}" in
    all | cc | rust) ;;
    *)
        echo "smoke_bazel_consumer: ${PART} is no part of this smoke; it has cc and rust" >&2
        exit 2
        ;;
esac

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
source "${SCE_ROOT}/scripts/lib/bazel_pins.sh"
sce_bazel_select

if ! command -v bazel >/dev/null 2>&1; then
    echo "smoke_bazel_consumer: no bazel (bazelisk) on PATH — nothing measured" >&2
    exit 3
fi

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

run_logged() {
    local what="$1" log="$2"
    shift 2
    if ! "$@" >"${log}" 2>&1; then
        echo "smoke_bazel_consumer: ${what} FAILED; its output:" >&2
        cat "${log}" >&2
        return 1
    fi
}

# A path as Bazel reads it. On Windows the shell's /c/... form names nothing to
# the native Bazel, which takes C:/...; cygpath, which Git Bash and MSYS2 carry,
# converts it. Elsewhere the path is already the native one.
native_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s\n' "$1"
    fi
}

# stage_sodium <prefix> <dir>: copy the libsodium installed under <prefix> into
# <dir>, which becomes the repository Bazel reads: its headers to include/ and
# its library to lib/, a DLL to bin/. The library is taken from <prefix>/lib or,
# when that holds none, from <prefix>/lib/<triplet>, the multiarch directory
# the C compiler names (`cc -print-multiarch`). The copy holds libsodium alone,
# so its include/ is a directory of libsodium's headers and nothing else, where
# a prefix such as /usr holds every header of the system. Status 1 when
# <prefix> holds no libsodium headers or library.
stage_sodium() {
    local prefix="$1" dir="$2" libdir="" candidate triplet file found=0
    if [[ ! -f "${prefix}/include/sodium.h" || ! -d "${prefix}/include/sodium" ]]; then
        return 1
    fi
    local -a libdirs=("${prefix}/lib")
    triplet="$(cc -print-multiarch 2>/dev/null || true)"
    if [[ -n "${triplet}" ]]; then
        libdirs+=("${prefix}/lib/${triplet}")
    fi
    for candidate in "${libdirs[@]}"; do
        for file in libsodium.lib libsodium.so libsodium.a; do
            if [[ -f "${candidate}/${file}" ]]; then
                libdir="${candidate}"
                break 2
            fi
        done
    done
    if [[ -z "${libdir}" ]]; then
        return 1
    fi
    mkdir -p "${dir}/include" "${dir}/lib" "${dir}/bin"
    cp -R "${prefix}/include/sodium.h" "${prefix}/include/sodium" "${dir}/include/"
    for file in libsodium.lib libsodium.so libsodium.a; do
        if [[ -f "${libdir}/${file}" ]]; then
            cp -L "${libdir}/${file}" "${dir}/lib/"
            found=1
        fi
    done
    if [[ -f "${prefix}/bin/libsodium.dll" ]]; then
        cp "${prefix}/bin/libsodium.dll" "${dir}/bin/"
    fi
    (( found ))
}

# The BUILD file of a repository over the libsodium staged under $1: a
# cc_import of its library in the form the installation holds it (a DLL with
# its import library, a static library, or a shared object) and a cc_library
# that carries its headers. A static libsodium on Windows needs SODIUM_STATIC
# stated to its headers. Status 1 when $1 holds none of these forms.
sodium_build_file() {
    local prefix="$1" import defines=""
    if [[ -f "${prefix}/bin/libsodium.dll" && -f "${prefix}/lib/libsodium.lib" ]]; then
        import='interface_library = "lib/libsodium.lib", shared_library = "bin/libsodium.dll"'
    elif [[ -f "${prefix}/lib/libsodium.lib" ]]; then
        import='static_library = "lib/libsodium.lib"'
        defines='"SODIUM_STATIC=1"'
    elif [[ -f "${prefix}/lib/libsodium.so" ]]; then
        import='shared_library = "lib/libsodium.so"'
    elif [[ -f "${prefix}/lib/libsodium.a" ]]; then
        import='static_library = "lib/libsodium.a"'
    else
        return 1
    fi
    cat <<EOF
load("@rules_cc//cc:defs.bzl", "cc_import", "cc_library")

cc_import(
    name = "sodium_import",
    ${import},
)

cc_library(
    name = "sodium",
    hdrs = glob(["include/sodium.h", "include/sodium/**/*.h"]),
    includes = ["include"],
    defines = [${defines}],
    deps = [":sodium_import"],
    visibility = ["//visibility:public"],
)
EOF
}

failures=0
not_built=""
# A Bazel label is handed to Bazel with the shell's rewriting of a native
# program's arguments turned off for that one call: Git Bash and MSYS2 read
# `//app:probe` as a path and pass `/app:probe`, which Bazel refuses as a
# package name. Only this call: the other native programs the script runs
# (the Windows Python of package_embed.sh among them) are handed `/c/...`
# paths and need that rewriting. Elsewhere the two variables name nothing.
run_probe() {
    local consumer="$1" target="$2"
    echo "Bazel ${SCE_BAZEL_VERSION}: ${consumer} — build and run ${target}"
    if ! (cd "${WORK}/${consumer}" &&
        run_logged "${consumer} ${target}" "${WORK}/${consumer}.log" \
            env MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' bazel run "${target}"); then
        failures=$((failures + 1))
    fi
}
# expect_refused <consumer> <target> <phrase>: Bazel refuses to build <target>,
# and says <phrase> as it does. A target that is built, or one refused for
# another reason (a rule that no longer loads, a name that moved), is a failure.
expect_refused() {
    local consumer="$1" target="$2" phrase="$3"
    local log="${WORK}/${consumer}.refused.log"
    echo "Bazel ${SCE_BAZEL_VERSION}: ${consumer} — ${target} has to be refused"
    if (cd "${WORK}/${consumer}" &&
        env MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' bazel build "${target}") >"${log}" 2>&1; then
        echo "smoke_bazel_consumer: ${consumer} ${target} was built, and Bazel has to refuse it" >&2
        failures=$((failures + 1))
    elif ! grep -qF -- "${phrase}" "${log}"; then
        echo "smoke_bazel_consumer: ${consumer} ${target} failed without saying \"${phrase}\"; its output:" >&2
        cat "${log}" >&2
        failures=$((failures + 1))
    fi
}
# rust_consumer: the consumer that takes this checkout as its module `sce`, built and
# run, and what it has to be refused. Its settings are the module's own share of a machine, which Bazel reads from
# the root module alone.
rust_consumer() {
    if [[ "$(uname -s)" != Linux ]]; then
        echo "Bazel ${SCE_BAZEL_VERSION}: consumer_module not built: SCE's module pins its Rust for Linux hosts alone"
        not_built="${not_built}; //kiosk:serve not built (SCE's module pins its Rust for Linux hosts alone)"
        return
    fi
    local dir="${WORK}/consumer_module"
    mkdir -p "${dir}/kiosk/documents"
    cp -R "${SCE_ROOT}/tests/bazel_consumer/rust/." "${dir}/kiosk/"
    cp "${SCE_ROOT}/tests/seam_consumer/documents/dispenser.scxml" \
        "${SCE_ROOT}/tests/seam_consumer/documents/kiosk.scxml" "${dir}/kiosk/documents/"
    cp "${SCE_ROOT}/tests/seam_consumer/src/cup_dispenser.rs" "${dir}/kiosk/cups/src/"
    : > "${dir}/BUILD.bazel"
    echo "${SCE_BAZEL_VERSION}" > "${dir}/.bazelversion"
    grep '^build --local_resources=' "${SCE_ROOT}/.bazelrc" > "${dir}/.bazelrc"
    cat > "${dir}/MODULE.bazel" <<EOF
module(name = "consumer_module")

bazel_dep(name = "sce")

local_path_override(
    module_name = "sce",
    path = "${SCE_ROOT}",
)
EOF
    run_probe consumer_module //kiosk:serve
    cat "${SCE_ROOT}/tests/bazel_consumer/rust/refused.BUILD" >> "${dir}/kiosk/BUILD.bazel"
    expect_refused consumer_module //kiosk:machine_by_hand "//kiosk:kiosk' is not visible from"
    expect_refused consumer_module //kiosk:unit_by_hand "//kiosk:kiosk_generation' is not visible from"
    expect_refused consumer_module //kiosk:body_by_hand "//kiosk:cups' is not visible from"
    expect_refused consumer_module //kiosk:seam_undeclared '<sce:import src="dispenser.scxml">: file not found'
    (cd "${dir}" && bazel shutdown >/dev/null 2>&1) || true
}

# verdict <channels>: what the smoke says of the channels it ran, and its status.
verdict() {
    if [ "${failures}" -ne 0 ]; then
        echo "smoke_bazel_consumer: ${failures} channel(s) failed" >&2
        exit 1
    fi
    echo "smoke_bazel_consumer: PASS ($1, Bazel ${SCE_BAZEL_VERSION})${not_built}"
}

if [[ "${PART}" == rust ]]; then
    rust_consumer
    verdict module
    exit 0
fi

echo "Packaging embed/ into a scratch tree..."
run_logged "package_embed.sh" "${WORK}/package.log" \
    bash "${SCE_ROOT}/scripts/package_embed.sh" -o "${WORK}/embed" --skip-manifest

make_consumer() {
    local dir="$1"
    mkdir -p "${dir}/app"
    cp "${SCE_ROOT}/tests/bazel_consumer/app/BUILD.bazel" "${SCE_ROOT}/tests/bazel_consumer/app/probe.cpp" \
        "${SCE_ROOT}/tests/bazel_consumer/app/cose_probe.cpp" "${dir}/app/"
    : > "${dir}/BUILD.bazel"
    echo "${SCE_BAZEL_VERSION}" > "${dir}/.bazelversion"
}

make_consumer "${WORK}/consumer_embed"
cat > "${WORK}/consumer_embed/MODULE.bazel" <<EOF
module(name = "consumer_embed")

bazel_dep(name = "rules_cc", version = "${SCE_BAZEL_RULES_CC_VERSION}")
bazel_dep(name = "sce")

local_path_override(
    module_name = "sce",
    path = "$(native_path "${WORK}/embed")",
)
EOF

# new_local_repository, declared once for the repositories below that are made
# with it: the libsodium, and the directory that holds the generator.
LOCAL_REPOSITORY_RULE=""
local_repository_rule() {
    LOCAL_REPOSITORY_RULE='
new_local_repository = use_repo_rule("@bazel_tools//tools/build_defs/repo:local.bzl", "new_local_repository")
'
}

# The libsodium the src_tree consumer names, when one is given.
SODIUM_REPOSITORY=""
SODIUM_ATTRIBUTE=""
if [[ -n "${SCE_BAZEL_SODIUM_PREFIX:-}" ]]; then
    if ! stage_sodium "${SCE_BAZEL_SODIUM_PREFIX}" "${WORK}/libsodium" ||
        ! sodium_build="$(sodium_build_file "${WORK}/libsodium")"; then
        echo "smoke_bazel_consumer: SCE_BAZEL_SODIUM_PREFIX=${SCE_BAZEL_SODIUM_PREFIX} holds no libsodium" \
            "(include/sodium.h and include/sodium/, and libsodium.lib, libsodium.so or libsodium.a" \
            "in lib/ or lib/<triplet>/)" >&2
        exit 1
    fi
    local_repository_rule
    SODIUM_REPOSITORY="
new_local_repository(
    name = \"libsodium\",
    path = \"$(native_path "${WORK}/libsodium")\",
    build_file_content = \"\"\"
${sodium_build}
\"\"\",
)
"
    SODIUM_ATTRIBUTE='    sodium = "@libsodium//:sodium",'
fi

make_consumer "${WORK}/consumer_src_tree"
cp "${SCE_ROOT}/scripts/sce_repo.bzl" "${WORK}/consumer_src_tree/"

# The package //seam of the src_tree consumer: C++ machines over a C11 library
# of three seams and their bodies, each file from its one place in the tree. The
# bodies are one C source, which includes the C11 header of every seam it holds
# a body of, so the seams and the machines named below are the ones
# tests/CMakeLists.txt compiles that source with
# (the_conformance_cmake_route_declares_what_the_generator_plans.rs). The
# two plans are asked of this checkout's generator, which Bazel is handed as the
# one file of a repository of its own, a copy, so nothing else of the directory
# a build leaves it in is a repository's. Bazel 7 reads `implementation_deps`
# under the flag the consumer's .bazelrc states, and later ones accept it.
#
# Not on Windows: MSVC's C compiler reads no 128-bit integer, which the checked
# call under a seam's entry is compiled in (`sce/seam_call.h`), as the CMake
# tree leaves AStatechartCallsASeamTest out there.
SEAM_REPOSITORIES=""
SEAM_NOT_BUILT=""
if command -v cygpath >/dev/null 2>&1; then
    SEAM_NOT_BUILT="MSVC's C compiler reads no 128-bit integer"
else
    source "${SCE_ROOT}/scripts/lib/sce_codegen.sh"
    if ! SCE_CODEGEN_BIN="$(sce_codegen_require "${SCE_ROOT}")"; then
        echo "smoke_bazel_consumer: no sce-codegen to ask a plan of" >&2
        exit 1
    fi
    mkdir -p "${WORK}/sce_codegen" "${WORK}/stale_codegen" "${WORK}/consumer_src_tree/seam"
    cp "${SCE_CODEGEN_BIN}" "${WORK}/sce_codegen/sce-codegen"
    # A generator built from other sources than the checkout's, as the program
    # answers verify-generator: the plan rule has to refuse it before it asks
    # any plan (docs/adr/0111, the amendment of 2026-12-09).
    printf '%s\n' '#!/bin/sh' \
        'echo "this sce-codegen was built from different sources than $3 holds" >&2' \
        'exit 20' >"${WORK}/stale_codegen/sce-codegen"
    chmod 755 "${WORK}/stale_codegen/sce-codegen"
    # A generator that cannot say what it was built from, as one built where its
    # sources could not be read answers, and otherwise this checkout's: refused
    # where @sce is a checkout, and asked for its plan where @sce is a packaged
    # tree, which holds nothing to compare it to.
    mkdir -p "${WORK}/unwitnessed_codegen"
    printf '%s\n' '#!/bin/sh' \
        'if [ "$1" = verify-generator ]; then' \
        '    echo "this sce-codegen carries no source witness" >&2' \
        '    exit 20' \
        'fi' \
        "exec '${WORK}/sce_codegen/sce-codegen' \"\$@\"" >"${WORK}/unwitnessed_codegen/sce-codegen"
    chmod 755 "${WORK}/unwitnessed_codegen/sce-codegen"
    cp "${SCE_ROOT}/tests/bazel_consumer/seam/BUILD.bazel" "${SCE_ROOT}/tests/bazel_consumer/seam/seam_probe.cpp" \
        "${SCE_ROOT}/tests/integration/seam_call/seam_bodies.h" \
        "${SCE_ROOT}/tests/integration/seam_call/seam_bodies.c" \
        "${SCE_ROOT}/backends/c/tests/unit/c11_headers_beside_cpp_forge_test.cpp" \
        "${WORK}/consumer_src_tree/seam/"
    for document in stock label meter shop desk gauge; do
        cp "${SCE_ROOT}/backends/rust/seam-conformance/documents/${document}.scxml" \
            "${WORK}/consumer_src_tree/seam/"
    done
    echo "build --experimental_cc_implementation_deps" > "${WORK}/consumer_src_tree/.bazelrc"
    local_repository_rule
    SEAM_REPOSITORIES="
new_local_repository(
    name = \"sce_codegen\",
    path = \"$(native_path "${WORK}/sce_codegen")\",
    build_file_content = 'exports_files([\"sce-codegen\"])',
)

new_local_repository(
    name = \"stale_codegen\",
    path = \"$(native_path "${WORK}/stale_codegen")\",
    build_file_content = 'exports_files([\"sce-codegen\"])',
)

new_local_repository(
    name = \"unwitnessed_codegen\",
    path = \"$(native_path "${WORK}/unwitnessed_codegen")\",
    build_file_content = 'exports_files([\"sce-codegen\"])',
)

sce_codegen_plan = use_repo_rule(\"//:sce_repo.bzl\", \"sce_codegen_plan\")

# The seams, as the C11 their bodies are written against.
sce_codegen_plan(
    name = \"seam_bodies_plan\",
    codegen = \"@sce_codegen//:sce-codegen\",
    documents = [
        \"//seam:stock.scxml\",
        \"//seam:label.scxml\",
        \"//seam:meter.scxml\",
    ],
    language = \"c11\",
)

# The machines that import them, as C++: each reads the seam it imports.
sce_codegen_plan(
    name = \"seam_machines_plan\",
    codegen = \"@sce_codegen//:sce-codegen\",
    documents = [
        \"//seam:shop.scxml\",
        \"//seam:desk.scxml\",
        \"//seam:gauge.scxml\",
    ],
    imports = [
        \"//seam:stock.scxml\",
        \"//seam:label.scxml\",
        \"//seam:meter.scxml\",
    ],
    language = \"cpp\",
)

# A plan asked of a generator that was not built from the checkout @sce was
# made from, which the rule refuses; nothing loads it but the refusal below.
sce_codegen_plan(
    name = \"stale_generator_plan\",
    codegen = \"@stale_codegen//:sce-codegen\",
    documents = [\"//seam:stock.scxml\"],
    language = \"c11\",
)

# A plan asked of a generator that cannot say what it was built from, which
# the rule refuses where @sce is a checkout.
sce_codegen_plan(
    name = \"unwitnessed_generator_plan\",
    codegen = \"@unwitnessed_codegen//:sce-codegen\",
    documents = [\"//seam:stock.scxml\"],
    language = \"c11\",
)
"

    # The packaged consumer asks the same generator for a plan of one
    # document: its @sce is a module of the packaged tree, made with no record
    # of a checkout and holding none of the generator's sources, so the rule
    # finds no checkout to hold the program to and asks it, as it would under
    # a registry's @sce. //plan:planned builds only when the plan was answered.
    cp "${SCE_ROOT}/scripts/sce_repo.bzl" "${WORK}/consumer_embed/"
    mkdir -p "${WORK}/consumer_embed/plan"
    cp "${SCE_ROOT}/backends/rust/seam-conformance/documents/stock.scxml" "${WORK}/consumer_embed/plan/"
    cat >"${WORK}/consumer_embed/plan/BUILD.bazel" <<'EOF'
load("@unwitnessed_embed_plan//:plan.bzl", "PLAN")

filegroup(
    name = "planned",
    srcs = ["stock.scxml"] if PLAN["generations"] else ["the plan names no generation"],
)
EOF
    cat >>"${WORK}/consumer_embed/MODULE.bazel" <<EOF

new_local_repository = use_repo_rule("@bazel_tools//tools/build_defs/repo:local.bzl", "new_local_repository")

new_local_repository(
    name = "unwitnessed_codegen",
    path = "$(native_path "${WORK}/unwitnessed_codegen")",
    build_file_content = 'exports_files(["sce-codegen"])',
)

sce_codegen_plan = use_repo_rule("//:sce_repo.bzl", "sce_codegen_plan")

sce_codegen_plan(
    name = "unwitnessed_embed_plan",
    codegen = "@unwitnessed_codegen//:sce-codegen",
    documents = ["//plan:stock.scxml"],
    language = "c11",
)
EOF
fi

cat > "${WORK}/consumer_src_tree/MODULE.bazel" <<EOF
module(name = "consumer_src_tree")

bazel_dep(name = "rules_cc", version = "${SCE_BAZEL_RULES_CC_VERSION}")
${LOCAL_REPOSITORY_RULE}
${SODIUM_REPOSITORY}
sce_local_repository = use_repo_rule("//:sce_repo.bzl", "sce_local_repository")

sce_local_repository(
    name = "sce",
    path = "$(native_path "${SCE_ROOT}")",
${SODIUM_ATTRIBUTE}
)
${SEAM_REPOSITORIES}
EOF

for consumer in consumer_embed consumer_src_tree; do
    run_probe "${consumer}" //app:probe
    if [[ "${consumer}" == consumer_embed && -z "${SEAM_NOT_BUILT}" ]]; then
        # A generator that cannot say what it was built from is asked for its
        # plan where @sce is no checkout.
        echo "Bazel ${SCE_BAZEL_VERSION}: ${consumer} — build //plan:planned"
        if ! (cd "${WORK}/${consumer}" &&
            run_logged "${consumer} //plan:planned" "${WORK}/${consumer}.plan.log" \
                env MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' bazel build //plan:planned); then
            failures=$((failures + 1))
        fi
    fi
    if [[ "${consumer}" == consumer_src_tree ]]; then
        if [[ -n "${SODIUM_ATTRIBUTE}" ]]; then
            run_probe "${consumer}" //app:cose_probe
        else
            echo "Bazel ${SCE_BAZEL_VERSION}: ${consumer} — //app:cose_probe not built: SCE_BAZEL_SODIUM_PREFIX names no libsodium"
            not_built="${not_built}; //app:cose_probe not built (SCE_BAZEL_SODIUM_PREFIX names no libsodium)"
        fi
        if [[ -z "${SEAM_NOT_BUILT}" ]]; then
            run_probe "${consumer}" //seam:seam_probe
            run_probe "${consumer}" //seam:both_forge_runtimes_probe
            # A generator built from other sources than the checkout's is
            # asked no plan.
            expect_refused "${consumer}" @stale_generator_plan//... \
                "is not the generator of"
            # Nor is one that cannot say what it was built from.
            expect_refused "${consumer}" @unwitnessed_generator_plan//... \
                "carries no source witness"
        else
            echo "Bazel ${SCE_BAZEL_VERSION}: ${consumer} — //seam not built: ${SEAM_NOT_BUILT}"
            not_built="${not_built}; //seam not built (${SEAM_NOT_BUILT})"
        fi
    fi
    (cd "${WORK}/${consumer}" && bazel shutdown >/dev/null 2>&1) || true
done

if [[ "${PART}" == cc ]]; then
    verdict "embed + src_tree"
else
    rust_consumer
    verdict "embed + src_tree + module"
fi
