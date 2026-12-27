# SCEBuildLowering.cmake
# Single source of truth for building and linking sce-build's C lowering
# surface into the C++ engine.
#
#   include(${REPO_ROOT}/cmake/SCEBuildLowering.cmake)
#   # target `SCE::Lowering` now exists
#
# ── Why this builds rather than finds ─────────────────────────────────
#
# `SCEFindCodegen.cmake` FINDS its artifact, because every lane already
# builds `sce-codegen` as an explicit step before configuring. Nothing
# builds this one, and adding a step to the eight workflows that build a
# C++ target is eight places to drift — the same shape as the ~100
# hand-spelled profile paths that module's header records. Cargo is
# present wherever a C++ target is built (every such workflow runs
# `.github/actions/install-rust` before CMake), so building here costs
# one place instead of eight.
#
# ── Why a staticlib ───────────────────────────────────────────────────
#
# A cdylib would need an RPATH, an install rule and a copy beside every
# test binary before anything could run. A staticlib links like `lua54`
# does and leaves no runtime artifact to locate. The D1 ledger's size row
# was measured on a cdylib because that is the right instrument for "how
# much lowering code is reachable"; what an image PAYS for the shape
# actually chosen is measured separately and is larger — see
# `scripts/measure-lowering-footprint.sh` and the ledger's
# `link-beside-lua` row.
#
# ── Ask cargo where it put the artifact ───────────────────────────────
#
# Not `${CMAKE_SOURCE_DIR}/target/release/libsce_build.a`. Spelling a
# profile directory is what `codegen_binary_resolution` exists to forbid:
# a second copy of the path is a second copy of the profile ORDER, and
# moving the profile moved only some of them. `--message-format=json`
# makes cargo answer.

# ── One rule for every tree ───────────────────────────────────────────
#
# `sce_link_ecmascript_frontend(<target>)` is how a target takes the
# frontend, native and emscripten alike. It links `SCE::Lowering` and
# defines `SCE_HAS_LOWERING_FFI` in one call, so the definition (which
# makes `LuaEngine::acceptsLanguage(ECMAScript)` true and compiles the
# call into the engine) can never be set without the symbols it calls.
# The emscripten trees used to skip both lines, on the reasoning that the
# staticlib built here was the host's; that left the engine in those
# trees refusing every ECMAScript document by design, and eight suites
# that hand it one failed there. The tree now builds the staticlib for its
# own target, so the rule has no arm that depends on the platform.
function(sce_link_ecmascript_frontend target)
    include("${CMAKE_CURRENT_FUNCTION_LIST_DIR}/SCEBuildLowering.cmake")
    target_link_libraries(${target} PUBLIC SCE::Lowering)
    target_compile_definitions(${target} PUBLIC SCE_HAS_LOWERING_FFI)
endfunction()

if(TARGET SCE::Lowering)
    return()
endif()

get_filename_component(_SCE_LOWERING_ROOT "${CMAKE_CURRENT_LIST_DIR}" DIRECTORY)

# The cargo the staticlib is built with is the one of the release
# rust-toolchain.toml pins, the one every other cargo of this checkout runs.
# find_program keeps the path it found in the cache, so a tree configured
# before the pin moved kept the old release's cargo: it built into the same
# target/ as the new release and each refused the other's crates (E0514, seen
# 2026-11-27 with 1.99.1 and 1.100.0). The cached cargo is therefore asked its
# release at every configure and found again when it is not the pinned one,
# first where a gate unit installs the release (~/.local/rust/<release>, as
# scripts/lib/rust_toolchains.sh does), then on PATH, whose rustup proxy reads
# the pin in this directory. A move of the pin configures the tree again.
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
             "${_SCE_LOWERING_ROOT}/rust-toolchain.toml")
file(STRINGS "${_SCE_LOWERING_ROOT}/rust-toolchain.toml" _sce_rust_channel
     REGEX "^channel = \"[0-9]+\\.[0-9]+\\.[0-9]+\"$")
