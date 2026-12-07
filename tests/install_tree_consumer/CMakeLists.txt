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
# `seam` probe is a C project's: `sce_add_forge` generates the C11 header of
# the seam tests/seam_consumer/documents/dispenser.scxml with its named bound
# moved (LIMITS), and the program in tests/seam_consumer/c11 implements the
# body and the world and calls the body through it. The crate beside that
# program calls the same seam from a statechart through the Cargo entry.

# 3.20 because sce_add_state_machine() refuses an older CMake (its rules
# carry a DEPFILE; see the top CMakeLists.txt of SCE).
cmake_minimum_required(VERSION 3.20)
project(sce_install_tree_consumer CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT DEFINED SCE_PROBE_TIER)
    message(FATAL_ERROR
        "run.sh must pass -DSCE_PROBE_TIER=base|scripting|runtime|generated|forge|seam")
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
    find_package(SCE REQUIRED COMPONENTS base)
    _sce_probe_generates_with_the_install()
    set(_sce_probe_seam "${CMAKE_CURRENT_SOURCE_DIR}/../seam_consumer")
    add_executable(probe_seam
        "${_sce_probe_seam}/c11/main.c"
        "${_sce_probe_seam}/c11/cup_dispenser.c")
    target_include_directories(probe_seam PRIVATE "${_sce_probe_seam}/c11")
    # The seam's text is named by its bound, label_max, and this deployment
    # gives it 16 where the document writes 8: main.c asserts the size.
    sce_add_forge(
        TARGET probe_seam
        DOCUMENTS "${_sce_probe_seam}/documents/dispenser.scxml"
        LANGUAGE c11
        LIMITS label_max=16
    )
    # The header of a seam that holds no byte string includes nothing of
    # SCE's (its `Runtime: none`), so the probe links no tier.
    _sce_probe_warnings_are_errors(probe_seam)
else()
    message(FATAL_ERROR "Unknown SCE_PROBE_TIER: ${SCE_PROBE_TIER}")
endif()
