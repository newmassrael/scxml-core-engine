# Standalone consumer project — invoked by run.sh after SCE is installed to
# a temporary prefix. NOT added to the parent tree via add_subdirectory; it
# deliberately drives the install-tree find_package(SCE) codepath so the
# probes exercise the Config.cmake scripts end to end.
#
# The `generated` probe is the one a user of the code generator is: it
# generates a statechart with the installed SCECodegen.cmake and sce-codegen,
# links the tier the documentation names for it and nothing else, and builds
# and runs the result at C++17 with warnings as errors. The `forge` probe does
# the same for forge documents: `sce_add_forge` generates a standard algorithm
# with the algorithm it imports (WITH_IMPORTS), and the program calls it. The
# `seam` probe is a C project's: it finds the C runtimes alone
# (COMPONENTS seam_runtime_c), `sce_add_forge` generates the C11 headers of
# the seams tests/seam_consumer/documents/dispenser.scxml and receipt.scxml with
# their named bounds moved (LIMITS), and the program in tests/seam_consumer/c11
# implements the bodies and the worlds and calls the bodies through them. The
# receipt holds a byte string, so its header includes the C forge runtime's
# `sce/c/forge/bytes.h`, which reaches the program only through the target
# sce_add_forge links. The crate beside that program calls the dispenser from a
# statechart through the Cargo entry. The `mixed` probe is a C++ target that
# links the C++ tier and the C forge runtime and includes headers of both, the
# C runtime's `sce/c/forge/*.h` beside the C++ runtime's `sce/forge/*.h`.

# 3.20 because sce_add_state_machine() refuses an older CMake (its rules
# carry a DEPFILE; see the top CMakeLists.txt of SCE).
cmake_minimum_required(VERSION 3.20)
project(sce_install_tree_consumer CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT DEFINED SCE_PROBE_TIER)
    message(FATAL_ERROR
        "run.sh must pass -DSCE_PROBE_TIER=base|scripting|runtime|generated|forge|seam|mixed")
endif()

# The installed package must be the one generating, or a generating probe would
# prove nothing about an install: SCEConfig.cmake resolves sce-codegen from the
# prefix's bin/ and the templates from its share/. A generator found on PATH or
# in a source tree would pair another tree's templates with this install's
# headers.
function(_sce_probe_generates_with_the_install)
    if(NOT SCE_PROBE_PREFIX)
        message(FATAL_ERROR "run.sh must pass -DSCE_PROBE_PREFIX=<the scratch install prefix>")
    endif()
    set(_sce_probe_prefix "${SCE_PROBE_PREFIX}")
    set(_sce_probe_installed_codegen FALSE)
    set(_sce_probe_installed_templates FALSE)
    if(SCE_CODEGEN)
        cmake_path(IS_PREFIX _sce_probe_prefix "${SCE_CODEGEN}" NORMALIZE
            _sce_probe_installed_codegen)
    endif()
    if(SCE_TEMPLATE_DIR)
        cmake_path(IS_PREFIX _sce_probe_prefix "${SCE_TEMPLATE_DIR}" NORMALIZE
            _sce_probe_installed_templates)
    endif()
    if(NOT _sce_probe_installed_codegen OR NOT _sce_probe_installed_templates)
        message(FATAL_ERROR
            "the ${SCE_PROBE_TIER} probe must run the sce-codegen and the templates "
            "installed under ${SCE_PROBE_PREFIX}; SCE resolved the generator "
            "'${SCE_CODEGEN}' and the templates '${SCE_TEMPLATE_DIR}'")
    endif()
endfunction()

# Warnings are errors in a generating probe: generated code a consumer compiles
# is held to the consumer's flags.
function(_sce_probe_warnings_are_errors TARGET)
    if(MSVC)
        target_compile_options(${TARGET} PRIVATE /W4 /WX)
    else()
        target_compile_options(${TARGET} PRIVATE -Wall -Wextra -pedantic -Werror)
    endif()
endfunction()

if(SCE_PROBE_TIER STREQUAL "base")
    find_package(SCE REQUIRED COMPONENTS base)
    add_executable(probe_base probe_base.cpp)
    target_link_libraries(probe_base PRIVATE SCE::sce_base)
elseif(SCE_PROBE_TIER STREQUAL "scripting")
    find_package(SCE REQUIRED COMPONENTS scripting)
    add_executable(probe_scripting probe_scripting.cpp)
    target_link_libraries(probe_scripting PRIVATE SCE::sce_scripting)