if(NOT _sce_rust_channel MATCHES "^channel = \"([0-9]+\\.[0-9]+\\.[0-9]+)\"$")
    message(FATAL_ERROR
        "SCE: rust-toolchain.toml no longer pins a release as "
        "channel = \"<major>.<minor>.<patch>\", and the lowering staticlib is "
        "built with that release.")
endif()
set(_sce_rust_release "${CMAKE_MATCH_1}")

function(_sce_cargo_release cargo out)
    execute_process(
        COMMAND "${cargo}" --version
        WORKING_DIRECTORY "${_SCE_LOWERING_ROOT}"
        OUTPUT_VARIABLE _version
        ERROR_QUIET
        RESULT_VARIABLE _rc)
    if(_rc EQUAL 0 AND _version MATCHES "^cargo ([0-9]+\\.[0-9]+\\.[0-9]+)")
        set(${out} "${CMAKE_MATCH_1}" PARENT_SCOPE)
    else()
        set(${out} "" PARENT_SCOPE)
    endif()
endfunction()

if(SCE_CARGO)
    _sce_cargo_release("${SCE_CARGO}" _sce_cargo_found)
    if(NOT _sce_cargo_found STREQUAL _sce_rust_release)
        unset(SCE_CARGO CACHE)
    endif()
endif()
find_program(SCE_CARGO cargo
             HINTS "$ENV{HOME}/.local/rust/${_sce_rust_release}/bin"
             NO_DEFAULT_PATH)
find_program(SCE_CARGO cargo)
if(NOT SCE_CARGO)
    message(FATAL_ERROR
        "SCE: cargo not found, and sce_scripting links sce-build's lowering "
        "surface. Install a Rust toolchain, or configure with "
        "-DSCE_ENABLE_LUA=OFF.")
endif()
_sce_cargo_release("${SCE_CARGO}" _sce_cargo_found)
if(NOT _sce_cargo_found STREQUAL _sce_rust_release)
    message(FATAL_ERROR
        "SCE: the cargo found at ${SCE_CARGO} is of Rust ${_sce_cargo_found}, and "
        "rust-toolchain.toml pins ${_sce_rust_release}. Two releases building into "
        "one target/ refuse each other's crates. Install the pinned release "
        "(scripts/install_rust.sh, or rustup, which reads the pin), or put its "
        "cargo first on PATH.")
endif()

# The release SCE_CARGO is of, for every other cargo this tree runs: the
# cross-language test of tests/cmake/mesh_https.cmake runs one, and so does the
# one tests/CMakeLists.txt has the example of a test manager run by, each in the
# environment cmake/SCECargoEnv.cmake gives it.
set(SCE_RUST_RELEASE "${_sce_rust_release}" CACHE INTERNAL
    "The Rust release rust-toolchain.toml pins, which SCE_CARGO is of")

# Release, deliberately, and unlike the generator. The generator's cost is
# process start-up, so a debug build of it is free; this one is compiled
# INTO the engine and its per-call cost is the number the D1 ledger
# reports (577ns parsed against 1085ns rewritten). A debug build would
# make the engine slower than the rewriter it is replacing and the
# comparison meaningless.
#
# What this module writes goes to the binary directory of the directory that
# includes it first: SCE's own sce/ where SCE builds its scripting tier, the JNI
# library's in the Kotlin tree. Not the top of the build, which in a project
# that builds SCE as a subproject is that project's directory.
set(_SCE_LOWERING_BINARY_DIR "${CMAKE_CURRENT_BINARY_DIR}")
set(_SCE_LOWERING_STAMP "${_SCE_LOWERING_BINARY_DIR}/sce_lowering_build.stamp")
set(_SCE_LOWERING_PATHFILE "${_SCE_LOWERING_BINARY_DIR}/sce_lowering_path.txt")
set(_SCE_LOWERING_NATIVELIBSFILE "${_SCE_LOWERING_BINARY_DIR}/sce_lowering_native_libs.txt")

