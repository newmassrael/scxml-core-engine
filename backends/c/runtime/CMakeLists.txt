# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# backends/c/runtime — C11 backend 4-tier layout (RFC §5.J.1, downstream MCU
# consumer; ARCHITECTURE.md §"C11 Backend Layering").
#
# Mirrors the cpp 4-tier shape (sce_core / sce_base / sce_scripting /
# sce_runtime) adapted to the C11 backend reality: a generated machine carries
# its tables and its behaviour, and every machine of a program runs on the one
# engine `sce_c_engine` (docs/adr/0224), which the header tier links; the
# "tier 4" slot holds platform-specific impls (POSIX / RTOS / lwIP).
#
# Layer mapping:
#
#   sce_c_runtime         — INTERFACE, header-only contracts (clock,
#                           dom, http_client, lua bindings). The
#                           single-source-of-truth for the C11 backend's
#                           public API surface; no .c sources of its
#                           own, and no external link beside the engine
#                           — bare-metal consumers can link only this
#                           tier and supply their own platform impl.
#
#   sce_c_engine          — STATIC, freestanding: Appendix D's
#                           procedures, one copy for every machine
#                           (docs/adr/0224). Linked by sce_c_runtime.
#
#   sce_c_base            — STATIC, freestanding-C helpers (DOM parser).
#                           No POSIX, no Lua. Linkable on bare-metal
#                           with only `libc` (string/stdio/stdlib).
#
#   sce_c_scripting       — STATIC, optional. Lua-bound bridges over
#                           sce_c_base + the platform impl. Gated by
#                           SCE_ENABLE_LUA (the same flag that controls
#                           the cpp `sce_scripting` tier).
#
#   sce_c_runtime_posix   — STATIC, optional. POSIX reference impl of
#                           `clock.h` and `http_client.h`. Default ON
#                           for host-compatible builds; opt out by
#                           setting SCE_C_RUNTIME_POSIX=OFF for bare-
#                           metal consumers that supply their own
#                           platform impl (e.g. an lwIP-based
#                           `sce_link_runtime_lwip`).

# ── What a generated machine requires, and which tier implements it ──
#
# A generated C11 machine states what it needs linked beside it that the
# header-only tier does not provide (`sce-codegen --plan --plan-requires`,
# read into `<PREFIX>_REQUIRES` by cmake/SCECodegenPlan.cmake), and includes
# the interface of each exactly when it states it:
#
#   lua   the Lua 5.4 engine its data model is evaluated in (`lua.h`)
#   dom   the Lua binding of the XML DOM (`sce/lua_dom_binding.h`)
#   http  the BasicHTTP client (`sce/http_client.h`)
#   clock the link-time clock a scheduling machine reads by default
#         (`sce/clock.h`'s `_sce_clock_now_ms`)
#   log   where a machine's `<log>` and the runtime's diagnostics go
#         (`sce/log.h`'s `_sce_log_write` and `_sce_log_real`,
#         docs/adr/0110 D2)
#   real  a real number as text and text as a real, which a machine's core
#         hands whole to `sce/real_text.h`'s `_sce_real_text` and
#         `_sce_real_read` (docs/adr/0110 D1, D2)
#   ownership
#         where a violation of a sample's borrow contract goes, which a
#         machine that takes a sample (`<sce:on-sample>`) reports to
#         (`sce/sample.h`'s `_sce_ownership_trap`, docs/adr/0110 D2)
#
# SCE_C_RUNTIME_REQUIREMENTS is every requirement the generator can state
# (`RuntimeRequirement` in sce-build/crates/emit/src/generator.rs;
# `a_c11_machine_includes_what_it_states_it_requires` holds the two to each
# other), set whatever this configuration builds. Each tier below registers
# the requirement it implements where it is built
# (`SCE_C_RUNTIME_REQUIREMENT_<requirement>`), so a requirement whose tier
# this configuration does not build has no library, and a build knows which
# machines it cannot link here from the machines rather than from a list of
# them. `sce_c_runtime_libraries` reads the two, and `sce_c_link_runtime`
# links a target with what the generated machines it compiles require.
set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENTS lua dom http clock log real ownership)

