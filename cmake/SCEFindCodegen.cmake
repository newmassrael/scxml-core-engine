# SCEFindCodegen.cmake
# Single source of truth for locating the sce-codegen binary from CMake.
#
#   include(${REPO_ROOT}/cmake/SCEFindCodegen.cmake)
#   # SCE_CODEGEN now holds the resolved path
#
# Priority: 1) SCE_CODEGEN (already set by a parent CMake / installed package,
#              or given with -D, relative to the directory cmake runs in)
#           2) In-tree cargo build output (debug, then release)
#           3) System PATH
#
# Debug comes first because that is the only profile anything in this
# repository now builds the generator in: the binary runs identically
# either way (its cost is process start-up and I/O, not optimisation),
# while a release build compiles the whole dependency tree a second
# time instead of sharing the one clippy and the test suite already
# produced. `target/release` stays in the search path so a tree that
# still holds an older release build keeps working — but it is looked
# at second, or a stale binary would silently outrank a fresh one.
#
# Consumers include this module instead of naming a profile, because
# naming one is what broke: the profile was spelled out independently
# at ~100 sites across five languages, and moving it moved only some of
# them — the conformance jobs then looked for a release binary CI no
# longer produced. `codegen_binary_resolution.rs` fails if a profile-
# specific path reappears outside the four ecosystem locators.

# A path given on the command line is a path to a file, and is declared one
# here, before anything reads it. `-DSCE_CODEGEN=target/debug/sce-codegen`
# makes an untyped cache entry that keeps the text as written, and a relative
# path then names another file to each reader: the generation rules list
# SCE_CODEGEN in DEPENDS, and a subdirectory's rule resolves it against that
# subdirectory's build directory, so the build of `tests/` needed
# `tests/target/debug/sce-codegen`, which no rule makes. That is the reproduce
# command a red ThreadSanitizer gate printed, run from the root of a clean
# checkout as it said. CMake has its own answer for such an entry: typing an
# untyped one FILEPATH with `set(CACHE)` converts a relative value to an
# absolute one against the directory cmake was run from, the directory the
# person who wrote the path meant it from. A guess at the base here (the
# source or the build directory) would be right only for some callers.
#
# Only an untyped entry is touched: an includer's typed entry is its own to
# spell, and so is a normal variable it set over the entry, which this
# configure reads instead (declaring the entry would remove that variable
# under the OLD behaviour of CMP0126). An empty entry names no file, and is
# dropped rather than declared: kept, typed or not, its empty value is one
# `find_program` below reads as a result already found, so the search would
# not run and the configure would stop on "not found" with the generator in
# place.
get_property(_sce_codegen_type CACHE SCE_CODEGEN PROPERTY TYPE)
get_property(_sce_codegen_given CACHE SCE_CODEGEN PROPERTY VALUE)
if(_sce_codegen_type STREQUAL "UNINITIALIZED"
        AND "${SCE_CODEGEN}" STREQUAL "${_sce_codegen_given}")
    if("${_sce_codegen_given}" STREQUAL "")
        unset(SCE_CODEGEN CACHE)
    else()
        set(SCE_CODEGEN "${_sce_codegen_given}" CACHE FILEPATH
            "The sce-codegen binary the configure and the generation rules run")
    endif()
endif()

# A cached path that no longer exists is worse than no path at all.
# `find_program` writes SCE_CODEGEN into CMakeCache.txt, CI restores that
# cache between runs, and `sce_codegen_drop_stale_release` deletes the
# release binary a debug-only build will not produce. The cache then names
# a file that is gone, `if(NOT SCE_CODEGEN)` is false so nothing re-resolves,
# and every generator call fails with an EMPTY error — the caller reports
# "sce-codegen list-fixtures --harness simple failed for <path>:" and stops.
# That is the C++ W3C lane's red on 2026-08-11, reproduced locally by
# configuring once and then removing the binary the cache had recorded.
if(SCE_CODEGEN AND NOT EXISTS "${SCE_CODEGEN}")
    message(STATUS
        "SCE: cached sce-codegen '${SCE_CODEGEN}' no longer exists — re-resolving")
    unset(SCE_CODEGEN CACHE)
endif()

# The generator is a program of the HOST, whatever the build targets. A cross
# toolchain re-roots every search under its sysroot when its
# CMAKE_FIND_ROOT_PATH_MODE_PROGRAM says ONLY or BOTH, which would find no
# generator, or a target binary that cannot run here, where the configure and
# the build run it (`execute_process`, `add_custom_command`). Emscripten's
# toolchain file happens to set that mode to NEVER, but the answer must not
# rest on which toolchain configured the tree, so both searches leave the
# find root out themselves (`NO_CMAKE_FIND_ROOT_PATH`). A command named by a
# full path is not run through CMAKE_CROSSCOMPILING_EMULATOR either: CMake
# wraps only a command that names an executable target of the build.
if(NOT SCE_CODEGEN)
    get_filename_component(_SCE_FIND_CODEGEN_ROOT "${CMAKE_CURRENT_LIST_DIR}" DIRECTORY)
    find_program(SCE_CODEGEN sce-codegen
        PATHS "${_SCE_FIND_CODEGEN_ROOT}/target/debug"
              "${_SCE_FIND_CODEGEN_ROOT}/target/release"
        NO_DEFAULT_PATH
        NO_CMAKE_FIND_ROOT_PATH
    )
    if(NOT SCE_CODEGEN)
        find_program(SCE_CODEGEN sce-codegen NO_CMAKE_FIND_ROOT_PATH)
    endif()