# `--no-default-features` drops `xsd`, whose libxml2 the lowering entry
# points cannot reach. Keeping it would make every C++ consumer inherit a
# C library for code the linker discards.
#
# An emscripten tree builds for `wasm32-unknown-emscripten`, into a cargo
# directory of its own under the tree's binary directory (see
# SCEBuildLoweringRun.cmake for why). A tree with threads builds with the
# pinned nightly (`scripts/lib/wasm_rust.sh` says why), read here from the
# line that pins it rather than spelled, so the pin has one home. The nightly
# is the toolchain bx.toml declares (`[platform.linux.tools.rust-nightly]`),
# found where that declaration puts it, ~/.local/rust/<nightly>, and built
# with by its own cargo with its `bin/` first on PATH: no rustup proxy is asked
# which toolchain is meant, so a build machine that has no rustup toolchain of
# that name builds it the same.
set(_SCE_LOWERING_TARGET "")
set(_SCE_LOWERING_TARGET_DIR "")
set(_SCE_LOWERING_NIGHTLY_BIN "")
if(EMSCRIPTEN)
    set(_SCE_LOWERING_TARGET "wasm32-unknown-emscripten")
    set(_SCE_LOWERING_TARGET_DIR "${_SCE_LOWERING_BINARY_DIR}/sce_lowering_cargo")
    if(SCE_WASM_THREADS)
        file(STRINGS "${_SCE_LOWERING_ROOT}/scripts/lib/rust_toolchains.sh" _pin
             REGEX "^SCE_RUST_NIGHTLY=\"nightly-[0-9-]+\"$")
        if(NOT _pin MATCHES "^SCE_RUST_NIGHTLY=\"(nightly-[0-9-]+)\"$")
            message(FATAL_ERROR
                "SCE: scripts/lib/rust_toolchains.sh no longer has a "
                "SCE_RUST_NIGHTLY=\"nightly-<date>\" line, and the "
                "threaded emscripten tree builds the frontend with it.")
        endif()
        set(_sce_lowering_nightly "${CMAKE_MATCH_1}")
        set(_SCE_LOWERING_NIGHTLY_BIN "$ENV{HOME}/.local/rust/${_sce_lowering_nightly}/bin")
        if(NOT EXISTS "${_SCE_LOWERING_NIGHTLY_BIN}/cargo")
            message(FATAL_ERROR
                "SCE: the threaded emscripten tree builds the ECMAScript "
                "frontend with Rust ${_sce_lowering_nightly}, and it is not "
                "installed at ${_SCE_LOWERING_NIGHTLY_BIN}. A build machine "
                "gets it from bx.toml (bx-provision <alias> --apply); anywhere "
                "else: scripts/install_rust.sh --declared ${_sce_lowering_nightly}")
        endif()
    endif()
endif()

execute_process(
    COMMAND "${CMAKE_COMMAND}"
            -DSCE_CARGO=${SCE_CARGO}
            -DSCE_LOWERING_ROOT=${_SCE_LOWERING_ROOT}
            -DSCE_LOWERING_PATHFILE=${_SCE_LOWERING_PATHFILE}
            -DSCE_LOWERING_NATIVELIBSFILE=${_SCE_LOWERING_NATIVELIBSFILE}
            -DSCE_LOWERING_STATICLIB_SUFFIX=${CMAKE_STATIC_LIBRARY_SUFFIX}
            -DSCE_LOWERING_TARGET=${_SCE_LOWERING_TARGET}
            -DSCE_LOWERING_TARGET_DIR=${_SCE_LOWERING_TARGET_DIR}
            -DSCE_LOWERING_NIGHTLY_BIN=${_SCE_LOWERING_NIGHTLY_BIN}
            -DSCE_LOWERING_RUST_RELEASE=${_sce_rust_release}
            -P "${CMAKE_CURRENT_LIST_DIR}/SCEBuildLoweringRun.cmake"
    RESULT_VARIABLE _sce_lowering_rc
)
if(NOT _sce_lowering_rc EQUAL 0)
    if(EMSCRIPTEN)
        message(FATAL_ERROR
            "SCE: building sce-build's lowering staticlib for "
            "${_SCE_LOWERING_TARGET} failed (${_sce_lowering_rc}). It needs "
            "the target in the Rust release on PATH, and for a tree with "
            "threads the pinned nightly with rust-src; scripts/lib/wasm_rust.sh "
            "says where each comes from (`sce_wasm_rust_missing` names what "
            "is absent).")
    endif()
    message(FATAL_ERROR
        "SCE: building sce-build's lowering staticlib failed (${_sce_lowering_rc}). "
        "Reproduce with: cargo rustc -p sce-build --lib --release "
        "--crate-type staticlib --no-default-features --features ffi")