# ── What a program's own code requires, which no machine states ──
#
# A program's hand-written code can need a service of the runtime that no
# generated machine calls, and so that the generator never states:
#
#   directory  making a directory (`sce/directory.h`'s `sce_directory_make`),
#              which the runner program of a generated test suite asks of its
#              platform for its log directory (docs/SCE_TTCN3_LANE.md §4): a
#              unit that includes the suite and never calls its `main` does
#              not reference it, so it is the program's, not the suite's
#
# SCE_C_RUNTIME_PROGRAM_REQUIREMENTS is every such requirement. A program
# states one by `sce_c_link_runtime(<target> REQUIRES <requirement>)`, and it
# is registered and linked as a machine's is
# (`SCE_C_RUNTIME_REQUIREMENT_<requirement>`).
# It shares no name with SCE_C_RUNTIME_REQUIREMENTS: what a machine states is
# the generator's, and a name in both would be a second account of it.
set_property(GLOBAL PROPERTY SCE_C_RUNTIME_PROGRAM_REQUIREMENTS directory)

# sce_c_runtime_libraries(<LIBRARIES_VAR> <UNMET_VAR> <requirement>...)
#
#   The libraries of this runtime that implement the requirements a generated
#   machine states or a program's own code needs, in LIBRARIES_VAR, each once,
#   and in UNMET_VAR each requirement whose tier this configuration does not
#   build: a program that needs one cannot be linked here. A requirement no
#   tier of this runtime implements is refused rather than linked with
#   nothing: the generator, or a program, states one this runtime was never
#   taught.
function(sce_c_runtime_libraries LIBRARIES_VAR UNMET_VAR)
    get_property(_STATED GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENTS)
    get_property(_PROGRAM GLOBAL PROPERTY SCE_C_RUNTIME_PROGRAM_REQUIREMENTS)
    set(_KNOWN ${_STATED} ${_PROGRAM})
    set(_LIBRARIES "")
    set(_UNMET "")
    foreach(_REQUIREMENT IN LISTS ARGN)
        if(NOT "${_REQUIREMENT}" IN_LIST _KNOWN)
            message(FATAL_ERROR
                "A C11 program requires `${_REQUIREMENT}`, which no tier of "
                "backends/c/runtime implements (it knows: ${_KNOWN}). Name the library "
                "that implements it in SCE_C_RUNTIME_REQUIREMENTS (a generated machine "
                "states it) or SCE_C_RUNTIME_PROGRAM_REQUIREMENTS (only a program's own "
                "code needs it) and register it where that library is built.")
        endif()
        get_property(_LIBRARY GLOBAL PROPERTY "SCE_C_RUNTIME_REQUIREMENT_${_REQUIREMENT}")
        if("${_LIBRARY}" STREQUAL "")
            list(APPEND _UNMET "${_REQUIREMENT}")
        else()
            list(APPEND _LIBRARIES ${_LIBRARY})
        endif()
    endforeach()
    if(_LIBRARIES)
        list(REMOVE_DUPLICATES _LIBRARIES)
    endif()
    set(${LIBRARIES_VAR} "${_LIBRARIES}" PARENT_SCOPE)
    set(${UNMET_VAR} "${_UNMET}" PARENT_SCOPE)
endfunction()

# sce_c_link_runtime(<target> [REQUIRES <requirement>...] [PROVIDES <requirement>...]
#                    [EXCLUDES <requirement>...])
#
#   Link <target>, a program that compiles generated C11 machines, with the
#   header tier and with the library of this runtime that implements each
#   requirement those machines state: no target names `lua54`,
#   `sce_c_scripting` or `sce_c_runtime_posix` for a machine it compiles, so
#   which machines need which library is the generator's answer and never a
#   list kept beside them.
#
#   The machines are read from the target's own sources. A file a plan
#   declared carries what its generation requires (`SCE_GENERATED_REQUIRES:<path>`,
#   cmake/SCECodegenPlan.cmake), named by its path or by the generator
#   expression `$<TARGET_PROPERTY:<holder>,<property>>` a deferred route hands
#   its caller, which is read from the holder here. Because a deferred route
#   declares its generations when the directory ends, the link is made then
#   too, after them.
#
#   REQUIRES  What the target's own hand-written code needs of the runtime
#             beside its machines (a runner that times itself requires `clock`,
#             the runner program of a generated suite `directory`).
#   PROVIDES  What the target implements itself, and so does not link from
#             the runtime: a test that is the platform for its machine (its
#             own BasicHTTP client, a manual clock) and whose link is the proof
#             that the machine reaches no other.
#   EXCLUDES  What the target's machines must not require: a program whose
#             point is that its machine needs no script engine refuses the
#             configure the day the generator states one, rather than linking
#             it and passing.
#
#   A requirement this configuration does not build is refused: the target
#   exists, and could not be linked. A caller that would rather leave such a
#   program out asks `sce_c_runtime_libraries` before it creates it.
function(sce_c_link_runtime TARGET)
    cmake_parse_arguments(PARSE_ARGV 1 _LINK "" "" "REQUIRES;PROVIDES;EXCLUDES")
    if(_LINK_UNPARSED_ARGUMENTS)
        message(FATAL_ERROR
            "sce_c_link_runtime(${TARGET}): unexpected argument(s): "
            "${_LINK_UNPARSED_ARGUMENTS}")
    endif()
    if(NOT TARGET "${TARGET}")
        message(FATAL_ERROR "sce_c_link_runtime(${TARGET}): no such target")
    endif()
    get_property(_ID GLOBAL PROPERTY _SCE_C_LINK_RUNTIME_COUNT)
    if("${_ID}" STREQUAL "")
        set(_ID 0)
    endif()
    math(EXPR _ID "${_ID} + 1")
    set_property(GLOBAL PROPERTY _SCE_C_LINK_RUNTIME_COUNT "${_ID}")
    set_property(GLOBAL PROPERTY "_SCE_C_LINK_RUNTIME_${_ID}_TARGET" "${TARGET}")
    foreach(_KEPT REQUIRES PROVIDES EXCLUDES)
        set_property(GLOBAL PROPERTY "_SCE_C_LINK_RUNTIME_${_ID}_${_KEPT}" "${_LINK_${_KEPT}}")
    endforeach()
    # The id is spelled into the deferred call now: a deferred call's
    # arguments are otherwise read when it runs.
    cmake_language(EVAL CODE "cmake_language(DEFER CALL _sce_c_link_runtime_now ${_ID})")