endif()

if(NOT SCE_CODEGEN)
    message(FATAL_ERROR
        "SCE: sce-codegen not found. Build it with: "
        "cargo build --bin sce-codegen --features cli -p sce-build")
endif()

# ── Generation is reproducible ────────────────────────────────────────
#
# Build-time generation needs no environment of its own: the §6.2.6 header
# carries no timestamp, so the same generator over the same input writes the
# same bytes on every run. That is load-bearing rather than cosmetic —
# `scripts/mutate`'s second question is "did restoring the source restore
# the binaries", and while the header carried a wall-clock `generated-at`
# (pinned here through an `SCE_CODEGEN_ENV` prefix until it was retired) a
# no-op rebuild produced a different binary, and every case against a ctest
# target compiling generated sources came back INCONCLUSIVE.

# ── The generator's age ───────────────────────────────────────────────
#
# Finding the binary is not the same as finding the right one, and until
# here nothing checked the difference. CMake does not build sce-codegen:
# the generation rules list it in DEPENDS, so a *changed* binary
# regenerates, but no rule produces a new one. `target/` is also excluded
# from the transfer that populates a build machine, so a tree whose Rust
# sources are current can generate with a binary that is months old. That
# happened on 2026-08-13 — one commit compiled here and failed there, and
# the only difference between the two trees was which binary was on disk.
#
# The binary answers the question itself (`sce_build::generator_witness`
# says why the comparison must live on that side), so this asks and reports.
# The previous attempt compared mtimes from here and had to be reverted:
# the transfer is `rsync` without `-t`, so every arriving source outranked
# the remote binary and the check refused every remote configure.
#
# Only in a tree that holds the generator's sources. An installed or
# vendored SCE has nothing to compare against, and a check that cannot run
# must skip rather than fail — reporting "cannot run" as "you are stale"
# is the misattribution this repository has already paid for twice.
get_filename_component(_SCE_WITNESS_ROOT "${CMAKE_CURRENT_LIST_DIR}" DIRECTORY)
if(EXISTS "${_SCE_WITNESS_ROOT}/sce-build/src" AND EXISTS "${_SCE_WITNESS_ROOT}/Cargo.lock")
    # Configure time, because configure is already a consumer: the forge
    # conformance harnesses call the generator from `execute_process` here,
    # long before the first build rule runs.
    #
    # Whatever named the binary: this search, the cache, or an includer that
    # set SCE_CODEGEN itself. The generator's plan module includes this file
    # whatever its includer set (`SCECodegenPlan.cmake`), so a binary named
    # from outside is held to the checkout as one found here is; a configure
    # that includes the file twice asks once for each binary it names.
    get_property(_sce_witnessed GLOBAL PROPERTY _SCE_CODEGEN_WITNESSED)
    if(NOT "${_sce_witnessed}" STREQUAL "${SCE_CODEGEN}")
        execute_process(
            COMMAND "${SCE_CODEGEN}" verify-generator --root "${_SCE_WITNESS_ROOT}"
            RESULT_VARIABLE _sce_witness_rc
            ERROR_VARIABLE _sce_witness_err
        )
        if(NOT _sce_witness_rc EQUAL 0)
            message(FATAL_ERROR "SCE: ${_sce_witness_err}")
        endif()
        # Said out loud on success, unlike the tool itself. A check whose only
        # observable behaviour is a refusal cannot be distinguished from one
        # that is not running — which is how a gate ends up believed on a
        # machine where it silently never fired.
        message(STATUS "SCE: code generator matches the sources in ${_SCE_WITNESS_ROOT}")
        set_property(GLOBAL PROPERTY _SCE_CODEGEN_WITNESSED "${SCE_CODEGEN}")
    endif()

    # And again at build time, which is not redundant: editing a `.rs` file
    # does not re-run configure, so without this the whole check would be
    # blind to exactly the sequence that produces the failure — edit the
    # generator, then build the C++ without rebuilding it.
    #
    # Nothing is ordered behind this target, and it does not need to be.
    # A refusal fails the build, and every generation rule already lists
    # the binary in DEPENDS — so once the generator is rebuilt, everything
    # it produced is regenerated. What a stale run leaves in the build
    # directory cannot survive into a build that succeeds.
    if(NOT TARGET sce_codegen_source_witness)
        add_custom_target(sce_codegen_source_witness ALL
            COMMAND "${SCE_CODEGEN}" verify-generator --root "${_SCE_WITNESS_ROOT}"
            COMMENT "Checking sce-codegen against the sources it was built from"
            VERBATIM
        )
    endif()
endif()