endif()

file(READ "${_SCE_LOWERING_PATHFILE}" SCE_LOWERING_LIB)
string(STRIP "${SCE_LOWERING_LIB}" SCE_LOWERING_LIB)
if(NOT EXISTS "${SCE_LOWERING_LIB}")
    message(FATAL_ERROR
        "SCE: cargo reported '${SCE_LOWERING_LIB}' for the lowering staticlib "
        "and it does not exist.")
endif()

add_library(SCE::Lowering STATIC IMPORTED GLOBAL)
set_target_properties(SCE::Lowering PROPERTIES
    IMPORTED_LOCATION "${SCE_LOWERING_LIB}"
    INTERFACE_INCLUDE_DIRECTORIES "${_SCE_LOWERING_ROOT}/sce/include"
)
# What a Rust staticlib needs from the platform is what rustc reported for
# it (`native-static-libs`, read by SCEBuildLoweringRun.cmake): on Linux the
# C library, threads, `dlsym` and libm; on Windows kernel32, ws2_32, bcrypt and
# the CRT it was built against. A list written here would be one platform's,
# which is how a Windows link came to be asked for `pthread dl m`. A `-l<name>`
# is the library `<name>`, a `-framework <name>` pair is kept whole, any other
# switch (a `/defaultlib:` of MSVC, a `-pthread`) is a link option, and the
# rest are library files the linker finds by name (`kernel32.lib`). An
# emscripten link takes none: its libc has them, and `-ldl` names a library
# emcc does not ship.
if(NOT EMSCRIPTEN)
    file(READ "${_SCE_LOWERING_NATIVELIBSFILE}" _sce_lowering_native)
    separate_arguments(_sce_lowering_native UNIX_COMMAND "${_sce_lowering_native}")
    set(_sce_lowering_libs "")
    set(_sce_lowering_options "")
    set(_sce_lowering_framework FALSE)
    foreach(_item IN LISTS _sce_lowering_native)
        if(_sce_lowering_framework)
            list(APPEND _sce_lowering_libs "-framework ${_item}")
            set(_sce_lowering_framework FALSE)
        elseif(_item STREQUAL "-framework")
            set(_sce_lowering_framework TRUE)
        elseif(_item MATCHES "^-l(.+)$")
            list(APPEND _sce_lowering_libs "${CMAKE_MATCH_1}")
        elseif(_item MATCHES "^[-/]")
            list(APPEND _sce_lowering_options "${_item}")
        else()
            list(APPEND _sce_lowering_libs "${_item}")
        endif()
    endforeach()
    set_property(TARGET SCE::Lowering PROPERTY
        INTERFACE_LINK_LIBRARIES "${_sce_lowering_libs}")
    set_property(TARGET SCE::Lowering PROPERTY
        INTERFACE_LINK_OPTIONS "${_sce_lowering_options}")
    message(STATUS "SCE: lowering surface links ${_sce_lowering_libs} ${_sce_lowering_options}")
endif()

message(STATUS "SCE: lowering surface -> ${SCE_LOWERING_LIB}")