endfunction()

# _sce_c_link_runtime_now(<id>)
#
#   The link `sce_c_link_runtime` deferred: every requirement of every
#   generated file the target compiles, and the target's own REQUIRES, less
#   its PROVIDES, each linked with the library that implements it.
function(_sce_c_link_runtime_now ID)
    get_property(_TARGET GLOBAL PROPERTY "_SCE_C_LINK_RUNTIME_${ID}_TARGET")
    foreach(_KEPT REQUIRES PROVIDES EXCLUDES)
        get_property(_${_KEPT} GLOBAL PROPERTY "_SCE_C_LINK_RUNTIME_${ID}_${_KEPT}")
    endforeach()
    get_property(_SOURCES TARGET "${_TARGET}" PROPERTY SOURCES)
    set(_NEEDED ${_REQUIRES})
    foreach(_ENTRY IN LISTS _SOURCES)
        if("${_ENTRY}" MATCHES "^\\$<TARGET_PROPERTY:([^,>]+),([^>]+)>$")
            get_property(_FILES TARGET "${CMAKE_MATCH_1}" PROPERTY "${CMAKE_MATCH_2}")
        else()
            set(_FILES "${_ENTRY}")
        endif()
        foreach(_FILE IN LISTS _FILES)
            get_property(_FILE_NEEDS GLOBAL PROPERTY "SCE_GENERATED_REQUIRES:${_FILE}")
            list(APPEND _NEEDED ${_FILE_NEEDS})
        endforeach()
    endforeach()
    if(_NEEDED)
        list(REMOVE_DUPLICATES _NEEDED)
    endif()
    foreach(_BARRED IN LISTS _EXCLUDES)
        if("${_BARRED}" IN_LIST _NEEDED)
            message(FATAL_ERROR
                "${_TARGET} compiles a generated machine that requires `${_BARRED}`, "
                "which the target excludes: the machine it holds to needing none now "
                "needs one")
        endif()
    endforeach()
    foreach(_OWN IN LISTS _PROVIDES)
        list(REMOVE_ITEM _NEEDED "${_OWN}")
    endforeach()
    sce_c_runtime_libraries(_LIBRARIES _UNMET ${_NEEDED})
    if(NOT "${_UNMET}" STREQUAL "")
        message(FATAL_ERROR
            "${_TARGET} compiles generated machines that require ${_UNMET}, which this "
            "configuration does not build: create the target only where the tier that "
            "implements it is built")
    endif()
    target_link_libraries(${_TARGET} PRIVATE sce_c_runtime ${_LIBRARIES})
endfunction()

# ── Tier 1: sce_c_runtime (INTERFACE — public headers) ──────────
# Installed with the C forge runtime, whose headers include these, under a root
# of its own (${SCE_C_INCLUDE_INSTALL_DIR}/runtime, include/sce-c/runtime) and
# exported in SCE_ForgeRuntimeCTargets as SCE::sce_c_runtime, the alias below.
add_library(sce_c_runtime INTERFACE)
add_library(SCE::sce_c_runtime ALIAS sce_c_runtime)
target_include_directories(sce_c_runtime
    INTERFACE
        $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
        $<INSTALL_INTERFACE:${SCE_C_INCLUDE_INSTALL_DIR}/runtime>
)