elseif(SCE_PROBE_TIER STREQUAL "runtime")
    find_package(SCE REQUIRED COMPONENTS runtime)
    add_executable(probe_runtime probe_runtime.cpp)
    target_link_libraries(probe_runtime PRIVATE SCE::sce_runtime)
elseif(SCE_PROBE_TIER STREQUAL "generated")
    find_package(SCE REQUIRED COMPONENTS base)
    _sce_probe_generates_with_the_install()
    add_executable(probe_generated probe_generated.cpp)
    sce_add_state_machine(
        TARGET probe_generated
        SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/probe_generated.scxml
    )
    # What SCECodegen.cmake tells a consumer to link for a machine that needs
    # no script engine. The Forge runtime the generated header includes comes
    # with it, through SCE::sce_core.
    target_link_libraries(probe_generated PRIVATE SCE::sce_base)
    _sce_probe_warnings_are_errors(probe_generated)
elseif(SCE_PROBE_TIER STREQUAL "forge")
    find_package(SCE REQUIRED COMPONENTS base)
    _sce_probe_generates_with_the_install()
    add_executable(probe_forge probe_forge.cpp)
    # days_in_month imports is_leap_year beside it in the library: one run
    # generates both, and the plan names both headers.
    sce_add_forge(
        TARGET probe_forge
        DOCUMENTS sce:std/time/days_in_month.scxml
        LANGUAGE cpp
        WITH_IMPORTS
    )
    # The checked results the headers include come with the tier, through
    # SCE::sce_core, as for a statechart.
    target_link_libraries(probe_forge PRIVATE SCE::sce_base)
    _sce_probe_warnings_are_errors(probe_forge)
elseif(SCE_PROBE_TIER STREQUAL "seam")
    # A C project, as a deployment of a seam in C11 is: the header the
    # generator writes is C11 and holds no C++.
    enable_language(C)
    set(CMAKE_C_STANDARD 11)
    set(CMAKE_C_STANDARD_REQUIRED ON)
    set(CMAKE_C_EXTENSIONS OFF)
    # The C runtimes and no C++ tier: a C project needs none of SCE's C++.
    find_package(SCE REQUIRED COMPONENTS seam_runtime_c)
    _sce_probe_generates_with_the_install()
    set(_sce_probe_seam "${CMAKE_CURRENT_SOURCE_DIR}/../seam_consumer")
    add_executable(probe_seam
        "${_sce_probe_seam}/c11/main.c"
        "${_sce_probe_seam}/c11/cup_dispenser.c"
        "${_sce_probe_seam}/c11/receipt_printer.c")
    target_include_directories(probe_seam PRIVATE "${_sce_probe_seam}/c11")
    # The dispenser's text is named by its bound, label_max, and the receipt's
    # byte string by code_max; this deployment gives them 16 and 12 where the
    # documents write 8: main.c asserts the sizes. Each generation is given
    # both, and a name its document does not carry moves nothing there.
    # sce_add_forge links the C forge and seam runtimes for c11, and the
    # receipt's header includes `sce/c/forge/bytes.h` from the first: the probe
    # names no target of SCE's itself.
    sce_add_forge(
        TARGET probe_seam
        DOCUMENTS
            "${_sce_probe_seam}/documents/dispenser.scxml"
            "${_sce_probe_seam}/documents/receipt.scxml"
        LANGUAGE c11
        LIMITS label_max=16 code_max=12
    )
    _sce_probe_warnings_are_errors(probe_seam)
elseif(SCE_PROBE_TIER STREQUAL "mixed")
    # One C++ target that links the C++ tier, which carries the C++ forge
    # runtime, and the C forge runtime, and includes headers of both: the C
    # runtime's are `sce/c/forge/*.h`, apart from the C++ runtime's
    # `sce/forge/*.h` (docs/adr/0111, order step 4), so neither include path
    # hides the other's headers. The C forge runtime states its C standard as a
    # compile feature, so the project enables C.
    enable_language(C)
    find_package(SCE REQUIRED COMPONENTS base forge_runtime_c)
    add_executable(probe_mixed probe_mixed.cpp)
    target_link_libraries(probe_mixed PRIVATE SCE::sce_base SCE::forge_runtime_c)
    _sce_probe_warnings_are_errors(probe_mixed)
else()
    message(FATAL_ERROR "Unknown SCE_PROBE_TIER: ${SCE_PROBE_TIER}")
endif()