# ── The engine: sce_c_engine (STATIC — the one engine of every machine) ──
# docs/adr/0224: Appendix D's procedures, compiled once for a program however
# many machines it holds, over the tables each machine's file carries
# (`sce/engine/tables.h`, `sce/engine/engine.h`), the main event loop they
# run under (`sce/engine/loop.h`), the one body every cold text of a
# machine is read through (`sce/engine/texts.h`), and the one walk that finds
# how deep a delivery's text nests (`sce/engine/payload_depth.h`). Freestanding and
# allocation-free (docs/adr/0110, D1), so it is no requirement a machine states
# but part of the tier every machine is compiled against: `sce_c_runtime`
# links it, and so does every target `sce_c_link_runtime` links.
#
# One unit for each feature a document may use (the general walk, the row
# walk, the <history> and the <parallel> procedures, isInFinalState, the
# polling of delayed sends, the depth of an event's typed data), each reached
# only through the tables, the door or the reader of data that names it, so an archive's member a program names nothing of is not
# linked, and a linked member holds nothing its program does not reach
# (docs/adr/0224, the amendment of 2026-12-14), whether or not the consumer's
# `--gc-sections` collects what `-ffunction-sections` separates. Its headers are the
# header tier's own, so it names that directory itself rather than linking the
# tier that links it.
add_library(sce_c_engine STATIC
    engine/microstep.c
    engine/main_loop.c
    engine/tick.c
    engine/texts.c
    engine/general_walk.c
    engine/row_walk.c
    engine/history.c
    engine/parallel.c
    engine/final_state.c
    engine/payload_depth.c
)
add_library(SCE::sce_c_engine ALIAS sce_c_engine)
target_include_directories(sce_c_engine
    PUBLIC
        $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
        $<INSTALL_INTERFACE:${SCE_C_INCLUDE_INSTALL_DIR}/runtime>
)
set_target_properties(sce_c_engine PROPERTIES
    C_STANDARD 11
    C_STANDARD_REQUIRED ON
    C_EXTENSIONS OFF
    POSITION_INDEPENDENT_CODE ON
)
if(CMAKE_C_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(sce_c_engine PRIVATE
        -ffunction-sections -fdata-sections
        -Wall -Wextra -Wpedantic -Wconversion -Wsign-conversion)
endif()
target_link_libraries(sce_c_runtime INTERFACE sce_c_engine)

# ── The C seam runtime: sce_seam_runtime_c (INTERFACE — the standard seams) ──
# The C11 headers of the standard seams the runtime's proved bodies implement,
# generated into seams/generated (tools/codegen/trees/runtime-c.toml): the clock
# `sce:std/clock/monotonic_clock`, the transmitting and the lending sides of a
# link and the enumerations and records they import. Their root is this
# directory, so a header is named `seams/generated/<seam>.h`, as the C forge
# runtime's pump of a batching link names `link_lend.h` (`sce/c/forge/link_batch.h`).
# A seam of a byte string includes the C forge runtime's `sce/c/forge/bytes.h`,
# so the target links that runtime. The bodies beside the directory are not
# part of it: a deployment links the body of a seam it runs.
#
# Installed under a root of its own (${SCE_C_INCLUDE_INSTALL_DIR}/seam-runtime,
# include/sce-c/seam-runtime) and exported in SCE_SeamRuntimeCTargets as
# SCE::seam_runtime_c, the alias below (docs/adr/0111, the amendments of
# 2026-12-07). sce_forge_runtime_c is defined by backends/c/forge-runtime, which
# the top-level CMakeLists.txt adds after this directory; a link names a target
# that the build resolves when it is generated.
add_library(sce_seam_runtime_c INTERFACE)
add_library(SCE::seam_runtime_c ALIAS sce_seam_runtime_c)
set_target_properties(sce_seam_runtime_c PROPERTIES EXPORT_NAME seam_runtime_c)
target_include_directories(sce_seam_runtime_c
    INTERFACE
        $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}>
        $<INSTALL_INTERFACE:${SCE_C_INCLUDE_INSTALL_DIR}/seam-runtime>
)
target_link_libraries(sce_seam_runtime_c INTERFACE sce_forge_runtime_c)

# ── Tier 2: sce_c_base (STATIC — freestanding helpers) ──────────
# ⚠ The typed `_event.data` lift is NOT here. `sce/event_payload.h` is
# header-only on purpose: it is part of a machine's freestanding core
# (docs/adr/0110, D1). Two things it does not do itself: reading a real number
# out of text, which it hands to the seam the text unit below defines, and
# finding how deep a delivery's text nests, which it asks of the engine above
# (`sce/engine/payload_depth.h`).
add_library(sce_c_base STATIC base/dom.c)
target_link_libraries(sce_c_base PUBLIC sce_c_runtime)
set_target_properties(sce_c_base PROPERTIES
    C_STANDARD 11
    C_STANDARD_REQUIRED ON
    C_EXTENSIONS OFF
)

# ── The text unit: sce_c_text (STATIC — hosted, outside every core) ──
# docs/adr/0110, D2: what a machine's core hands a real number to, defined with
# the hosted C library (the spelling every engine writes, `strtod`). Built on
# every configuration, since it needs nothing but the C library: a machine that
# states `real` links it, and a bare-metal deployment that links no C library
# defines the two seams of `sce/real_text.h` itself.
add_library(sce_c_text STATIC text/real_text.c)
target_link_libraries(sce_c_text PUBLIC sce_c_runtime)
set_target_properties(sce_c_text PROPERTIES
    C_STANDARD 11
    C_STANDARD_REQUIRED ON
    C_EXTENSIONS OFF
)
set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_real sce_c_text)

# ── Tier 3: sce_c_scripting (STATIC, optional — Lua bridges) ────
# SCE_ENABLE_LUA mirrors the same option used by the cpp `sce_scripting`
# tier (see ARCHITECTURE.md). When OFF, `lua` and `dom` have no library here,
# and a consumer leaves out every machine that states either
# (`sce_c_runtime_libraries` above names them unmet).
if(SCE_ENABLE_LUA)
    add_library(sce_c_scripting STATIC
        scripting/lua_dom_binding.c
    )
    target_link_libraries(sce_c_scripting PUBLIC sce_c_runtime sce_c_base lua54)
    set_target_properties(sce_c_scripting PROPERTIES
        C_STANDARD 11
        C_STANDARD_REQUIRED ON
        C_EXTENSIONS OFF
    )
    # A machine that embeds the Lua engine links it, and one that can hand its
    # data model an XML document links the binding (which links the engine
    # and the freestanding parser in turn).
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_lua lua54)
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_dom sce_c_scripting)
endif()

# ── Tier 4: sce_c_runtime_posix (STATIC, optional — platform impl) ──
# Default ON: the SCE-shipped POSIX reference implementation of
# `clock.h` (§scxml-6.2 delayed-send clock), `http_client.h`
# (§scxml-C-2 BasicHTTP fixtures), `log.h` (the log seams, each line to
# `stderr`, docs/adr/0110 D2), the ownership seam of `sample.h` (the
# violation to `stderr`, then `abort`, docs/adr/0110 D2) and `directory.h`
# (the log directory the runner program of a generated test suite makes,
# docs/SCE_TTCN3_LANE.md §4).
# Bare-metal consumers opt out and supply their own `sce_c_runtime_<target>`
# providing the same symbols. No generated machine states `directory.h`: the
# runner program, which is hand-written, requires it of `sce_c_link_runtime`.
option(SCE_C_RUNTIME_POSIX "Build the POSIX reference impl for backends/c/runtime" ON)
if(SCE_C_RUNTIME_POSIX)
    add_library(sce_c_runtime_posix STATIC
        posix/clock.c
        posix/directory.c
        posix/http_client.c
        posix/log.c
        posix/ownership.c
        seams/monotonic_clock.c
    )
    target_link_libraries(sce_c_runtime_posix PUBLIC sce_c_runtime)
    # The clock counts its milliseconds through the proved body of the seam
    # `sce:std/clock/monotonic_clock` (seams/monotonic_clock.c, docs/adr/0170,
    # the amendment of order step 4), whose state and generated header are
    # the runtime's own and no consumer's.
    target_include_directories(sce_c_runtime_posix PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/seams
    )
    set_target_properties(sce_c_runtime_posix PROPERTIES
        C_STANDARD 11
        C_STANDARD_REQUIRED ON
        C_EXTENSIONS OFF
    )
    # The POSIX implementations of the BasicHTTP client a machine that sends
    # over BasicHTTP links, of the clock a scheduling machine reads, of the log
    # a machine that logs writes, of the ownership seam a machine that takes a
    # sample reports to, and of the directory a suite's runner program makes. A
    # bare-metal consumer's platform tier registers its own.
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_http sce_c_runtime_posix)
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_clock sce_c_runtime_posix)
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_log sce_c_runtime_posix)
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_ownership sce_c_runtime_posix)
    set_property(GLOBAL PROPERTY SCE_C_RUNTIME_REQUIREMENT_directory sce_c_runtime_posix)
endif()
