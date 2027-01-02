# The same floor as the root, for the same reason: a cmake_minimum_required in a
# directory resets every policy introduced after its version to unset there, and
# the 135 DEPFILE commands written inline below need CMP0116 NEW (see the root
# CMakeLists.txt).
cmake_minimum_required(VERSION 3.20)

# The platform's thread library as CMake names it on every platform
# (Threads::Threads): `-pthread` or nothing on Linux, nothing on Windows, where
# a library named `pthread` does not exist to link.
find_package(Threads REQUIRED)

# GoogleTest setup - FetchContent approach
find_package(GTest QUIET)

if(NOT GTest_FOUND)
    message(STATUS "GTest not found on system, using FetchContent to download")

    include(FetchContent)
    FetchContent_Declare(
        googletest
        GIT_REPOSITORY https://github.com/google/googletest.git
        GIT_TAG v1.14.0
        GIT_SHALLOW TRUE
        GIT_PROGRESS TRUE
    )

    # GoogleTest options (reduce build time)
    set(gtest_force_shared_crt ON CACHE BOOL "" FORCE)
    set(BUILD_GMOCK ON CACHE BOOL "" FORCE)
    set(BUILD_GTEST ON CACHE BOOL "" FORCE)
    set(INSTALL_GTEST OFF CACHE BOOL "" FORCE)

    FetchContent_MakeAvailable(googletest)

    # GoogleTest: Disable warnings-as-errors for external library builds
    # This prevents GoogleTest internal warnings (e.g., char8_t conversion) from failing the build.
    # In the spelling of the command line that builds it: cl reads `-Wno-error` as a /W level
    # and stops, and its own way to take /WX back is /WX-.
    if(MSVC)
        set(_sce_gtest_warning_options /WX-)
    else()
        set(_sce_gtest_warning_options -Wno-error -Wno-character-conversion)
    endif()
    foreach(_sce_gtest_target gtest gtest_main gmock gmock_main)
        target_compile_options(${_sce_gtest_target} PRIVATE ${_sce_gtest_warning_options})
    endforeach()
    unset(_sce_gtest_warning_options)

    # Treat GoogleTest as system library for downstream consumers
    get_target_property(GTEST_INCLUDE_DIRS gtest INTERFACE_INCLUDE_DIRECTORIES)
    set_target_properties(gtest PROPERTIES INTERFACE_SYSTEM_INCLUDE_DIRECTORIES "${GTEST_INCLUDE_DIRS}")

    get_target_property(GTEST_MAIN_INCLUDE_DIRS gtest_main INTERFACE_INCLUDE_DIRECTORIES)
    set_target_properties(gtest_main PROPERTIES INTERFACE_SYSTEM_INCLUDE_DIRECTORIES "${GTEST_MAIN_INCLUDE_DIRS}")

    get_target_property(GMOCK_INCLUDE_DIRS gmock INTERFACE_INCLUDE_DIRECTORIES)
    set_target_properties(gmock PROPERTIES INTERFACE_SYSTEM_INCLUDE_DIRECTORIES "${GMOCK_INCLUDE_DIRS}")

    get_target_property(GMOCK_MAIN_INCLUDE_DIRS gmock_main INTERFACE_INCLUDE_DIRECTORIES)
    set_target_properties(gmock_main PROPERTIES INTERFACE_SYSTEM_INCLUDE_DIRECTORIES "${GMOCK_MAIN_INCLUDE_DIRS}")

    # Create alias (provides same interface as find_package). googletest
    # defines GTest::gtest, GTest::gtest_main, GTest::gmock and
    # GTest::gmock_main for itself; only the legacy FindGTest names below are
    # ours. Defining the others again is an error under CMP0107 (CMake 3.18).
    add_library(GTest::GTest ALIAS gtest)
    add_library(GTest::Main ALIAS gtest_main)
else()
    message(STATUS "Using system-installed GTest")
endif()

# ============================================================================
# C++17 ceiling for targets that advertise C++17
# ============================================================================
# `target_compile_features(<t> PRIVATE cxx_std_17)` states a MINIMUM. With
# the project's global `CMAKE_CXX_STANDARD 20` every such target actually
# compiles at `-std=c++20`, so the declaration is inert: a C++20-only
# construct in generated mesh output builds green in-tree and fails only
# in a downstream tree honouring the contract `sce_mesh_common` publishes
# (`cxx_std_17` PUBLIC, per SCE_MESH.md §10.4).
#
# This makes the declaration mean what it reads as: a target pinned here
# compiles its own sources at C++17, so its declaration is a fact about
# that target. Nothing requires a new target to be pinned, and pinning is
# not what holds the generated code to C++17. The `cpp-interface-standard`
# gate does that for every target at once: it compiles every generated C++
# header alone at C++17 and at C++20, whatever standard its target builds at.
function(sce_pin_cxx17 target_name)
    set_target_properties(${target_name} PROPERTIES
        CXX_STANDARD 17
        CXX_STANDARD_REQUIRED ON
        CXX_EXTENSIONS OFF)
endfunction()

# ============================================================================
# SCE test configuration: Disable std::cout usage
# ============================================================================
include(${CMAKE_SOURCE_DIR}/cmake/SCETestWarnings.cmake)
include(${CMAKE_SOURCE_DIR}/cmake/SCEForceInclude.cmake)

function(apply_sce_test_policies target_name)
    # Force include DisableStdOut.h, a C++ header, into the C++ sources of all
    # test targets, in the spelling of the compiler that builds them; a C source
    # a target compiles beside them is left a C translation unit
    # (cmake/SCEForceInclude.cmake)
    sce_force_include(${target_name} PRIVATE ${CMAKE_SOURCE_DIR}/sce/include/common/DisableStdOut.h)

    # Expose the tests/ root so any target may include shared test-only
    # headers (e.g. common/TestUtils.h, common/TestScriptEngine.h).
    target_include_directories(${target_name}
        PRIVATE
            ${CMAKE_SOURCE_DIR}/tests
    )

    # SCE test policy definitions
    target_compile_definitions(${target_name}
        PRIVATE
            SCE_TEST_TARGET=1  # For test target identification
    )

    # The warning classes every test program turns off, and why: one definition
    # the forge conformance harness reads too (cmake/SCETestWarnings.cmake).
    target_compile_options(${target_name} PRIVATE ${SCE_TEST_WARNING_OPTIONS})

    # WASM: the shape of every test program, in one place. A test program is a
    # Node command-line program: ctest runs it through the toolchain's
    # CMAKE_CROSSCOMPILING_EMULATOR, so it is linked for Node alone and with
    # NODERAWFS, under which a path means the same file to the program as to
    # the process around it and the working directory and the environment are
    # the host's, as a native program's are. The fixtures are named by host
    # paths the configure step bakes in; in Emscripten's in-memory file system
    # none of them could be opened. emcc keeps the LAST value of a repeated
    # `-s` setting and these options are appended where the policy is applied,
    # so a program states only what it adds, never another value of these.
    if(EMSCRIPTEN)
        if(SCE_WASM_THREADS)
            # A thread's stack is carved from the heap, which is 4 GB less 128 MB
            # and does not grow (WASM_INITIAL_MEMORY). Left unset, a thread's stack
            # is the main thread's -sSTACK_SIZE below, 32 MB, so the 128 threads the
            # engine inbox's contention test starts ask for 4 GB and the program
            # aborts in pthread_create. 8 MB is the stack a native thread has by
            # default, which is the stack every threaded test is written against;
            # the 32 MB is for the main thread's deep recursion and belongs to it.
            target_link_options(${target_name} PRIVATE
                -sPTHREAD_POOL_SIZE=4
                -sDEFAULT_PTHREAD_STACK_SIZE=8388608)
        endif()
        target_link_options(${target_name} PRIVATE
            -sEXIT_RUNTIME=1  # Exit immediately after main()
            -sENVIRONMENT=node
            -sNODERAWFS=1
            -sASYNCIFY
            -sASSERTIONS=2
            -sINITIAL_MEMORY=${WASM_INITIAL_MEMORY}  # Centrally managed in root CMakeLists.txt
            -sSTACK_SIZE=33554432
            -g1                             # Line number info only (allows full optimization)
            --profiling-funcs
        )
    endif()

    # Read at the end of this file: every program declared here has had this
    # policy applied, or is named there with the reason it is not a test.
    set_property(TARGET ${target_name} PROPERTY SCE_TEST_POLICIES_APPLIED TRUE)
endfunction()

# ============================================================================
# The emscripten tree without threads (SCE_WASM_THREADS OFF, build_wasm_web)
# ============================================================================
# The engine this tree links is the host-driven one
# (sce/include/common/ThreadSupport.h), the one the browser module runs in a
# page without cross-origin isolation and so without SharedArrayBuffer. It
# declares that module and the two programs that run the host-driven engine
# through the W3C fixtures under Node, the W3C runner and the interactive
# suite (`w3c-wasm` runs them in both trees); the engine's suites exercise the
# threaded engine,
# as natively, and are the threaded tree's.
if(EMSCRIPTEN AND NOT SCE_WASM_THREADS)
    sce_third_party_source_dir(quickjs _sce_quickjs_dir)
    add_executable(visualizer
        w3c/wasm_bindings.cpp
        w3c/InteractiveTestRunner.cpp
        ${CMAKE_SOURCE_DIR}/sce/src/runtime/StateSnapshot.cpp
    )

    target_include_directories(visualizer PRIVATE
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${_sce_quickjs_dir}
        ${CMAKE_CURRENT_SOURCE_DIR}/w3c
    )

    target_link_libraries(visualizer
        PRIVATE
            sce_runtime
            spdlog::spdlog
    )

    target_link_options(visualizer PRIVATE
        # Emscripten bindings
        --bind

        # Module configuration
        -sMODULARIZE=1
        -sEXPORT_NAME=createVisualizer

        # Memory configuration (browser-friendly, no file embedding)
        -sALLOW_MEMORY_GROWTH=0
        -sINITIAL_MEMORY=67108864  # 64MB initial (browser max ~2GB, grows as needed)

        # Exported functions and runtime methods
        "-sEXPORTED_FUNCTIONS=[_malloc,_free]"
        "-sEXPORTED_RUNTIME_METHODS=[cwrap,ccall,UTF8ToString,FS]"

        # File system (for fetch API)
        -sFORCE_FILESYSTEM=1

        # Environment (browser and Node.js)
        -sENVIRONMENT=web,node

        # Assertions for debugging
        -sASSERTIONS=1
    )

    # Auto-deploy WASM files to web/visualizer/ directory after build
    add_custom_command(TARGET visualizer POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
                ${CMAKE_CURRENT_BINARY_DIR}/visualizer.wasm
                ${CMAKE_SOURCE_DIR}/web/visualizer/visualizer.wasm
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
                ${CMAKE_CURRENT_BINARY_DIR}/visualizer.js
                ${CMAKE_SOURCE_DIR}/web/visualizer/visualizer.js
        COMMENT "Auto-deploying WASM files to web/visualizer/"
        VERBATIM
    )

    if(SCE_TEST_FAMILY_W3C)
        include(${CMAKE_CURRENT_SOURCE_DIR}/w3c/W3CPrograms.cmake)
    endif()
    return()
endif()

# The engine's own suites, here and in each block below that opens with the
# same guard (test family `engine`, cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_ENGINE)

# ============================================================================
# Performance Benchmarks (Optional)
# ============================================================================
# List of all test target names. A program that exists only under an option is
# appended inside that option's block, so this list never names a target the
# build can lack (`cmake_option_guard_scope`).
set(SCE_TEST_TARGETS
    sce_scxml_tests
    js_engine_tests
    state_machine_tests
    states_tests
    action_tests
    history_tests
    session_target_routing_tests
    scheduler_manual_mode_tests
    scheduler_session_order_tests
    ready_scxml_engine_tests
    core_parser_tests
    model_tests
    concurrency_tests
    txml_converter_tests
)

# ============================================================================
# 1. SCE SCXML Builtin Tests (currently working tests)
# ============================================================================
add_executable(sce_scxml_tests
    simple_scxml_test.cpp
    core/TypeRegistryTest.cpp
    core/InvokeHelperTest.cpp
    # docs/adr/0084 D2: an engine's inbox, with its allocator injected.
    core/EngineInboxTest.cpp
    # docs/adr/0084 D5: the bookkeeping of host-run invocations, apart from any
    # engine.
    core/HostInvokeLedgerTest.cpp
    # docs/adr/0115, D4 and D8: the trace port's recorder and the writer of the
    # run trace format, held to the Rust trace_port module's cases, apart from
    # any engine.
    core/TracePortTest.cpp
    # docs/SCE_TEST_PROFILE.md §12.2: the test profile's runtime, with
    # components written by hand, apart from any generated machine; the stop
    # and the failures a run may end by instead of its test case, and the clock
    # an adapter of a real link keeps (§12.4).
    test_runtime/TestCaseRunTest.cpp
    test_runtime/TestCaseEndTest.cpp
    test_runtime/StopTest.cpp
    test_runtime/RealClockTest.cpp
    # What a caller sees of a run beside its result: the recorder of what crosses
    # the system adapter (docs/adr/0102, section 3), and the sink of the test log
    # (docs/SCE_TEST_PROFILE.md §12.5).
    test_runtime/RecorderTest.cpp
    # The names of the classes of a failure of the test system, held to the
    # frames' schema it reads from SCE_PROJECT_ROOT.
    test_runtime/FailureTest.cpp
    # The length a template's length restriction holds a text to, in
    # characters (docs/SCE_TEST_PROFILE.md §11.4).
    test_runtime/TextLengthTest.cpp
    # The reader of a suite image (docs/adr/0242, D3), on images written by
    # hand.
    test_runtime/ImageTest.cpp
    # Its evaluator, on an image written by hand.
    test_runtime/ImageEvalTest.cpp
    # A component run from it, on the profile's run of a test case.
    test_runtime/ImageMachineTest.cpp
    # The suite, test cases and configurations read from it, and the records a
    # host names for its system ports.
    test_runtime/ImageBindingTest.cpp
    # The codec walker over a CBOR codec's program.
    test_runtime/ImageCborTest.cpp
    # The JSON Canonicalization Scheme (RFC 8785) the test log is written in
    # (docs/SCE_TEST_PROFILE.md §12.5).
    test_runtime/CanonicalJsonTest.cpp
    # The test log's value form and records (docs/SCE_TEST_PROFILE.md §12.5),
    # held to the schema it reads from SCE_PROJECT_ROOT.
    test_runtime/TestLogTest.cpp
    # The recorded input trace, its player and the readers of the canonical
    # form it holds (docs/SCE_TTCN3_LANE.md §10), held to the schema it reads
    # from SCE_PROJECT_ROOT; and the command line of a suite's runner program
    # (§4).
    test_runtime/TraceTest.cpp
    test_runtime/RunnerTest.cpp
    # The judgement of a module parameter's value by its declared type
    # (docs/adr/0247, D4).
    test_runtime/ModuleParametersTest.cpp
    # The exchange of a test manager and the program of a suite (docs/adr/0247):
    # what each side writes, what waits for the manager, and the runs, held to
    # the two schemas they read from SCE_PROJECT_ROOT.
    test_runtime/ManagedRequestTest.cpp
    test_runtime/ManagedOutletTest.cpp
    test_runtime/ManagedTest.cpp
    concurrency/TypeRegistryThreadSafetyTest.cpp
    common/EventDataHelperTest.cpp
    common/TestSummaryExitStatusTest.cpp
    common/UuidTest.cpp
    # The verdicts of the manual W3C fixtures, on runs written by hand
    w3c/ManualVerification.cpp
    w3c/ManualVerificationTest.cpp
    # Which fixtures are manual, read from their metadata by the runner's parser
    w3c/impl/TestMetadataParser.cpp
)

# The suite the manual verifiers are held to: ManualVerificationTest asks each
# fixture's metadata which are manual, rather than keeping a list of them.
target_compile_definitions(sce_scxml_tests
    PRIVATE
        SCE_W3C_RESOURCES_DIR="${CMAKE_SOURCE_DIR}/resources"
)

target_include_directories(sce_scxml_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
        ${CMAKE_SOURCE_DIR}/tests/w3c  # TestSummaryHelper.h reaches interfaces/
)

target_link_libraries(sce_scxml_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# The test log's wire schema, which TestLogTest reads its status and kinds from.
target_compile_definitions(sce_scxml_tests
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
)

# Apply SCE test policy (disable cout, etc.)
apply_sce_test_policies(sce_scxml_tests)

# CTest registration is handled below in optimized order

# ============================================================================
# 2. JavaScript Engine Tests (fully updated to SCE)
# ============================================================================
add_executable(js_engine_tests
    engine/SessionManagementTest.cpp
    engine/DataModelTest.cpp
    engine/EventSystemTest.cpp
    engine/IOProcessorsTest.cpp
    engine/JSEngineBasicTest.cpp
    engine/JSResultTypeConversionTest.cpp
    engine/ECMAScriptComplianceTest.cpp
    engine/AStringCrossesTheEngineWholeTest.cpp
    mocks/MockEventRaiser.cpp
)

target_include_directories(js_engine_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(js_engine_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Apply SCE test policy
apply_sce_test_policies(js_engine_tests)

# ============================================================================
# 2.5. ECMA-262 Semantics (the engine THIS build selected)
#
# Separate from js_engine_tests on purpose. Those name an engine
# (`JSEngine::instance()`), so they keep passing on a build that never runs
# it; this one goes through ScriptEngineProvider, so the answer changes with
# SCE_SCRIPT_ENGINE and a wrong selection cannot hide behind a green suite.
# The expectations are the shared table sce-build's Rust test reads.
# ============================================================================
add_executable(ecmascript_semantics_test
    engine/EcmaScriptSemanticsTest.cpp
)

target_include_directories(ecmascript_semantics_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(ecmascript_semantics_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Injected rather than resolved from the working directory, so the test reads
# the same table under ctest, CI and an IDE run.
target_compile_definitions(ecmascript_semantics_test
    PRIVATE
        SCE_ECMA262_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/ecma262_semantics.json"
        SCE_LUA_DIVERGENCES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/lua_engine_divergences.json"
)

apply_sce_test_policies(ecmascript_semantics_test)

add_test(NAME ECMAScriptSemantics COMMAND ecmascript_semantics_test)
endif() # SCE_TEST_FAMILY_ENGINE

# datamodel="sce-static" under the Interpreter and generated to C++ (test
# family `static_datamodel`, cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_STATIC_DATAMODEL)

# ============================================================================
# 2.6. datamodel="sce-static" under the Interpreter (SCE Accepted Subset §2.15)
#
# The Interpreter reads the document as written and refuses it (its script
# engine holds no types and checks no integer operation), and runs it once
# `sce-codegen lower` has replaced its expressions with ECMAScript that means
# what the typed document means. The scenarios every AOT backend replays are
# replayed against the lowered document. No generated code: the Interpreter
# is the unit under test.
# ============================================================================
add_executable(static_datamodel_interpreter_test
    integration/AStaticDatamodelRunsUnderTheInterpreterTest.cpp
)

target_include_directories(static_datamodel_interpreter_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(static_datamodel_interpreter_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(static_datamodel_interpreter_test
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
)

apply_sce_test_policies(static_datamodel_interpreter_test)

add_test(NAME static_datamodel_interpreter COMMAND static_datamodel_interpreter_test)

# The lowered document, run, and the lowered algorithm, held to the numerical
# conformance cases the six backends are held to (E11). Spawns `sce-codegen
# lower` and `lower-algorithm` via popen, so it is excluded on WASM for the
# reason cross_producer_diagnostic_id_test is.
if(NOT EMSCRIPTEN)
    add_executable(static_datamodel_lowered_test
        integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp
        integration/AnAlgorithmRunsLoweredUnderTheInterpreterTest.cpp
    )

    # `sce/src` for the event dispatcher a machine that `<send>`s is given: the
    # lowered documents the replay runs include ones that send to themselves.
    target_include_directories(static_datamodel_lowered_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/sce/src
            ${CMAKE_SOURCE_DIR}/tests
    )

    target_link_libraries(static_datamodel_lowered_test
        PRIVATE
            sce_runtime
            GTest::gtest_main
            pthread
    )

    target_compile_definitions(static_datamodel_lowered_test
        PRIVATE
            SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
    )

    apply_sce_test_policies(static_datamodel_lowered_test)

    add_test(NAME static_datamodel_lowered COMMAND static_datamodel_lowered_test)
    set_tests_properties(static_datamodel_lowered PROPERTIES
        ENVIRONMENT "SCE_CODEGEN_BIN=${SCE_CODEGEN}"
    )
endif()
endif() # SCE_TEST_FAMILY_STATIC_DATAMODEL

# ============================================================================
# 2.7. datamodel="sce-static" under generated C++ (SCE Accepted Subset §2.15)
#
# A variable is a member of the generated policy, every expression was lowered
# to C++ at build time, and no script engine is built. The scenarios every other
# engine replays are replayed against machines generated from the fixtures beside
# them, so the engines are held to one answer.
# ============================================================================

# sce_add_static_scenario_suite(TARGET <target> SCENARIOS <dir> FIXTURES <dir>
#                               [NOT_YET_LOWERED <machine>...])
#
# Every scenario under SCENARIOS replayed against the machine its `machine` names, one
# translation unit per machine (integration/static_scenarios/StaticScenarioMachineTest.cpp.in)
# with a test for each of its scenarios, and the machine generated into TARGET from
# FIXTURES/<machine>.scxml, or from the library for a `sce:std/<path>`.
#
# NOT_YET_LOWERED names the machines the generator refuses for C++ by name
# (`generate/unsupported-feature`, or a code that names what the C++ lane does not
# serve) until the step that lowers their construct on C++: their scenarios are replayed by the engines that lower them, and
# each is a machine this suite neither generates nor compiles. A name no scenario
# drives is refused, so the list cannot outlive the scenario; the step that lowers the
# construct takes its machine off it, which the sce-build test of the scenarios holds
# (`every_scenario_is_replayed_on_every_backend_that_lowers_its_machine`).
#
# Derived from the directory and not listed, so a scenario added there is replayed
# with no edit to this file or to a test, and no unit compiles more than one machine.
# The scenarios used to be replayed from one hand-written unit that named each
# machine, its readers and a converter per record type; at 76 machines it took
# 20.57 GB and 556 s to compile (measured 2026-10-23), past what the hosted runner
# holds, and the C++ lane died of it on every push from c31a261a72 on.
#
# A machine whose host takes part in its run has its host in
# integration/static_scenarios/hosts/<machine>.h, which its unit includes.
function(sce_add_static_scenario_suite)
    cmake_parse_arguments(PARSE_ARGV 0 _suite "" "TARGET;SCENARIOS;FIXTURES" "NOT_YET_LOWERED")
    set(_here "${CMAKE_CURRENT_SOURCE_DIR}/integration/static_scenarios")
    file(GLOB _scenario_files CONFIGURE_DEPENDS "${_suite_SCENARIOS}/*.json")
    file(GLOB _host_files CONFIGURE_DEPENDS "${_here}/hosts/*.h")
    if(NOT _scenario_files)
        message(FATAL_ERROR "no scenario under ${_suite_SCENARIOS}: the suite would replay nothing")
    endif()
    list(SORT _scenario_files)

    set(_machines)
    foreach(_file IN LISTS _scenario_files)
        get_filename_component(_scenario "${_file}" NAME_WE)
        file(READ "${_file}" _text)
        string(JSON _source ERROR_VARIABLE _error GET "${_text}" machine)
        if(_error)
            message(FATAL_ERROR "${_file} names no machine (${_error}), so nothing replays it")
        endif()
        # A machine named by its library name is generated from the library the
        # generator embeds, and named for the last part of its path.
        if(_source MATCHES "^sce:std/")
            get_filename_component(_machine "${_source}" NAME)
            set(_scxml "${_source}.scxml")
        else()
            set(_machine "${_source}")
            set(_scxml "${_suite_FIXTURES}/${_source}.scxml")
        endif()
        if(NOT _machine IN_LIST _machines)
            list(APPEND _machines "${_machine}")
            set(_scxml_of_${_machine} "${_scxml}")
            set(_scenarios_of_${_machine})
        endif()
        list(APPEND _scenarios_of_${_machine} "\"${_scenario}\"")
    endforeach()

    # A host no scenario's machine takes is a file nothing compiles.
    foreach(_host IN LISTS _host_files)
        get_filename_component(_hosted "${_host}" NAME_WE)
        if(NOT _hosted IN_LIST _machines)
            message(FATAL_ERROR "${_host} is the host of ${_hosted}, which no scenario replays")
        endif()
    endforeach()

    # A machine C++ does not lower yet is replayed elsewhere and compiled nowhere here.
    foreach(_pending IN LISTS _suite_NOT_YET_LOWERED)
        if(NOT _pending IN_LIST _machines)
            message(FATAL_ERROR "${_pending} is listed as not yet lowered, and no scenario drives it")
        endif()
        list(REMOVE_ITEM _machines "${_pending}")
    endforeach()

    foreach(_machine IN LISTS _machines)
        sce_add_state_machine(TARGET ${_suite_TARGET} SCXML_FILE "${_scxml_of_${_machine}}")
        # googletest asks for suite names without an underscore, so the suite is the
        # machine's name with each part capitalised: static_counter is StaticCounter.
        string(REPLACE "_" ";" _parts "${_machine}")
        set(SCE_SCENARIO_SUITE "")
        foreach(_part IN LISTS _parts)
            string(SUBSTRING "${_part}" 0 1 _head)
            string(TOUPPER "${_head}" _head)
            string(SUBSTRING "${_part}" 1 -1 _tail)
            string(APPEND SCE_SCENARIO_SUITE "${_head}${_tail}")
        endforeach()
        set(SCE_SCENARIO_MACHINE "${_machine}")
        set(SCE_SCENARIO_HEADER "${_machine}_sm.h")
        list(JOIN _scenarios_of_${_machine} ", " SCE_SCENARIO_NAMES)
        if("${_here}/hosts/${_machine}.h" IN_LIST _host_files)
            set(SCE_SCENARIO_HOSTS_INCLUDE "#include \"integration/static_scenarios/hosts/${_machine}.h\"")
        else()
            set(SCE_SCENARIO_HOSTS_INCLUDE "")
        endif()
        set(_unit "${CMAKE_CURRENT_BINARY_DIR}/static_scenarios/${_machine}_scenarios.cpp")
        configure_file("${_here}/StaticScenarioMachineTest.cpp.in" "${_unit}" @ONLY)
        target_sources(${_suite_TARGET} PRIVATE "${_unit}")
    endforeach()
endfunction()

# The suite the function above declares, and the programs beside it (test family
# `static_datamodel`). The function itself is defined in every tree.
if(SCE_TEST_FAMILY_STATIC_DATAMODEL)

add_executable(static_datamodel_generated_cpp_test
    integration/static_scenarios/StaticScenarioReplay.cpp
    integration/static_scenarios/AllocationCount.cpp
    integration/AScenarioFormatIsReadAsTheProductReadsItTest.cpp
    integration/AScenarioReplayReportsWhatDiffersTest.cpp
    integration/AStaticHttpSendTest.cpp
    integration/AStaticHostDutyTest.cpp
    integration/AStaticHostIsHandedTypedValuesTest.cpp
    integration/AStaticChildSessionTest.cpp
    integration/AStaticMeshRouterTest.cpp
    integration/AStaticOptionalValueTest.cpp
    integration/AChildIsGivenItsHostByItsParentTest.cpp
    integration/StaticHostParamsAotTest.cpp
    integration/HostResultMayHoldAValueThatIsAbsentAotTest.cpp
    integration/AStateAnotherBackendSavedIsRestoredTest.cpp
    integration/ASavedHostInvocationIsStartedAgainAfterARestoreTest.cpp
    integration/ASavedTreeHoldsEverySessionWhereItStoodTest.cpp
    integration/ASavedWaitingSendSurvivesARestoreTest.cpp
    integration/ASavedChildSessionIsResumedAfterARestoreTest.cpp
    integration/ASavedStateIsMigratedIntoTheNextVersionTest.cpp
    integration/ARecordIsGrownAtAnyDepthItIsHeldTest.cpp
    integration/ATestTemplateMatchesItsValuesTest.cpp
    integration/ATestComponentRunsThroughItsDoorsTest.cpp
    integration/ATestSuiteRunsEndToEndTest.cpp
    integration/ARecordReadsBackTheFormItWritesTest.cpp
    integration/ACorpusSuiteReplaysToItsExpectedLogsTest.cpp
    integration/ASystemAdapterIsToldOfItsPortsAndTheirValuesTest.cpp
    integration/AComposedPayloadIsReadAtAnyDepthTest.cpp
    integration/AComposedValueIsSentByItsNameTest.cpp
    integration/AMachineReadsItsDeploymentsValuesTest.cpp
)

# The Forge runtime the generated machines include (sce/forge/*.h) arrives with
# sce_runtime, whose tiers all carry sce_forge_runtime through sce_core.
target_include_directories(static_datamodel_generated_cpp_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(static_datamodel_generated_cpp_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(static_datamodel_generated_cpp_test
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
)

apply_sce_test_policies(static_datamodel_generated_cpp_test)

# The allocations each replayed machine makes once it is built (docs/adr/0236, D6 item 4),
# counted by a global `operator new` of the suite's own and written to the file
# SCE_ALLOCATION_REPORT names (integration/static_scenarios/AllocationCount.h). The gate
# `cpp-rule-set` turns it on; every other tree runs the suite on its library's operators.
option(SCE_COUNT_ALLOCATIONS
    "Count the allocations of each machine the static scenario suite replays"
    OFF)
if(SCE_COUNT_ALLOCATIONS)
    target_compile_definitions(static_datamodel_generated_cpp_test PRIVATE SCE_COUNT_ALLOCATIONS)
endif()

# The machines of a map and a set (docs/adr/0108): the Interpreter holds one first
# ("Order of work", step 4), and the generator refuses them for C++ by name until its
# own step (D10), a map whose value is a map, a list or a record that holds a list
# among them (D12); the table a router keeps by key expression and peer
# (linkstate_interest) is one, and so is a map walked in the order of the comparison
# its type names (docs/adr/0207, D8, static_map_key_order), which the Interpreter
# walks first, alone and lent to an algorithm (static_map_key_order_lent). A list of
# texts in a statechart's variable
# (docs/adr/0086, section 7.3) is held by the Interpreter, Rust and C11, and the
# generator refuses it for C++ by name until its own step (static_list_text), and so
# is a list whose element is a record that holds a list (docs/adr/0108, D13 item 1,
# static_record_list_rows). A record that holds a map (D13 item 2,
# static_map_record_map) is held by the Interpreter, Rust and C11, and the generator
# refuses it for C++ by name. A print of a value as the JSON text of its schema (docs/adr/0185, D8), and a lift of
# a text by the grammar of a text codec (docs/adr/0163, D12), are served on Rust
# alone, and C++ refuses each by name as a text codec it does not serve
# (`codegen/text-codec-not-served`, static_print and static_lift_version). A machine
# that lends a list of texts and a map to an algorithm (docs/adr/0223, D6,
# static_code_bits) holds both, and C++ refuses it by name as it refuses each.
# A machine opened with values its opener gives, its maps held over the runs it
# lends (docs/adr/0206, D3 and D4, static_open_frames), is opened on Rust alone,
# and the generator refuses its open values for C++ by name (D7). A JSON object of a
# shape no schema declares (docs/adr/0163, "Amendment (2026-12-25)", A5) is held on
# Rust alone, and C++ refuses it by name wherever a machine holds one
# (static_json_object, static_json_object_union).
sce_add_static_scenario_suite(
    TARGET static_datamodel_generated_cpp_test
    SCENARIOS ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/scenarios
    FIXTURES ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel
    NOT_YET_LOWERED static_map static_map_full static_map_record static_map_composite_key static_set
                    static_map_order static_map_take static_map_returned static_map_nested
                    static_map_list static_map_record_list static_map_key_order
                    static_map_key_order_lent linkstate_interest static_list_text static_print
                    static_lift_version static_record_list_rows static_map_record_map
                    static_code_bits
                    static_open_frames
                    static_json_object static_json_object_union
)
# The machines of the target's other tests that no scenario replays: a BasicHTTP
# send, whose request a scenario has no word for; the hybrid invokes held to which
# candidate starts; the pending schema revision a saved state is restored into; and
# the composed value sent by its name (docs/adr/0086), whose host injects and reads
# back through the machine's own seams. The composed payload read at any depth is a
# scenario's machine (scenarios/static_composed_payload.json), which the suite above
# generates, and AComposedPayloadIsReadAtAnyDepthTest drives the same machine.
# The tree a host posts a child's ending to from inside the parent's macrostep is
# generated for integration_tests, whose inbox driver posts to it. The two versions
# of one machine a saved state is migrated between (docs/adr/0109, D11) are driven
# by ASavedStateIsMigratedIntoTheNextVersionTest; the second reads the shape files
# under shapes/ beside it when it is generated. The two versions of a machine whose
# records grew at every depth a state holds one (docs/adr/0112, D5) are driven by
# ARecordIsGrownAtAnyDepthItIsHeldTest. The machine built from the values its
# deployment supplies (docs/adr/0109, D12) is a scenario's machine
# (scenarios/static_deployment.json, whose `deployment` it is built from), which the
# suite above generates, and AMachineReadsItsDeploymentsValuesTest drives the same machine;
# so is the one built from a table of rows (scenarios/static_deployed_table.json).
foreach(_STATIC_CPP_MACHINE static_send_http static_invoke_hybrid static_invoke_hybrid_saved static_schema_pending
                            static_composed_send static_migration_1 static_migration_2
                            static_grow_1 static_grow_2)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_STATIC_CPP_MACHINE}.scxml
    )
endforeach()
# docs/adr/0098: a static child declares its variables with the values its
# invoke handed, in document order, so a variable declared after a handed one
# reads the handed value. The document is driven on every channel that lowers
# a static child, beside its Rust and Go drivers.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/tests/integration/a_static_child_declares_its_data_with_a_handed_value.scxml
)
# docs/adr/0170, the amendment for a C++ machine that calls a seam: the
# statecharts shop and desk of backends/rust/seam-conformance/documents, which
# the Rust lane runs over proved bodies and the C11 lane over the bodies its
# driver gives, and gauge, which carries a byte string that may be absent both
# ways (docs/adr/0212, the order of work, step 6), generated here as C++ and
# run by AStatechartCallsASeamTest. A
# C++ machine declares the entries of the seams it imports and includes no
# header of the C11 lane, so the seams' C11 headers, their bodies and the
# definitions of the entries are a C library of their own, compiled against the
# C forge runtime and linked into the test. The library links the C runtimes
# privately, so the test reads the C++ runtime alone.
#
# The checked call an entry stands over is compiled where the C compiler reads
# a contract's integers in 128 bits (`sce/seam_call.h`). A compiler that has
# none compiles no entry: the machines and their test are left out there, as a
# C11 machine that calls a seam does not compile there.
include(CheckCSourceCompiles)
check_c_source_compiles("
#ifndef __SIZEOF_INT128__
#error the compiler has no 128-bit integer
#endif
int main(void) { return 0; }
" SCE_C_READS_128_BIT_INTEGERS)
if(SCE_C_READS_128_BIT_INTEGERS)
    set(_SEAM_CALL_DOCUMENTS "${CMAKE_SOURCE_DIR}/backends/rust/seam-conformance/documents")
    add_library(static_datamodel_seam_bodies_c STATIC integration/seam_call/seam_bodies.c)
    set_target_properties(static_datamodel_seam_bodies_c PROPERTIES
        C_STANDARD 11
        C_STANDARD_REQUIRED ON
        C_EXTENSIONS OFF
    )
    # A directory of its own: the machines' C++ is generated into the one the
    # test reads, and a seam's C11 header is no file of that tree.
    sce_add_forge(
        TARGET static_datamodel_seam_bodies_c
        DOCUMENTS "${_SEAM_CALL_DOCUMENTS}/stock.scxml" "${_SEAM_CALL_DOCUMENTS}/label.scxml"
                  "${_SEAM_CALL_DOCUMENTS}/meter.scxml"
        LANGUAGE c11
        OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated_seam_bodies_c"
    )
    foreach(_SEAM_CALL_MACHINE shop desk gauge)
        sce_add_state_machine(
            TARGET static_datamodel_generated_cpp_test
            SCXML_FILE "${_SEAM_CALL_DOCUMENTS}/${_SEAM_CALL_MACHINE}.scxml"
        )
    endforeach()
    target_sources(static_datamodel_generated_cpp_test PRIVATE integration/AStatechartCallsASeamTest.cpp)
    target_link_libraries(static_datamodel_generated_cpp_test PRIVATE static_datamodel_seam_bodies_c)
else()
    message(STATUS "SCE: AStatechartCallsASeamTest left out: the C compiler has no 128-bit integer")
endif()

# The algorithms those machines call. A machine includes the header its own
# generation names and does not generate it, so each is generated beside the
# machines: static_record's month_length, and the standard sync rules
# sync_client is composed of, by their library names.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_days_in_month.scxml
)
# static_list_assign's `day_run`, whose list a list variable takes whole.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_day_run.scxml
)
# ... and one that does not declare may-fail, which fails only by its capacity.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_day_repeat.scxml
)
# ... and static_whole_field's, whose list a record's field takes whole (docs/adr/0223,
# D1).
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_slot_bits.scxml
)
# ... and static_regexp's, whose parameters are regular expressions supplied at run time (docs/adr/0149, D3).
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_rule_longer.scxml
)
# static_state_algorithm's: the records they take and return are the event-schemas
# the first two imports name (an algorithm's header includes the schema's), and
# each algorithm takes a record or a list the machine holds. static_record_call's
# `ledger_larger` and `ledger_line`, and static_list_call's `ledger_has` and `ids_above` are among them.
# static_record_call's `ledger_settles` takes the enum `enum_item_status`, generated below.
foreach(_STATE_SCHEMA schema_entry schema_total)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_STATE_SCHEMA}.scxml
    )
endforeach()
foreach(_STATE_ALGORITHM ledger_add ledger_total ledger_amount ledger_bump ledger_ids
                         ledger_larger ledger_line ledger_has ids_above)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_${_STATE_ALGORITHM}.scxml
    )
endforeach()
# static_state_algorithm_enum's: the record whose field is a value of an enum, the
# enum itself, which the schema's header includes and the machine's adapters name,
# and the algorithms that take and return them.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/schema_item.scxml
)
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/enum_item_status.scxml
)
foreach(_STATE_ALGORITHM item_status_set item_status_count item_status_of ledger_settles)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_${_STATE_ALGORITHM}.scxml
    )
endforeach()
# static_state_algorithm_optional's: the record whose `day` may be absent, and the
# algorithms that take a list of it or an optional day and answer one
# (docs/adr/0055).
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/schema_goal.scxml
)
foreach(_STATE_ALGORITHM goal_earliest goal_until goal_undated goal_day_sum)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_${_STATE_ALGORITHM}.scxml
    )
endforeach()
# static_optional_record's `item_pick_first`: the record it answers is the record of
# the schema it imports, which is generated beside it and included by its header
# (docs/adr/0055, step 9).
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/schema_item_pick.scxml
)
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_item_pick_first.scxml
)
# static_deployed_frames's `hotp_truncate`, which a guard and an assignment lend a byte
# string the machine holds (docs/adr/0187).
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_hotp_truncate.scxml
)
foreach(_STD_SYNC_RULE sync_failure sync_retry_at sync_delete_outcome sync_upload_outcome)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/sync/${_STD_SYNC_RULE}.scxml
    )
endforeach()
# todo_peer's and sheet_peer's: the standard merge rules a copy of a shared list or
# sheet is composed of, by their library names. The records they take and return
# are the library's own event-schemas, and lww_write orders two stamps with
# hlc_compare, which neither machine imports but lww_write's header includes.
foreach(_STD_MERGE_SCHEMA hlc_timestamp lww_cell rga_node rga_gone orset_entry mv_value merkle_node sheet_value sheet_shown)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/merge/${_STD_MERGE_SCHEMA}.scxml
    )
endforeach()
foreach(_STD_MERGE_RULE hlc_send hlc_receive hlc_compare lww_write rga_insert rga_holds rga_remove
                        orset_union orset_live orset_observed mv_value_holds mv_value_keep mv_value_drop
                        merkle_insert merkle_change_hash sheet_apply sheet_settle sheet_show)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/merge/${_STD_MERGE_RULE}.scxml
    )
endforeach()
# The standard shared record list's own rules (sce:std/shared/record_list, a
# scenario's machine, and the child record_list_parent invokes): the member record its roster rule
# takes, the roster, and a register's values in the order of their dots. The merge rules it
# shares with todo_peer are generated above.
foreach(_STD_SHARED_DOCUMENT record_member record_roster register_values)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/shared/${_STD_SHARED_DOCUMENT}.scxml
    )
endforeach()
# todo_peer's time zone: the standard rule that reads a table of transitions.
foreach(_STD_TIME_RULE utc_from_local)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/time/${_STD_TIME_RULE}.scxml
    )
endforeach()
# todo_peer's schedule: the occurrence record, the rule that orders two writes and the one
# that expands a repetition, which are fixtures of the machine's own directory.
foreach(_EVENT_DOCUMENT event_occurrence event_schedule event_later event_latest event_conflict
                        event_selects event_agenda event_member event_roster)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_EVENT_DOCUMENT}.scxml
    )
endforeach()
# static_text_record's: the standard text rules over a record that holds text, and
# the record's own event-schema, which each rule's header includes; and
# `slot_titled` and `text_filled`, of the machine's own directory, which take a text
# beside the list and alone.
foreach(_STD_TEXT_DOCUMENT text_slot text_slot_latest text_slot_retitled text_slot_holds)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE sce:std/text/${_STD_TEXT_DOCUMENT}.scxml
    )
endforeach()
foreach(_TEXT_ALGORITHM slot_titled text_filled)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/algorithm_${_TEXT_ALGORITHM}.scxml
    )
endforeach()
# static_forge_calls's: a condition, a transform, two lookups, an interpolation and a
# validator, which it calls as the functions of their inputs they are
# (docs/adr/0048). Each is a document of its own kind, generated beside the machine
# that includes its header, as an algorithm is.
foreach(_CALLED_DOCUMENT forge_call_high forge_call_offset forge_call_ratio forge_call_code
                         forge_call_limit forge_call_range forge_call_status forge_call_level
                         forge_call_next forge_call_weight forge_call_named)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_CALLED_DOCUMENT}.scxml
    )
endforeach()
# static_render's text template (docs/adr/0087, section 3): a document of its own
# kind whose unit's `render` the machine calls, generated beside the machine that
# includes its header, as a called document is. The suite derives the machine from
# its scenario, and not the documents it includes.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/text_notice.scxml
)
# ATestTemplateMatchesItsValuesTest's: the test profile's templates
# (docs/SCE_TEST_PROFILE.md §11.4), each a document of its own kind whose
# header declares its `match` and, for a specific one, its `value`, generated
# beside the records, the enum and the templates their headers include. The two
# over a union (shape_is_circle, order_placed_match) are generated beside the
# unions their headers name, the tags' enums and the cases' records.
foreach(_TEST_PROFILE_DOCUMENT job_status elapsed_at_most every_matcher job_report job_report_of
                               report_within shape_is_circle)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/${_TEST_PROFILE_DOCUMENT}.scxml
    )
endforeach()
foreach(_TEST_PROFILE_DOCUMENT paint_color order_line quantity_two quantity_at_most order_line_exact
                               order_line_bounded card_payment card_within voucher_payment voucher_is
                               payment_kind order_payment order_placed order_placed_match)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/imports/${_TEST_PROFILE_DOCUMENT}.scxml
    )
endforeach()
foreach(_UNION_DOCUMENT shape_kind shape_radius_minimal shape_rect_minimal union_shape_minimal)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/union/${_UNION_DOCUMENT}.scxml
    )
endforeach()
# ATestComponentRunsThroughItsDoorsTest's: test components (docs/SCE_TEST_PROFILE.md
# §12.3), each the statechart machine of its document and the component the
# profile's runtime drives, generated beside the records and the templates
# their machines call. A component declares the doors it reaches the runtime
# through itself, so no host declaration is spelled here; the port types are
# read where the components are, and generate nothing.
foreach(_TEST_PROFILE_DOCUMENT job_request job_reply request_of any_request reply_ok reply_of)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/runtime/${_TEST_PROFILE_DOCUMENT}.scxml
    )
endforeach()
foreach(_TEST_COMPONENT asker coordinator answerer ptc_keeper idler param_asker)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/runtime/${_TEST_COMPONENT}.scxml
    )
endforeach()
# ATestSuiteRunsEndToEndTest's: the tables of a test suite (docs/SCE_TEST_PROFILE.md
# §11.6 to §11.8, §12.2), each configuration's header including the machines of
# its components above, each test case's its configuration's, and the suite's its
# test cases'. The port types and the feature model write no file.
foreach(_TEST_PROFILE_DOCUMENT asking_configuration serving_configuration keeping_configuration
                               answers_the_job answers_before_the_guard serves_a_ptc keeps_a_ptc
                               runtime_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/runtime/${_TEST_PROFILE_DOCUMENT}.scxml
    )
endforeach()
# ARecordReadsBackTheFormItWritesTest's (docs/SCE_TTCN3_LANE.md §10.3, §10.5): the
# configuration whose system port takes a record of every form of the canonical value
# C++ holds, so its header's reader and writer of each form are compiled, beside the
# records it takes (order_taken, job_status above, form_extras), the record and the
# enums they hold, its listener's machine and its test case. The port type writes no
# file. The Rust twin's configuration, forms_configuration, takes order_placed in
# order_taken's place, and is generated after it, with its listener's machine and its
# test case, so its header's reader and writer of every case of order_placed's union
# are compiled; order_placed, the union, its tag's enum and its cases' records are
# generated above.
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/imports/order_customer.scxml
)
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/union/shape_kind_open.scxml
)
foreach(_TRACE_FORMS_DOCUMENT order_taken form_extras)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/trace_forms/${_TRACE_FORMS_DOCUMENT}.scxml
    )
endforeach()
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/trace_forms/unionless_forms_listener.scxml
)
foreach(_TRACE_FORMS_DOCUMENT unionless_forms_configuration replays_every_unionless_form)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/trace_forms/${_TRACE_FORMS_DOCUMENT}.scxml
    )
endforeach()
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/trace_forms/forms_listener.scxml
)
foreach(_TRACE_FORMS_DOCUMENT forms_configuration replays_every_form)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/trace_forms/${_TRACE_FORMS_DOCUMENT}.scxml
    )
endforeach()
# ACorpusSuiteReplaysToItsExpectedLogsTest's (docs/SCE_TTCN3_LANE.md §12.1): boundary_suite,
# of what runtime_suite leaves out of every run, its record and templates, its components'
# machines and its tables, beside the runtime's records, templates and asking_configuration
# above, which it reuses. job_suite: its records and templates are generated above, and its
# components, its tables and the job's completion of the kind examples its port sends below.
# orders_suite and nested_suite: the records, the union and the templates their components
# match are generated above, and their components' machines and their tables below.
foreach(_BOUNDARY_DOCUMENT signed_reading signed_reading_sent signed_reading_within)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/boundary/${_BOUNDARY_DOCUMENT}.scxml
    )
endforeach()
foreach(_BOUNDARY_COMPONENT signed_tester no_verdict_setter stalled_listener request_listener ptc_remover
                            leaving_logger)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/boundary/${_BOUNDARY_COMPONENT}.scxml
    )
endforeach()
foreach(_BOUNDARY_DOCUMENT signed_configuration unset_configuration stalled_configuration removing_configuration
                           leaving_configuration exchanges_signed_numbers answers_another_job sets_no_verdict
                           never_ends sends_to_a_removed_ptc takes_before_its_exits boundary_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/boundary/${_BOUNDARY_DOCUMENT}.scxml
    )
endforeach()
sce_add_algorithm(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/kind-examples/event-schema.scxml
)
# instant_suite (docs/adr/0242, D10): its components' machines and its tables,
# over the signed port and template of boundary_suite below.
foreach(_INSTANT_COMPONENT receive_first_tester timeout_first_tester)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/instant/${_INSTANT_COMPONENT}.scxml
    )
endforeach()
foreach(_INSTANT_DOCUMENT receive_first_configuration timeout_first_configuration takes_the_message_written_first takes_the_expiry_written_first guard_falls_at_that_instant instant_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/instant/${_INSTANT_DOCUMENT}.scxml
    )
endforeach()
# limits_suite (docs/adr/0242, D7 to D9): the ways a test case ends with
# `error` that the profile adds, its record and templates, its components'
# machines and its tables.
foreach(_LIMITS_DOCUMENT limit_value limit_number limit_any)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/limits/${_LIMITS_DOCUMENT}.scxml
    )
endforeach()
foreach(_LIMITS_COMPONENT queue_sink queue_flooder bounce_echo bouncer overflowing_adder overflowing_guard)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/limits/${_LIMITS_COMPONENT}.scxml
    )
endforeach()
foreach(_LIMITS_DOCUMENT flooding_configuration bouncing_configuration adding_configuration guarding_configuration
                         fills_a_queue bounces_past_the_rounds overflows_in_an_assign overflows_in_a_cond limits_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/limits/${_LIMITS_DOCUMENT}.scxml
    )
endforeach()
foreach(_JOB_COMPONENT job_tester helper)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/${_JOB_COMPONENT}.scxml
    )
endforeach()
foreach(_JOB_DOCUMENT tester_and_helper completes_in_time job_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/${_JOB_DOCUMENT}.scxml
    )
endforeach()
# cookie_suite: the records, the union, its tag and the templates its tester matches and
# sends, generated here beside the component.
foreach(_TTCN3_EXPORT_RECORD chunk_kind cookie_init chunk chunk_batch cookie_echo batch_with_init
                             echo_changed)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_TTCN3_EXPORT_RECORD}.scxml
    )
endforeach()
foreach(_TTCN3_EXPORT_COMPONENT orders_tester nested_tester cookie_tester
                                keepalive_tester zero_divisor_tester negative_lease_tester)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_TTCN3_EXPORT_COMPONENT}.scxml
    )
endforeach()
foreach(_TTCN3_EXPORT_DOCUMENT orders_configuration orders_case orders_suite
                               nested_configuration nested_case nested_suite
                               cookie_configuration echoes_the_cookie meets_a_short_cookie cookie_suite
                               keepalive_configuration zero_divisor_configuration
                               negative_lease_configuration keeps_alive divides_by_zero
                               meets_a_negative_duration keepalive_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_TTCN3_EXPORT_DOCUMENT}.scxml
    )
endforeach()

# bench_suite, the suite a test manager asks a person the values of (docs/adr/0247, D12),
# for its program below. The port type and the feature model write no file.
foreach(_BENCH_DOCUMENT device_mode mode_request mode_report wake_request mode_asked mode_asked_again
                        mode_is wake_for_no_answer)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/bench/${_BENCH_DOCUMENT}.scxml
    )
endforeach()
foreach(_BENCH_COMPONENT answer_tester retry_tester)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/bench/${_BENCH_COMPONENT}.scxml
    )
endforeach()
foreach(_BENCH_DOCUMENT answering_configuration retrying_configuration answers_in_time retries_once
                        bench_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile/bench/${_BENCH_DOCUMENT}.scxml
    )
endforeach()

# ASystemAdapterIsToldOfItsPortsAndTheirValuesTest's (docs/SCE_TEST_PROFILE.md §11.3,
# §11.6, §12.4): link_suite, whose two system ports are of one type and whose maps hand
# each adapter values of every type, some of the suite's module parameters and some the
# configuration fixes. It has no trace, which holds nothing an adapter was told.
foreach(_LINK_VALUE link_side link_report)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_LINK_VALUE}.scxml
    )
endforeach()
foreach(_LINK_COMPONENT link_tester link_listener)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_LINK_COMPONENT}.scxml
    )
endforeach()
foreach(_LINK_DOCUMENT link_configuration link_case link_suite)
    sce_add_algorithm(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/ttcn3_export/${_LINK_DOCUMENT}.scxml
    )
endforeach()

# A host action's argument that overflows. The fixture sits beside the test
# that reads it, as test_thermostat.scxml does: the host recorder is the C++
# interface the generator emits, so only this test uses it.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/static_host_call_arguments.scxml
)

# A child that states a duty, built with the host its parent's host answers
# (docs/adr/0038): the child refuses a host that only simulates it, and the
# opt-in the caller gave the parent covers the child. It sits beside the test
# for the reason static_host_call_arguments does.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/static_host_duty_child.scxml
)

# The typed `<param>` of a host-served `<send>` and `<invoke>`: the one fixture
# that needs BOTH host declarations, because it sends to the host and invokes it.
# The same document the Rust, Go and Kotlin channels drive, compiled here with the
# declarations `tools/codegen/trees/rust-integration.toml` passes there — codegen
# decides at compile time whether a host-typed element dispatches or refuses, so
# the flags are spelled here and not only in the test.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_static_host_params.scxml
    HOST_PROCESSOR x-sce-host
    HOST_INVOKER x-sce-host
)
# The host-run invocation a saved state holds and a restore starts again
# (docs/adr/0045); generated with the invoker declaration
# `tools/codegen/trees/rust-integration.toml` passes.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_static_host_invoke.scxml
    HOST_INVOKER x-sce-host
)
# The delayed send a host serves, which a saved state holds with the request it was armed with.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_static_delayed_host_send.scxml
    HOST_PROCESSOR x-sce-host
)
# A host-run `<invoke>` whose `sce:result` record holds values that may be absent
# (docs/adr/0055, step 10): the host answers through the generated typed
# interface, with the invoker declaration
# `tools/codegen/trees/rust-integration.toml` passes.
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_host_invoker_optional.scxml
    HOST_INVOKER x-sce-host
)

# The documents `static_invoke_hybrid`, `static_invoke_hybrid_saved`,
# `static_child_host_hybrid` and `static_child_mesh` declare in
# `sce:candidates`. A parent names a child it starts as a class template over
# its own type, so each is generated as a child and not as a machine of its own;
# `static_mesh_relay`'s own inline child is generated beside it.
foreach(_STATIC_CPP_CANDIDATE static_hybrid_first static_hybrid_second static_hybrid_watcher static_hybrid_holder static_hosted_first static_hosted_second static_mesh_relay)
    sce_add_state_machine(
        TARGET static_datamodel_generated_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_STATIC_CPP_CANDIDATE}.scxml
        AS_CHILD
    )
endforeach()

add_test(NAME static_datamodel_generated_cpp COMMAND static_datamodel_generated_cpp_test)

# docs/adr/0156, D17: static_host_call built with its trace port on (SCE_TRACE_PORT=1),
# which static_datamodel_generated_cpp_test builds with nothing set, so each step the
# port is told says the variables it left and the calls of the host it made. Its own
# program: the switch changes the machine's engine, so the machine is compiled with it
# on in no program that also compiles it with it off. Beside it, the scenarios of the
# fixtures docs/formal has a model of (static_overflow, static_wrapping_counter,
# static_host_call), replayed by the scenario suite's replay with the port set, and
# each run held to the lane's recorded run of the model under docs/formal/traces,
# read at run time.
add_executable(static_datamodel_trace_port_cpp_test
    integration/ATracedStaticRunSaysItsDataTest.cpp
    integration/ARunOfAScenarioIsABehaviourOfItsModelTest.cpp
    integration/AScenarioHandsAChildWhatAPeerSentItTest.cpp
    integration/static_scenarios/StaticScenarioReplay.cpp
    integration/static_scenarios/AllocationCount.cpp
)
foreach(_STATIC_TRACED_MACHINE static_host_call static_overflow static_wrapping_counter)
    sce_add_state_machine(
        TARGET static_datamodel_trace_port_cpp_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_STATIC_TRACED_MACHINE}.scxml
    )
endforeach()
# The placard of the properties judge's fixtures, whose child is the standard record list, replayed from
# the scenarios that hand the child what a peer sent it (docs/adr/0261, D5) and held to the lane's
# recorded runs beside them, read at run time. The rules the list calls, and the records they take
# and return, are generated beside it, as static_datamodel_generated_cpp_test's are.
sce_add_state_machine(
    TARGET static_datamodel_trace_port_cpp_test
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/formal_properties/placard.scxml
)
foreach(_RECORD_LIST_DOCUMENT merge/hlc_timestamp merge/orset_entry merge/mv_value merge/hlc_send merge/hlc_receive
                              merge/orset_union merge/orset_live merge/mv_value_holds merge/mv_value_keep
                              merge/mv_value_drop shared/record_member shared/record_roster shared/register_values)
    sce_add_algorithm(
        TARGET static_datamodel_trace_port_cpp_test
        SCXML_FILE sce:std/${_RECORD_LIST_DOCUMENT}.scxml
    )
endforeach()
target_include_directories(static_datamodel_trace_port_cpp_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)
target_compile_definitions(static_datamodel_trace_port_cpp_test
    PRIVATE
        SCE_TRACE_PORT=1
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
        SCE_FORMAL_TRACES_DIR="${CMAKE_SOURCE_DIR}/docs/formal/traces"
)
target_link_libraries(static_datamodel_trace_port_cpp_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)
apply_sce_test_policies(static_datamodel_trace_port_cpp_test)
add_test(NAME static_datamodel_trace_port_cpp COMMAND static_datamodel_trace_port_cpp_test)

# The runner program of a generated suite (docs/SCE_TTCN3_LANE.md §4, §10.5):
# the suite's header declares its `main`, and a one-line program calls it, as a
# build that holds a generated suite does. Its headers are the ones generated for
# static_datamodel_generated_cpp_test above, so it is built after that target, from
# the same directory.
function(sce_add_suite_runner suite)
    add_executable(${suite}_runner integration/${suite}_runner.cpp)
    target_include_directories(${suite}_runner
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_CURRENT_BINARY_DIR}/generated
    )
    target_link_libraries(${suite}_runner
        PRIVATE
            sce_runtime
            pthread
    )
    add_dependencies(${suite}_runner static_datamodel_generated_cpp_test)
    apply_sce_test_policies(${suite}_runner)
endfunction()

# runtime_suite's, and that of the corpus's boundary_suite (§12.1), which the
# downstream's lane runs as a process; the traces of the second are replayed in the
# process by ACorpusSuiteReplaysToItsExpectedLogsTest.
sce_add_suite_runner(runtime_suite)
sce_add_suite_runner(boundary_suite)

# The runner program run as a process, against the committed traces of the suite
# (ARunnerProgramWritesTheLogOfEachTraceTest.cpp, the twin of the Rust
# `the_suites_runner_program_writes_the_log_of_each_trace`). A process is started
# natively only: the Emscripten tree's programs run under Node, where none is.
if(NOT EMSCRIPTEN)
    add_executable(runtime_suite_runner_test integration/ARunnerProgramWritesTheLogOfEachTraceTest.cpp)
    # tests/ for integration/RuntimeSuiteExpectedLogs.h, the rule the in-process
    # runner's test shares: every log written is its case's expected log.
    target_include_directories(runtime_suite_runner_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
    )
    target_link_libraries(runtime_suite_runner_test
        PRIVATE
            GTest::gtest_main
            pthread
    )
    target_compile_definitions(runtime_suite_runner_test
        PRIVATE
            SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
            SCE_RUNTIME_SUITE_RUNNER="$<TARGET_FILE:runtime_suite_runner>"
    )
    add_dependencies(runtime_suite_runner_test runtime_suite_runner)
    apply_sce_test_policies(runtime_suite_runner_test)
    add_test(NAME runtime_suite_runner COMMAND runtime_suite_runner_test)
endif()

# The programs of the suites as a test manager runs them (docs/adr/0247), held to the
# exchanges every backend is held to by the driver every backend is held by, and run by
# the example of a manager, which does with them what it does with every backend's. The
# Rust twins do both too
# (backends/rust/suite-runners/tests/a_suites_program_holds_the_exchanges_of_a_test_manager.rs
# and the_example_of_a_manager_runs_a_suites_program.rs beside it). Beside the suites' own
# programs stands one linked with system adapters, each of which does what a script says.
# On a system that is no POSIX one, and in a module of Emscripten, a program refuses a
# test manager (D11).
if(UNIX AND NOT EMSCRIPTEN)
    foreach(_MANAGED_SUITE bench_suite job_suite keepalive_suite)
        sce_add_suite_runner(${_MANAGED_SUITE})
    endforeach()
    sce_add_suite_runner(scripted_adapter)
    # Whose traces its adapters take what they answer from.
    target_compile_definitions(scripted_adapter_runner
        PRIVATE
            SCE_TEST_PROFILE_FIXTURES="${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/test_profile"
    )
    set(_MANAGED_PROGRAMS --scripted "$<TARGET_FILE:scripted_adapter_runner>")
    foreach(_MANAGED_SUITE bench_suite boundary_suite job_suite keepalive_suite runtime_suite)
        list(APPEND _MANAGED_PROGRAMS --program "${_MANAGED_SUITE}=$<TARGET_FILE:${_MANAGED_SUITE}_runner>")
    endforeach()
    # Owed is what C++ does not hold yet: the exchange over octets no codec reads, which
    # needs the codec door of a mapped message type (docs/adr/0102). The driver refuses a
    # name there that is none of its items.
    find_package(Python3 3.8 REQUIRED COMPONENTS Interpreter)
    add_test(NAME suite_programs_hold_the_exchanges_of_a_test_manager
        COMMAND "${Python3_EXECUTABLE}" -B "${CMAKE_SOURCE_DIR}/tools/test-run/hold_exchanges.py"
                --backend cpp ${_MANAGED_PROGRAMS} --owed steps_over_octets_no_codec_reads
    )
    set_tests_properties(suite_programs_hold_the_exchanges_of_a_test_manager PROPERTIES TIMEOUT 300)

    # The example is a Rust program, and what it does with a backend's programs is that of
    # sce-test-manager-suite (tests/test_manager), so it is registered where the build found
    # cargo as cmake/SCEBuildLowering.cmake finds it.
    if(SCE_CARGO)
        add_test(NAME the_example_of_a_manager_runs_the_programs_of_the_suites
            COMMAND "${CMAKE_COMMAND}"
                    "-DSCE_SOURCE_ROOT=${CMAKE_SOURCE_DIR}"
                    "-DSCE_CARGO=${SCE_CARGO}"
                    "-DSCE_RUST_RELEASE=${SCE_RUST_RELEASE}"
                    "-DSCE_RUNTIME_SUITE=$<TARGET_FILE:runtime_suite_runner>"
                    "-DSCE_BENCH_SUITE=$<TARGET_FILE:bench_suite_runner>"
                    "-DSCE_SCRIPTED=$<TARGET_FILE:scripted_adapter_runner>"
                    -P "${CMAKE_CURRENT_SOURCE_DIR}/test_manager/run.cmake"
        )
        # Its first run builds the example.
        set_tests_properties(the_example_of_a_manager_runs_the_programs_of_the_suites PROPERTIES TIMEOUT 1800)
    else()
        message(STATUS "SCE: the_example_of_a_manager_runs_the_programs_of_the_suites is not registered: it needs "
                       "the cargo cmake/SCEBuildLowering.cmake finds")
    endif()
endif()

# docs/adr/0233, D4 to D6: a C++ machine that imports a link, held to what the
# C11 lane's test of the same document holds: link_events_keepalive to
# backends/c/tests/integration/test_a_machine_keeps_each_instance_of_its_link_alive.c,
# link_events_reader and link_events_sessions to their cases of
# test_a_machine_receives_the_rows_of_its_links.c, and link_events_talker to
# test_a_machine_talks_to_itself_over_a_loopback_link.c, and link_events_lender and
# link_events_gate to test_a_slot_lent_on_reaches_a_second_machine.c, with
# link_events_wide_lender, whose slots hold a body of 256 KiB, and stream_peer_server
# to the stream_peer_server case of test_one_event_stays_within_its_stack_bound.c,
# whose rows hand their fields to its host's duties; and a deployment of two
# link_events_talker machines in one program, each talking to the other over a
# wire between them (docs/adr/0233, D9 step 4). The machines of a
# case, separated by ':', are generated with every document they import, the link
# and the codecs that frame and decode it among them, in one run
# (`generate --with-imports`), into a directory of the case's own. What it compiles is SCE's headers and the standard library's (D1): the
# engine's and the C++ forge runtime's, which sce_runtime carries, and the C
# runtime's header-only link family, whose include directories are read off the
# C runtime's targets without linking them, since they link the compiled C
# engine as well. Each driver is a program of its own with standard headers
# alone, and it defines the seam of sce/contract.h, as a deployment does.
# sce-build's `a_cpp_machine_runs_its_links_as_the_c11_machine_does` compiles
# the same drivers against the same generations, links each with sce_base's
# sources compiled by the same compiler, and runs it; the gate
# `cpp-link-toolchains` runs that test on each toolchain of D3.
foreach(_LINK_CPP_CASE
        "keepalive;link_events_keepalive;a_machine_keeps_each_instance_of_its_link_alive"
        "stream;link_events_reader;a_machine_receives_the_rows_of_a_framed_stream"
        "sessions;link_events_sessions;a_machine_receives_the_rows_of_its_links"
        "talker;link_events_talker;a_machine_talks_to_itself_over_a_loopback_link"
        "lent;link_events_lender:link_events_gate:link_events_wide_lender;a_slot_lent_on_reaches_a_second_machine"
        "server;stream_peer_server;a_machine_hands_its_host_the_fields_of_each_row"
        "deployment;link_events_talker;the_machines_of_a_deployment_talk_over_their_links")
    list(GET _LINK_CPP_CASE 0 _LINK_CPP_NAME)
    list(GET _LINK_CPP_CASE 1 _LINK_CPP_MACHINES)
    list(GET _LINK_CPP_CASE 2 _LINK_CPP_DRIVER)
    string(REPLACE ":" ";" _LINK_CPP_MACHINES "${_LINK_CPP_MACHINES}")
    set(_LINK_CPP_DOCUMENTS "")
    foreach(_LINK_CPP_MACHINE IN LISTS _LINK_CPP_MACHINES)
        list(APPEND _LINK_CPP_DOCUMENTS
            "${CMAKE_SOURCE_DIR}/tests/forge/conformance/link_events/${_LINK_CPP_MACHINE}.scxml")
    endforeach()
    # The platform's intrinsics, which the book of a shared receive pool reads its
    # words through (sce/c/forge/atomics.h): the hosted reference, as the C11
    # lane's tests of the same documents link it.
    add_executable(link_cpp_${_LINK_CPP_NAME}_test link_cpp/${_LINK_CPP_DRIVER}.cpp
        "${CMAKE_SOURCE_DIR}/backends/c/forge-runtime/tests/conformance/sce_atomic_host.c")
    sce_add_forge(
        TARGET link_cpp_${_LINK_CPP_NAME}_test
        DOCUMENTS ${_LINK_CPP_DOCUMENTS}
        LANGUAGE cpp
        WITH_IMPORTS
        OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/link_cpp_generated/${_LINK_CPP_NAME}"
    )
    target_include_directories(link_cpp_${_LINK_CPP_NAME}_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            $<TARGET_PROPERTY:sce_c_runtime,INTERFACE_INCLUDE_DIRECTORIES>
            $<TARGET_PROPERTY:sce_forge_runtime_c,INTERFACE_INCLUDE_DIRECTORIES>
    )
    target_link_libraries(link_cpp_${_LINK_CPP_NAME}_test
        PRIVATE
            sce_runtime
            pthread
    )
    # The directory of the runs a driver holds its machine's to, beside the
    # documents (link_events_talker.<run>.cpp.json).
    target_compile_definitions(link_cpp_${_LINK_CPP_NAME}_test
        PRIVATE
            SCE_LINK_EVENTS_DIR="${CMAKE_SOURCE_DIR}/tests/forge/conformance/link_events"
    )
    apply_sce_test_policies(link_cpp_${_LINK_CPP_NAME}_test)
    add_test(NAME link_cpp_${_LINK_CPP_NAME} COMMAND link_cpp_${_LINK_CPP_NAME}_test)
endforeach()
endif() # SCE_TEST_FAMILY_STATIC_DATAMODEL

# The standard host features and the payload record codec (test family
# `standard_host`, cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_STANDARD_HOST)

# ============================================================================
# The standard host features (docs/SCE_HOST_FEATURES.md): the scenarios of
# tests/host_features/scenarios replayed against the generated machines that ask
# for each feature, through the reference host of sce/include/host.
# ============================================================================
add_executable(standard_host_scenario_test
    integration/AStandardHostScenarioTest.cpp
    # The destination policy of a server's HTTP transport (docs/adr/0109, D4), which
    # needs no network library.
    integration/AStandardHostDestinationPolicyTest.cpp
    # What the reference host reports through the metrics port (docs/adr/0109, D16;
    # host/Metrics.h), which needs no library either.
    integration/AStandardHostMetricsTest.cpp
    # What the reference host records of a start, each field the library marks
    # secret as sce-secret (docs/adr/0193, D6), which needs no library either.
    integration/AStandardHostStartsTest.cpp
)

# The reference host's cpp-httplib transport, held against a local server:
# where cpp-httplib is built, which is natively with SCE_ENABLE_HTTP and never
# under Emscripten (sce/CMakeLists.txt). The scenarios reach the host through a
# scripted transport and run under Node as natively.
if(TARGET httplib::httplib)
    target_sources(standard_host_scenario_test PRIVATE
        integration/AStandardHostHttplibTransportTest.cpp
    )
endif()

# The reference host's COSE operations (docs/adr/0107, D7), its random bytes,
# keyed digests and keys (docs/adr/0109, D5 to D7), its credentials (D3) and
# the sealed record of a server's store (D8), in a build that found libsodium
# (cmake/SCEHostCose.cmake): their own tests, and through the SCE_HOST_COSE the
# target states, the scenarios of static_host_cose, whose machine is generated
# below.
if(TARGET sce_host_cose)
    target_sources(standard_host_scenario_test PRIVATE
        integration/AStandardHostAuditTest.cpp
        integration/AStandardHostCoseTest.cpp
        integration/AStandardHostCredentialsTest.cpp
        integration/AStandardHostKeysTest.cpp
        integration/ASealedRecordTest.cpp
        integration/APayloadRecordTest.cpp
    )
endif()

target_include_directories(standard_host_scenario_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

# The tier every generated machine links, and no more: the machines are
# `datamodel="sce-static"` and the reference host is header-only, so neither the
# interpreter nor a script engine is reached. Built with MSVC, this is the whole of
# SCE that the Windows lane compiles (.github/workflows/windows-msvc.yml).
target_link_libraries(standard_host_scenario_test
    PRIVATE
        sce_base
        GTest::gtest_main
        Threads::Threads
)
if(TARGET httplib::httplib)
    target_link_libraries(standard_host_scenario_test PRIVATE httplib::httplib)
endif()

# The reference host's network transport on libcurl behind its destination policy
# (docs/adr/0109, D4), in a build that found libcurl (cmake/SCEHostHttp.cmake),
# held against a cpp-httplib server on a loopback port.
if(TARGET sce_host_http_curl AND TARGET httplib::httplib)
    target_sources(standard_host_scenario_test PRIVATE
        integration/AStandardHostCurlTransportTest.cpp
    )
    target_link_libraries(standard_host_scenario_test PRIVATE sce_host_http_curl)
endif()
if(TARGET sce_host_cose)
    target_link_libraries(standard_host_scenario_test PRIVATE sce_host_cose)
endif()

target_compile_definitions(standard_host_scenario_test
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
)

apply_sce_test_policies(standard_host_scenario_test)

foreach(_STANDARD_HOST_MACHINE static_host_kv static_host_clock static_host_notify static_host_http static_host_model
                               static_model_harness)
    sce_add_state_machine(
        TARGET standard_host_scenario_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_STANDARD_HOST_MACHINE}.scxml
    )
endforeach()
if(TARGET sce_host_cose)
    sce_add_state_machine(
        TARGET standard_host_scenario_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/static_host_cose.scxml
    )
endif()
# The reference harness's two text templates (docs/adr/0087, section 6.1), the prompt it
# asks with and the one it repairs with: documents of their own kind whose units' `render`
# the machine calls, generated beside the machine that includes their headers, as
# static_render's template is for static_datamodel_generated_cpp_test.
foreach(_HARNESS_TEMPLATE harness_ask harness_repair)
    sce_add_algorithm(
        TARGET standard_host_scenario_test
        SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/${_HARNESS_TEMPLATE}.scxml
    )
endforeach()

add_test(NAME standard_host_scenario COMMAND standard_host_scenario_test)

# The signing and sealing machine built with the bounds of its records moved (docs/adr/0109, D17), each as
# the relation the table of standard types holds it to asks, into a directory of its own and an executable of
# its own, so that no header of the machine built as written above is read in its place and the two machines,
# which share their namespace, never meet in one program. The reference host's COSE feature is given the
# machine's `StaticHostCoseLimits` and signs and seals at them; the Rust twin is
# a_build_with_larger_bounds_signs_and_seals_at_them_through_its_host.
if(TARGET sce_host_cose)
    set(_NAMED_BOUNDS_DIR "${CMAKE_CURRENT_BINARY_DIR}/standard_host_named_bounds_generated")
    file(MAKE_DIRECTORY "${_NAMED_BOUNDS_DIR}")
    sce_codegen_generation(_NAMED_BOUNDS
        DOCUMENT "${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/static_host_cose.scxml"
        OUTPUT_DIR "${_NAMED_BOUNDS_DIR}"
        LANGUAGE cpp
        CHILD_GENERATIONS
        ARGS --limit cose_payload=8192 --limit cose_signed=8448
             --limit cose_plaintext=8448 --limit cose_sealed=8576
        COMMENT "Generating static_host_cose (cpp) with its records' bounds moved")
    add_executable(standard_host_named_bounds_test
        integration/AStandardHostNamedBoundsTest.cpp
        ${_NAMED_BOUNDS_HEADERS}
        ${_NAMED_BOUNDS_SOURCES}
    )
    target_include_directories(standard_host_named_bounds_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
            "${_NAMED_BOUNDS_DIR}"
    )
    target_link_libraries(standard_host_named_bounds_test
        PRIVATE
            sce_base
            sce_host_cose
            GTest::gtest_main
            Threads::Threads
    )
    target_compile_definitions(standard_host_named_bounds_test
        PRIVATE
            SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
    )
    apply_sce_test_policies(standard_host_named_bounds_test)
    add_test(NAME standard_host_named_bounds COMMAND standard_host_named_bounds_test)
endif()

# A record signed by name (docs/adr/0109, D9) has two writers: the record codec
# (common/RecordCbor.h), which a machine writes it with from its payload JSON,
# and the codec ADR 0101 prints for the same schema, which a peer that reads it
# is built from. Each is held to the corpus's bytes for the records of
# `codec_cbor_payload_record` (tests/forge/conformance/numerical_reference.json),
# and each reads what the other writes. The printed codecs are maps of one
# record (tests/forge/conformance/codec_cbor_composed/codec_cbor_payload_*.scxml),
# generated with every document they reach into a directory of their own; the
# note is the static datamodel fixtures' own schema. The Rust twin is
# backends/rust/forge-conformance/tests/forge_cbor_payload_record.rs.
set(_PAYLOAD_RECORD_DIR "${CMAKE_SOURCE_DIR}/tests/forge/conformance/codec_cbor_composed")
set(_PAYLOAD_RECORD_GENERATED_DIR "${CMAKE_CURRENT_BINARY_DIR}/payload_record_codec_generated")
file(MAKE_DIRECTORY "${_PAYLOAD_RECORD_GENERATED_DIR}")
set(_PAYLOAD_RECORD_DOCUMENTS
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_level.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_point.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_kind.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_card.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_batch.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_composed_choice.scxml"
    "${_PAYLOAD_RECORD_DIR}/cbor_payload_leaves.scxml"
    "${_PAYLOAD_RECORD_DIR}/codec_cbor_payload_leaves.scxml"
    "${_PAYLOAD_RECORD_DIR}/codec_cbor_payload_note.scxml"
    "${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/schema_cose_note.scxml"
)
set(_PAYLOAD_RECORD_ALL_HEADERS "")
foreach(_payload_record_document IN LISTS _PAYLOAD_RECORD_DOCUMENTS)
    get_filename_component(_payload_record_stem "${_payload_record_document}" NAME_WE)
    sce_codegen_generation(_PAYLOAD_RECORD_DOC
        DOCUMENT "${_payload_record_document}"
        OUTPUT_DIR "${_PAYLOAD_RECORD_GENERATED_DIR}"
        LANGUAGE cpp
        COMMENT "Generating the payload record fixture ${_payload_record_stem} (cpp)")
    list(APPEND _PAYLOAD_RECORD_ALL_HEADERS ${_PAYLOAD_RECORD_DOC_HEADERS})
endforeach()
add_executable(payload_record_codec_test
    integration/APayloadRecordCodecTest.cpp
    ${_PAYLOAD_RECORD_ALL_HEADERS}
)
target_include_directories(payload_record_codec_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
        "${_PAYLOAD_RECORD_GENERATED_DIR}"
)
target_link_libraries(payload_record_codec_test
    PRIVATE
        sce_base
        GTest::gtest_main
        Threads::Threads
)
target_compile_definitions(payload_record_codec_test
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
)
apply_sce_test_policies(payload_record_codec_test)
add_test(NAME payload_record_codec COMMAND payload_record_codec_test)
endif() # SCE_TEST_FAMILY_STANDARD_HOST

# The engine's own suites (test family `engine`).
if(SCE_TEST_FAMILY_ENGINE)

# ============================================================================
# How a string is written into JSON text (ARCHITECTURE.md, "JSON Text (Single
# Source of Truth)"): SCE::JsonText, nlohmann and the script engines'
# JSON.stringify, each held to tests/json_text/string_escape.json — the table
# every engine's writer reads. The same target holds the core's writer of an
# object's members to tests/json_text/object_key_order.json (ARCHITECTURE.md,
# "JSON Object Key Order") and its writers of a float to
# tests/json_text/real_text.json ("JSON Number Text"). The payload lift's
# refusals are held to tests/json_text/payload_refusal.json, the table every
# runtime's reader reads (docs/adr/0087, sections 2.3 and 2.4).
# ============================================================================
add_executable(json_text_test
    common/JsonTextTest.cpp
    common/EventPayloadRefusalTest.cpp
)

target_include_directories(json_text_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(json_text_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(json_text_test
    PRIVATE
        SCE_JSON_TEXT_TABLE="${CMAKE_SOURCE_DIR}/tests/json_text/string_escape.json"
        SCE_JSON_KEY_ORDER_TABLE="${CMAKE_SOURCE_DIR}/tests/json_text/object_key_order.json"
        SCE_JSON_REAL_TEXT_TABLE="${CMAKE_SOURCE_DIR}/tests/json_text/real_text.json"
        SCE_JSON_PAYLOAD_REFUSAL_TABLE="${CMAKE_SOURCE_DIR}/tests/json_text/payload_refusal.json"
        SCE_STDLIB_REFUSAL_CODE="${CMAKE_SOURCE_DIR}/stdlib/lift/refusal_code.scxml"
)

apply_sce_test_policies(json_text_test)

add_test(NAME JsonText COMMAND json_text_test)

# ============================================================================
# The saved-state model (SCE Accepted Subset §2.15, docs/adr/0045, docs/adr/0090): the
# ordered JSON reader and writer, the model of formats 1 to 5, the value readers and
# writers, and the session id, held to the shared texts under
# sce-build/tests/fixtures/static_datamodel/saved/. Linked against googletest and sce_base
# alone: the model reads and writes an event's origin through the SCXML processor's address
# codec (common/IOProcessorHelper.h), whose percent-encoding is compiled into sce_base, the
# tier every generated machine already links for it.
# ============================================================================
add_executable(saved_state_test
    saved/SavedStateTest.cpp
)

# The tests directory for the identity the shared fixtures give their root
# (integration/SharedFixtureIdentity.h).
target_include_directories(saved_state_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(saved_state_test
    PRIVATE
        sce_base
        GTest::gtest_main
)

target_compile_definitions(saved_state_test
    PRIVATE
        SCE_SAVED_FIXTURES_DIR="${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/saved"
)

apply_sce_test_policies(saved_state_test)

add_test(NAME SavedState COMMAND saved_state_test)

# ============================================================================
# How a byte string rides in a text (docs/adr/0005, decision 2): the Latin-1
# spelling a typed payload's wire carries, in SCE::Latin1Bytes and the payload lift
# that uses it. Linked against googletest and the header-only forge runtime alone:
# a generated machine compiles and links against `sce/include` and the forge
# runtime's bounded types it holds its places in (docs/adr/0086, section 7.4) with
# no runtime library, and this is the target that says the two headers still
# allow it.
# ============================================================================
add_executable(event_payload_bytes_test
    common/EventPayloadBytesTest.cpp
    # A value of any bounded type at its path (docs/adr/0086): the same header, so
    # the same link rule.
    common/EventPayloadComposedTest.cpp
    # The value a `<send>` holds a composed param in, written by the types alike.
    common/ParamValueTest.cpp
)

target_include_directories(event_payload_bytes_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}/sce/include
)

target_link_libraries(event_payload_bytes_test
    PRIVATE
        sce_forge_runtime
        GTest::gtest_main
)

apply_sce_test_policies(event_payload_bytes_test)

add_test(NAME EventPayloadBytes COMMAND event_payload_bytes_test)

# ============================================================================
# One duration grammar (ARCHITECTURE.md, "Durations (Single Source of Truth)")
#
# SendSchedulingHelper::parseDelayString — the Interpreter's and the AOT
# engine's one `<send>` delay reader — measured against
# tests/durations/css2_time.json, the table every engine's reader reads.
# ============================================================================
add_executable(duration_test
    common/DurationTest.cpp
)

target_include_directories(duration_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(duration_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(duration_test
    PRIVATE
        SCE_DURATION_TABLE="${CMAKE_SOURCE_DIR}/tests/durations/css2_time.json"
)

apply_sce_test_policies(duration_test)

add_test(NAME Durations COMMAND duration_test)

# ============================================================================
# One document stem (docs/SCE_ACCEPTED_SUBSET.md §2.13)
#
# SCE::documentStem — the one reader of the value a hybrid `<invoke srcexpr>`
# computes, for the Interpreter and for every generated C++ machine — measured
# against tests/document_stem/document_stem.json, the table every engine's
# reader and the build's read.
# ============================================================================
add_executable(document_stem_test
    common/DocumentStemTest.cpp
)

target_include_directories(document_stem_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(document_stem_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(document_stem_test
    PRIVATE
        SCE_DOCUMENT_STEM_TABLE="${CMAKE_SOURCE_DIR}/tests/document_stem/document_stem.json"
)

apply_sce_test_policies(document_stem_test)

add_test(NAME DocumentStem COMMAND document_stem_test)

# ============================================================================
# One definition of SCE_LOG_* (docs/adr/0060)
#
# A call formats nothing while no sink is installed, SCE::Logger installs its
# sink when it is configured, and SCE::detail::formatLog keeps the `{}` grammar.
# Linked against sce_base alone: the tier that defines the Logger is the whole
# of what a program needs for header-only code to log through it.
# ============================================================================
add_executable(log_sink_test
    common/LogSinkTest.cpp
)

target_include_directories(log_sink_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(log_sink_test
    PRIVATE
        sce_base
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(log_sink_test)

add_test(NAME LogSink COMMAND log_sink_test)

# ============================================================================
# Which <send target> values name a Mesh peer: SendHelper::isMeshTarget held
# to tests/mesh/mesh_target_cases.json, the table the build and the Rust and
# Kotlin routers read too.
# ============================================================================
add_executable(mesh_target_test
    common/MeshTargetTest.cpp
)

target_include_directories(mesh_target_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(mesh_target_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(mesh_target_test
    PRIVATE
        SCE_MESH_TARGET_TABLE="${CMAKE_SOURCE_DIR}/tests/mesh/mesh_target_cases.json"
)

apply_sce_test_policies(mesh_target_test)

add_test(NAME MeshTarget COMMAND mesh_target_test)

# ============================================================================
# Where a <send target> that names a session by its id goes:
# SendHelper::classifyTarget held to tests/send_target/session_target_cases.json,
# the table every lane's classifier reads (docs/adr/0214, the amendment of
# 2026-12-09).
# ============================================================================
add_executable(session_target_test
    common/SessionTargetTest.cpp
)

target_include_directories(session_target_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(session_target_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(session_target_test
    PRIVATE
        SCE_SESSION_TARGET_TABLE="${CMAKE_SOURCE_DIR}/tests/send_target/session_target_cases.json"
)

apply_sce_test_policies(session_target_test)

add_test(NAME SessionTarget COMMAND session_target_test)

# ============================================================================
# Which entry point a host must drive a machine with (§scxml-6.2)
#
# `step()` never consults the delayed-send scheduler, so a host that only ever
# calls it on a scheduler-driven machine waits forever with nothing said. The
# engine now counts those macrosteps. Its own target because the policies are
# hand-written: two of the cases are about a policy that predates the constant
# still compiling, which a generated fixture cannot express.
# ============================================================================
add_executable(scheduler_driving_test
    engine/SchedulerDrivingTest.cpp
)

target_include_directories(scheduler_driving_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(scheduler_driving_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(scheduler_driving_test)

add_test(NAME SchedulerDriving COMMAND scheduler_driving_test)

# ============================================================================
# A shut-down script engine answers instead of hanging
#
# `JSEngine`'s five async entry points hand their work to the queued executor's
# worker thread, and every caller waits on the returned future with `.get()`.
# Queueing into an executor whose worker `shutdown()` has joined used to be
# silent — the promise was never satisfied and the caller blocked forever, with
# no log line and no timeout. A pre-push ctest reported that as
# `IntegrationTests (Timeout 180.10 sec)` on 2026-08-19, naming only the test it
# was sitting in.
#
# Its own target rather than a case inside `integration_tests`: this suite drives
# the singleton engine through shutdown deliberately, and a hang here must not be
# able to take a 180-second suite down with it. Each case bounds its wait with
# `wait_for`, so the defect surfaces as a failure rather than as a timeout.
# ============================================================================
add_executable(shutdown_engine_answers_test
    engine/ShutDownEngineAnswersTest.cpp
)

target_include_directories(shutdown_engine_answers_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(shutdown_engine_answers_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(shutdown_engine_answers_test)

add_test(NAME ShutDownEngineAnswers COMMAND shutdown_engine_answers_test)
set_tests_properties(ShutDownEngineAnswers PROPERTIES TIMEOUT 60)

# ============================================================================
# DOM read surface — §scxml-B-2-1's "corresponding DOM structure"
#
# Separate target from ecmascript_semantics_test on purpose: this one names
# LuaEngine as well as reading the provider, because LuaDOMBinding would
# otherwise be compiled by every build and run by none.
#
# The reason used to be stated as "no gate configures -DSCE_SCRIPT_ENGINE=lua",
# and since 2026-08-29 one does — `ecma262-lowered-cpp`. That gate builds a
# single target in a throwaway tree, so it does not run this one, and naming an
# engine here is still what makes this case run in the quickjs tree every other
# gate builds.
# ============================================================================
add_executable(dom_read_surface_test
    engine/DomReadSurfaceTest.cpp
)

target_include_directories(dom_read_surface_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(dom_read_surface_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Injected rather than resolved from the working directory, so the test reads
# the same shared table under ctest, CI and an IDE run.
target_compile_definitions(dom_read_surface_test
    PRIVATE
        SCE_DOM_SURFACE_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/dom_read_surface.json"
)

apply_sce_test_policies(dom_read_surface_test)

add_test(NAME DomReadSurface COMMAND dom_read_surface_test)

# ============================================================================
# Event data readings (§scxml-B-2-8-1)
#
# Separate target from dom_read_surface_test for the same reason that one is
# separate from ecmascript_semantics_test: it names LuaEngine as well as
# reading the provider, so it runs in the quickjs tree the other gates build.
# That engine kept a reading its four siblings had already lost, for exactly
# as long as nothing ran it. See the note on dom_read_surface_test for what
# changed on 2026-08-29 and why it does not retire this shape.
# ============================================================================
add_executable(event_data_readings_test
    engine/EventDataReadingsTest.cpp
)

target_include_directories(event_data_readings_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(event_data_readings_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Injected rather than resolved from the working directory, so the test reads
# the same shared table under ctest, CI and an IDE run.
target_compile_definitions(event_data_readings_test
    PRIVATE
        SCE_EVENT_DATA_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/event_data_readings.json"
)

apply_sce_test_policies(event_data_readings_test)

add_test(NAME EventDataReadings COMMAND event_data_readings_test)

# ============================================================================
# Event blank fields (§scxml-5.10.1, §scxml-B-2-8)
#
# Separate target for the reason event_data_readings_test is: it names
# LuaEngine and JSEngine as well as reading the provider, so the engine this
# build did not select is still run. The table is shared with every backend.
# ============================================================================
add_executable(event_blank_fields_test
    engine/EventBlankFieldsTest.cpp
)

target_include_directories(event_blank_fields_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(event_blank_fields_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Injected rather than resolved from the working directory, so the test reads
# the same shared table under ctest, CI and an IDE run.
target_compile_definitions(event_blank_fields_test
    PRIVATE
        SCE_EVENT_BLANK_FIELDS_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/event_blank_fields.json"
)

apply_sce_test_policies(event_blank_fields_test)

add_test(NAME EventBlankFields COMMAND event_blank_fields_test)

# ============================================================================
# System variable writes (§scxml-5.10, §scxml-B-2-8)
#
# Separate target for the reason event_blank_fields_test is: it names
# LuaEngine as well as reading the provider. The table is shared with every
# backend.
# ============================================================================
add_executable(system_variable_writes_test
    engine/SystemVariableWritesTest.cpp
)

target_include_directories(system_variable_writes_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(system_variable_writes_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(system_variable_writes_test
    PRIVATE
        SCE_SYSTEM_VARIABLE_WRITES_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/system_variable_writes.json"
)

apply_sce_test_policies(system_variable_writes_test)

add_test(NAME SystemVariableWrites COMMAND system_variable_writes_test)

# ============================================================================
# The script-engine language seam
#
# Separate target for the reason its two neighbours above are separate: it
# names LuaEngine AND JSEngine as well as reading the provider, because the seam
# has two halves that only exist together — an engine that can be handed
# pre-lowered Lua, and one that refuses it. Measured through the provider alone,
# whichever half this build did not select would be compiled by every build and
# run by none. That is still true with `ecma262-lowered-cpp` in the registry:
# that gate configures the lua selection, so it can never reach the refusing
# half either.
#
# See docs/SCE_LUA_TRANSLATION_SEAM.md: this is the entry point that had to
# exist before C++ codegen could move across to build-time lowering, and
# `lowered_ecma262_test` below is what finally compiles and runs one.
# ============================================================================
add_executable(script_language_seam_test
    engine/ScriptLanguageSeamTest.cpp
)

target_include_directories(script_language_seam_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(script_language_seam_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(script_language_seam_test)

add_test(NAME ScriptLanguageSeam COMMAND script_language_seam_test)

# In() answers for the session it is evaluated in (§scxml-5.9.1). Names both
# engines for the reason the seam target above does: each answered from other
# sessions' configurations, and the provider alone would run only one of them.
add_executable(in_predicate_session_scope_test
    engine/InPredicateSessionScopeTest.cpp
)

target_include_directories(in_predicate_session_scope_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(in_predicate_session_scope_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(in_predicate_session_scope_test)

add_test(NAME InPredicateSessionScope COMMAND in_predicate_session_scope_test)

# An <assign> is one operation inside the data model (W3C SCXML B.2): the value
# never leaves the engine, so a DOM, a function or an object's identity
# survives it. Names both engines for the reason the seam target above does.
add_executable(an_assignment_stays_in_the_engine_test
    engine/AnAssignmentStaysInTheEngineTest.cpp
)

target_include_directories(an_assignment_stays_in_the_engine_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(an_assignment_stays_in_the_engine_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(an_assignment_stays_in_the_engine_test)

add_test(NAME AnAssignmentStaysInTheEngine COMMAND an_assignment_stays_in_the_engine_test)

# How deep a script reads a JSON text and how deep a value leaves its engine
# (docs/adr/0246). A case that loses its bound ends the process, so it is a
# program of its own. Names the engines for the reason the seam target above does.
# `sce/src` is on the include path for the event dispatcher a machine that
# `<send>`s is given.
add_executable(a_value_leaves_its_engine_to_a_bound_test
    engine/AValueLeavesItsEngineToABoundTest.cpp
)

target_include_directories(a_value_leaves_its_engine_to_a_bound_test
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(a_value_leaves_its_engine_to_a_bound_test
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

target_compile_definitions(a_value_leaves_its_engine_to_a_bound_test
    PRIVATE
        SCE_JSON_TEXT_DEPTH_CASES_PATH="${CMAKE_SOURCE_DIR}/tests/ecmascript/json_text_depth.json"
)

apply_sce_test_policies(a_value_leaves_its_engine_to_a_bound_test)

add_test(NAME AValueLeavesItsEngineToABound COMMAND a_value_leaves_its_engine_to_a_bound_test)
endif() # SCE_TEST_FAMILY_ENGINE

# ============================================================================
# ECMA-262 through a Lua-LOWERED C++ artifact, compiled and run
#
# The three targets above are separate from each other because "no gate
# configures -DSCE_SCRIPT_ENGINE=lua". This one is the gate that does, and it
# is the only target in the tree that exists ONLY under that selection: it
# compiles a C++ artifact generated with `--script-engine lua` and runs it, so
# the engine choice is not something it reads, it is something it requires.
#
# Which side of the seam it measures: BUILD-TIME lowering, and it holds that
# path in BOTH directions. `tests/ecmascript/lua_engine_divergences.json` says
# per entry which paths into the Lua engine still answer it differently
# (`diverges_on`), and this target is the contract for the `build-time-lowering`
# one: a case lowering gets wrong without being declared is red, and a case
# declared and answered CORRECTLY is red too. The second direction is what lets
# that list empty.
#
# The population is the SHARED TABLE, in full — not the divergence list. It used
# to be the list, which meant the other 75 cases were never asked through a
# lowered artifact and deleting an entry deleted its own question. A path's
# divergences cannot be enumerated by a list built from a different path's
# failures.
#
# Two artifacts from ONE document, which is what makes the measurement
# non-vacuous: `ecma262_lowered` crosses the seam and must answer the language
# wherever it is not declared to diverge; `ecma262_source` is generated the way
# C++ always was and must still bring the runtime rewriter's divergences back. A
# harness comparing nothing would report both perfect, and the list says the
# second cannot be.
#
# The fixture is GENERATED rather than committed so that the shared table is the
# only place the population lives — see the generator's own header. It is
# generated at CONFIGURE time because sce_add_state_machine needs the SCXML to
# exist when it is called, and the inputs are registered as configure
# dependencies so an edited table re-runs it. The divergence list is a configure
# dependency too, although the fixture no longer reads it: it is compiled in as
# a PATH and read at run time, and re-running configure on an edit keeps a tree
# from being rebuilt against a list it was not configured beside.
# ============================================================================
# Test family `lowered_ecma262` (cmake/SCETestFamilies.cmake), in a tree that
# selected the Lua engine.
string(TOLOWER "${SCE_SCRIPT_ENGINE}" _SCE_SELECTED_ENGINE)
if(_SCE_SELECTED_ENGINE STREQUAL "lua" AND SCE_TEST_FAMILY_LOWERED_ECMA262)
    # REQUIRED here and nowhere else: this target cannot be assembled without
    # the fixture, and a silently skipped gate is the failure mode the whole
    # lane exists to remove. A quickjs tree never reaches this branch. 3.7 is
    # the oldest interpreter the generator runs on (`from __future__ import
    # annotations`): an older one found first on PATH is passed over, and a
    # machine with none newer is refused here by name, not by a SyntaxError.
    find_package(Python3 3.7 REQUIRED COMPONENTS Interpreter)

    set(_SCE_LOWERED_FIXTURE_GENERATOR
        "${CMAKE_SOURCE_DIR}/tools/generate_lowered_ecma262_fixture.py")
    set(_SCE_ECMA262_CASES "${CMAKE_SOURCE_DIR}/tests/ecmascript/ecma262_semantics.json")
    set(_SCE_LUA_DIVERGENCES "${CMAKE_SOURCE_DIR}/tests/ecmascript/lua_engine_divergences.json")
    set(_SCE_LOWERED_FIXTURE_DIR "${CMAKE_CURRENT_BINARY_DIR}/lowered_ecma262")

    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
        "${_SCE_LOWERED_FIXTURE_GENERATOR}"
        "${_SCE_ECMA262_CASES}"
        "${_SCE_LUA_DIVERGENCES}"
    )

    # Three names for one document. The machine name, the emitted header's name
    # and the C++ namespace all come from the file stem, so generating the same
    # bytes three times is what lets all three artifacts live in one binary —
    # cheaper and plainer than a namespace prefix over a shared header name,
    # which would still collide on the include path.
    #
    # `ecma262_default` is the third, and it is what makes the DERIVED default a
    # measured claim instead of a comment: it is generated by a call that names
    # no `SCRIPT_ENGINE_LANGUAGE` at all, so what it emits is whatever
    # `sce_add_state_machine` decided for a `-DSCE_SCRIPT_ENGINE=lua` tree.
    foreach(_sce_fixture_stem ecma262_lowered ecma262_source ecma262_default)
        execute_process(
            COMMAND "${Python3_EXECUTABLE}" "${_SCE_LOWERED_FIXTURE_GENERATOR}"
                    --cases "${_SCE_ECMA262_CASES}"
                    -o "${_SCE_LOWERED_FIXTURE_DIR}/${_sce_fixture_stem}.scxml"
            RESULT_VARIABLE _sce_fixture_rc
            OUTPUT_VARIABLE _sce_fixture_out
            ERROR_VARIABLE _sce_fixture_err
        )
        if(NOT _sce_fixture_rc EQUAL 0)
            message(FATAL_ERROR
                "the lowered ECMA-262 fixture could not be generated (rc=${_sce_fixture_rc}):\n"
                "${_sce_fixture_err}")
        endif()
        message(STATUS "SCE: ${_sce_fixture_out}")
    endforeach()

    add_executable(lowered_ecma262_test
        engine/LoweredEcma262Test.cpp
    )

    # The artifact under test. `--script-engine lua` is the whole subject of
    # this lane, and it must agree with the SCE_SCRIPT_ENGINE this tree was
    # configured with: a Lua-shaped artifact can only run on a Lua engine.
    sce_add_state_machine(
        TARGET lowered_ecma262_test
        SCXML_FILE "${_SCE_LOWERED_FIXTURE_DIR}/ecma262_lowered.scxml"
        OUTPUT_DIR "${_SCE_LOWERED_FIXTURE_DIR}/generated"
        LANGUAGE cpp
        SCRIPT_ENGINE_LANGUAGE lua
    )

    # The control, named explicitly rather than left to the backend's default.
    # `ecmascript` is what C++ has always emitted, so omitting the argument
    # would produce the same artifact — and would also make this call
    # indistinguishable from one that had simply forgotten the flag, which is
    # exactly the mistake the control exists to detect in the other target.
    #
    # ⚠ Naming it is now LOAD-BEARING rather than merely explicit: since
    # `sce_add_state_machine` derives `lua` for a `-DSCE_SCRIPT_ENGINE=lua`
    # tree, an omitted argument here would make the control a second copy of
    # the subject and the comparison would be the lowered machine against
    # itself. The gate asserts the pair count on this artifact is zero for
    # exactly that reason.
    sce_add_state_machine(
        TARGET lowered_ecma262_test
        SCXML_FILE "${_SCE_LOWERED_FIXTURE_DIR}/ecma262_source.scxml"
        OUTPUT_DIR "${_SCE_LOWERED_FIXTURE_DIR}/generated"
        LANGUAGE cpp
        SCRIPT_ENGINE_LANGUAGE ecmascript
    )

    # The DERIVED default, and the only call in the tree that deliberately names
    # nothing. `-DSCE_SCRIPT_ENGINE=lua` says this tree's C++ runs its datamodel
    # on Lua, so an artifact built here has to hand that engine Lua — and a
    # caller that does not say so should get it anyway. What that decision
    # actually produced is a question about an ARTIFACT, so it is asked of one:
    # this machine must be lowered, and must answer ECMA-262 exactly where the
    # explicitly-lowered one does.
    #
    # Without this call the derivation would be a comment. With it, deleting the
    # derivation turns the gate red on the artifact, naming the cause.
    sce_add_state_machine(
        TARGET lowered_ecma262_test
        SCXML_FILE "${_SCE_LOWERED_FIXTURE_DIR}/ecma262_default.scxml"
        OUTPUT_DIR "${_SCE_LOWERED_FIXTURE_DIR}/generated"
        LANGUAGE cpp
    )

    target_include_directories(lowered_ecma262_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
    )

    target_link_libraries(lowered_ecma262_test
        PRIVATE
            sce_runtime
            GTest::gtest_main
            pthread
    )

    # Injected rather than resolved from the working directory, for the reason
    # ecmascript_semantics_test states: the same tables under ctest, CI and an
    # IDE run. Both are read at RUN time and neither is emitted by the fixture
    # generator — a harness reading the generator's own idea of the population
    # would be a gate whose two halves share a source.
    target_compile_definitions(lowered_ecma262_test
        PRIVATE
            SCE_ECMA262_CASES_PATH="${_SCE_ECMA262_CASES}"
            SCE_LUA_DIVERGENCES_PATH="${_SCE_LUA_DIVERGENCES}"
    )

    apply_sce_test_policies(lowered_ecma262_test)

    add_test(NAME LoweredEcma262 COMMAND lowered_ecma262_test)
    set_tests_properties(LoweredEcma262 PROPERTIES TIMEOUT 120)
endif()

# The engine's own suites (test family `engine`).
if(SCE_TEST_FAMILY_ENGINE)

# ============================================================================
# 3. StateMachine Tests
# ============================================================================
add_executable(state_machine_tests
    engine/StateMachineTest.cpp
)

target_include_directories(state_machine_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(state_machine_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 3.5. States Tests (the shared Appendix D state algorithms)
# ============================================================================
add_executable(states_tests
    states/TransitionDomainSelfTransitionTest.cpp
    states/CompletionAlgorithmsTest.cpp
    states/EngineRunStoreTest.cpp
    states/ValidateHistoryTest.cpp
)

target_include_directories(states_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(states_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4. Action System Tests (SCXML Executable Content)
# ============================================================================

add_executable(action_tests
    actions/ScriptActionTest.cpp
    actions/AssignActionTest.cpp
    actions/ForeachActionTest.cpp
    actions/SendParamLocationTest.cpp
    actions/AssignNeedsAValueTest.cpp
    actions/LogMessageTest.cpp
    runtime/ActionExecutorImplTest.cpp
    mocks/MockActionExecutor.cpp
    mocks/MockEventRaiser.cpp
)

target_include_directories(action_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(action_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# Note: ActionTests will be registered below with all other tests

# ============================================================================
# 4.4. BasicHTTP Event Bridge Tests (W3C SCXML C.2.1 inbound event naming)
#
# Declared under the condition sce_runtime compiles HttpEventBridge on
# (sce/CMakeLists.txt): the inbound bridge is the native listener's, and a
# build without it has nothing for this program to link.
# ============================================================================

if(SCE_ENABLE_HTTP AND NOT EMSCRIPTEN)
    add_executable(http_bridge_tests
        events/HttpEventBridgeTest.cpp
    )

    target_include_directories(http_bridge_tests
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
    )

    target_link_libraries(http_bridge_tests
        PRIVATE
            sce_runtime
            GTest::gtest_main
            pthread
    )

    apply_sce_test_policies(http_bridge_tests)

    add_test(NAME HttpBridgeTests COMMAND http_bridge_tests)
    list(APPEND SCE_TEST_TARGETS http_bridge_tests)
endif()

# ============================================================================
# 4.4.1. Session Target Routing Tests (W3C SCXML C.1 `#_scxml_<sessionid>`)
# ============================================================================

add_executable(session_target_routing_tests
    events/SessionTargetRoutingTest.cpp
    mocks/MockEventRaiser.cpp
)

target_include_directories(session_target_routing_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(session_target_routing_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4.4.2. Scheduler MANUAL-mode Tests (W3C SCXML 6.2 delayed send, stepped)
#
# `SchedulerMode::MANUAL` is what makes the interactive suite's replay
# comparisons mean anything: a stepper owns when a delayed event lands. These
# pin that the wall clock does not also own it. `sce/src` is on the include path
# because `EventSchedulerImpl.h` lives beside its implementation.
# ============================================================================

add_executable(scheduler_manual_mode_tests
    events/SchedulerManualModeTest.cpp
)

target_include_directories(scheduler_manual_mode_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(scheduler_manual_mode_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4.4.3. Scheduler per-session ordering Tests (W3C SCXML 6.2 delayed send)
#
# One session's delayed events run one at a time, in the order they fell due,
# on any machine; another session is not made to wait for it.
# ============================================================================

add_executable(scheduler_session_order_tests
    events/ASessionsDelayedEventsRunInTheOrderTheyFellDueTest.cpp
)

target_include_directories(scheduler_session_order_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(scheduler_session_order_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4.5. History Manager Tests (SOLID SCXML W3C Compliance)
# ============================================================================

add_executable(history_tests
    runtime/HistoryManagerTest.cpp
)

target_include_directories(history_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(history_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4.6. ReadySCXMLEngine API Tests (High-level Facade)
# ============================================================================

add_executable(ready_scxml_engine_tests
    api/ReadySCXMLEngineTest.cpp
)

target_include_directories(ready_scxml_engine_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(ready_scxml_engine_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

# ============================================================================
# 4.7. TimerManager API Tests (W3C SCXML 6.2 Timer Wrapper)
# ============================================================================

add_executable(timer_manager_tests
    api/TimerManagerTest.cpp
)

# Generate state machine code from test SCXML
sce_add_state_machine(
    TARGET timer_manager_tests
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/api/timer_test.scxml
)

target_include_directories(timer_manager_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(timer_manager_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(timer_manager_tests)

# ============================================================================
# 4b. Game Loop Timer Tests (Logical Time Scheduler + GameLoopTimer)
# ============================================================================

add_executable(game_loop_timer_tests
    api/GameLoopTimerTest.cpp
)

target_include_directories(game_loop_timer_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(game_loop_timer_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)

apply_sce_test_policies(game_loop_timer_tests)

# ============================================================================
# 5. Core Parser Tests (SCE namespace updated)
# ============================================================================


add_executable(core_parser_tests
    core/SCXMLParserBasicTest.cpp
)

add_dependencies(core_parser_tests sce_runtime)


target_include_directories(core_parser_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)



target_link_libraries(core_parser_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)



endif() # SCE_TEST_FAMILY_ENGINE

# integration_tests, with the fixtures it compiles further below (test family
# `integration`, cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_INTEGRATION)

# ============================================================================
# 6. Integration Tests (SCE architecture)
# ============================================================================
add_executable(integration_tests
    integration/StateMachineIntegrationTest.cpp
    integration/ActionIntegrationTest.cpp
    integration/DonedataLocalInvokeTest.cpp
    integration/DonedataLocalInvokeAotTest.cpp
    integration/DonedataLateCompletionTest.cpp
    integration/DonedataLateCompletionAotTest.cpp
    integration/DonedataChildrenTakeTheInlineReadingTest.cpp
    integration/AssignChildrenTakeTheInlineReadingTest.cpp
    integration/NullDataModelContentTakesTheInlineReadingTest.cpp
    integration/AnAssignmentKeepsTheDocumentItIsGivenTest.cpp
    integration/AnAssignmentKeepsTheDocumentItIsGivenAotTest.cpp
    integration/AutoforwardEventFieldsTest.cpp
    integration/AutoforwardEventFieldsAotTest.cpp
    integration/AnEventKeepsTheNameItWasSentUnderTest.cpp
    integration/AnEventKeepsTheNameItWasSentUnderAotTest.cpp
    integration/AComputedEventNameIsMatchedLikeAnyOtherTest.cpp
    integration/AComputedEventNameIsMatchedLikeAnyOtherAotTest.cpp
    # docs/SCE_TRANSITION_FUNCTION.md: each machine, and the Interpreter running
    # the same document, held to the transition function generated beside it.
    integration/FlatLifecycleTest.cpp
    integration/FlatLifecycleAotTest.cpp
    integration/NestedLifecycleTest.cpp
    integration/NestedLifecycleAotTest.cpp
    integration/EventOriginIsALocationTest.cpp
    integration/EventOriginIsALocationAotTest.cpp
    integration/SessionIdsAreDistinctTest.cpp
    integration/SessionIdsAreDistinctAotTest.cpp
    integration/AutoforwardDoneInvokeTest.cpp
    integration/AutoforwardDoneInvokeAotTest.cpp
    integration/AutoforwardInternalQueueTest.cpp
    integration/AutoforwardInternalQueueAotTest.cpp
    integration/AutoforwardDequeuePointTest.cpp
    integration/AutoforwardDequeuePointAotTest.cpp
    integration/InvokePrecedesExternalDequeueTest.cpp
    integration/InvokePrecedesExternalDequeueAotTest.cpp
    integration/InvokePrecedesDequeueMidrunTest.cpp
    integration/InvokePrecedesDequeueMidrunAotTest.cpp
    integration/DiscardedEventIsObservableTest.cpp
    integration/DiscardedEventIsObservableAotTest.cpp
    integration/UndecodablePayloadIsReportedTest.cpp
    integration/UndecodablePayloadIsReportedAotTest.cpp
    # Holds the appendix's answer shut while the spec-alien heuristics in
    # `ConflictResolutionAlgorithms` are removed. Measured 2026-08-27: it passes
    # both with and without an appendix-faithful exit set, because the
    # parallel-ancestor rule reaches the same verdict here — so it is a guard for
    # that removal, not a discriminator of the exit set underneath it.
    integration/ParallelExitPreemptsSiblingRegionTest.cpp
    # The set that rule stands in for. Appendix D computeExitSet is read off the
    # configuration, so a transition leaving the `<parallel>` names the sibling
    # region too — which one region's own leaf-to-domain chain can never do.
    integration/ParallelExitSetNamesSiblingRegionTest.cpp
    # Interpreter only, and inline documents rather than fixture stems: each
    # pins a place where this engine's main event loop used to differ from
    # Appendix D — the `_event` a macrostep leaves bound, the external queue a
    # host call leaves behind, an event handed over mid-macrostep, the
    # done.invoke a cancel threw away once events reached the loop with their
    # origin — and the generated engines never had the sites.
    integration/EventBindingAcrossAMacrostepTest.cpp
    integration/HostCallTakesTheExternalQueueTest.cpp
    integration/NativeActionRunsUnderTheInterpreterTest.cpp
    integration/ReentrantDeliveryWaitsItsTurnTest.cpp
    integration/DoneInvokeOutlivesTheInvokingStateTest.cpp
    integration/UnseenEventIsReportedTest.cpp
    integration/UnseenEventIsReportedAotTest.cpp
    integration/TypedReaderNamesTest.cpp
    integration/TypedReaderNamesAotTest.cpp
    integration/UnhandledErrorIsObservableTest.cpp
    integration/UnhandledErrorIsObservableAotTest.cpp
    integration/ErrorCascadeIsBoundedTest.cpp
    integration/ErrorCascadeIsBoundedAotTest.cpp
    integration/EventDescriptorSpellingsAgreeTest.cpp
    integration/EventDescriptorSpellingsAgreeAotTest.cpp
    integration/WildcardInDocumentOrderTest.cpp
    integration/WildcardInDocumentOrderAotTest.cpp
    integration/EventlessMacrostepIsBoundedTest.cpp
    integration/EventlessMacrostepIsBoundedAotTest.cpp
    integration/InternalChainIsBoundedTest.cpp
    integration/InternalChainIsBoundedAotTest.cpp
    integration/TargetlessTransitionCompletesMacrostepTest.cpp
    integration/TargetlessTransitionCompletesMacrostepAotTest.cpp
    integration/InvokeUnsupportedTypeTest.cpp
    integration/InvokeUnsupportedTypeAotTest.cpp
    integration/InvokeExpressionFailureIsReportedTest.cpp
    integration/InvokeExpressionFailureIsReportedAotTest.cpp
    integration/InvokeCandidateSelectsTheChildTest.cpp
    integration/InvokeCandidateSelectsTheChildAotTest.cpp
    integration/AHybridInvokeCarriesItsArgumentsTest.cpp
    integration/AHybridInvokeCarriesItsArgumentsAotTest.cpp
    integration/AChildTimerIsADeadlineOfItsParentAotTest.cpp
    integration/ExternalChainIsBoundedTest.cpp
    integration/ExternalChainIsBoundedAotTest.cpp
    integration/LateTickHonoursCancelTest.cpp
    integration/LateTickHonoursCancelAotTest.cpp
    # docs/adr/0172, D3: every delay of an Interpreter turn is counted from the one
    # reading of the clock the turn opened at, on the wall clock and a manual one.
    integration/ADelayIsCountedFromItsTurnTest.cpp
    integration/NestedFinalNotTerminalTest.cpp
    integration/NestedFinalNotTerminalAotTest.cpp
    integration/ParallelRegionsTakeOwnTransitionsTest.cpp
    integration/ParallelRegionsTakeOwnTransitionsAotTest.cpp
    integration/ParallelSelfTransitionKeepsItsLeafTest.cpp
    integration/ParallelSelfTransitionKeepsItsLeafAotTest.cpp
    integration/AncestorEntryIsNotDefaultEntryTest.cpp
    integration/AncestorEntryIsNotDefaultEntryAotTest.cpp
    integration/SingleRegionDeepHistoryTest.cpp
    integration/SingleRegionDeepHistoryAotTest.cpp
    integration/HistoryBelowDomainTest.cpp
    integration/HistoryBelowDomainAotTest.cpp
    integration/HistoryChainBelowDomainTest.cpp
    integration/HistoryChainBelowDomainAotTest.cpp
    integration/OnexitRunsBeforeTheStateLeavesTest.cpp
    integration/OnexitRunsBeforeTheStateLeavesAotTest.cpp
    integration/TheRunEndsByExitingEveryStateTest.cpp
    integration/TheRunEndsByExitingEveryStateAotTest.cpp
    # docs/adr/0132: a run that ended leaves nothing for the next run its
    # machine starts, on the Interpreter and the C++ AOT engine.
    integration/ANewRunTakesNothingAnEndedRunLeftTest.cpp
    integration/ANewRunTakesNothingAnEndedRunLeftAotTest.cpp
    integration/LateDataBindsOnFirstEntryTest.cpp
    integration/LateDataBindsOnFirstEntryAotTest.cpp
    integration/EventTypeNamesItsQueueTest.cpp
    integration/EventTypeNamesItsQueueAotTest.cpp
    integration/CancellingAnInvokeRaisesNothingTest.cpp
    integration/CancellingAnInvokeRaisesNothingAotTest.cpp
    integration/EveryInvocationOfASessionIsCancelledTest.cpp
    integration/AnInvokeLeftBeforeItStartsRaisesNothingTest.cpp
    integration/AnInvokeLeftBeforeItStartsRaisesNothingAotTest.cpp
    integration/ABadDonedataPairIsIgnoredTest.cpp
    integration/ABadDonedataPairIsIgnoredAotTest.cpp
    integration/ABadSendParamEndsItsBlockTest.cpp
    integration/ABadSendParamEndsItsBlockAotTest.cpp
    integration/APayloadRidesOnItsOwnEventTest.cpp
    integration/APayloadRidesOnItsOwnEventAotTest.cpp
    integration/AChildReplyArrivesWithoutATickTest.cpp
    integration/AChildReplyArrivesWithoutATickAotTest.cpp
    integration/AChildMaySendManyEventsInOneTickTest.cpp
    integration/AChildMaySendManyEventsInOneTickAotTest.cpp
    # docs/adr/0096: the same machine over a script engine double that fails
    # each step of establishing a session on request; a start it refuses
    # enters nothing, and a child it refuses leaves its parent no child.
    integration/AMachineWhoseScriptSessionFailsDoesNotStartAotTest.cpp
    integration/AnErrorInsideAForeachEndsItsBlockTest.cpp
    integration/AnErrorInsideAForeachEndsItsBlockAotTest.cpp
    integration/AnErrorEndsTheBlockItWasRaisedInTest.cpp
    integration/AnErrorEndsTheBlockItWasRaisedInAotTest.cpp
    integration/ABadInvokeArgumentIsReportedOnceTest.cpp
    integration/ABadInvokeArgumentIsReportedOnceAotTest.cpp
    integration/ABadSendArgumentDiscardsItsMessageTest.cpp
    integration/ABadSendArgumentDiscardsItsMessageAotTest.cpp
    integration/ADelayIsACss2TimeTest.cpp
    integration/ADelayIsACss2TimeAotTest.cpp
    integration/ASelfSentEventNamesItsOriginTest.cpp
    integration/ASelfSentEventNamesItsOriginAotTest.cpp
    integration/AnOriginIsTheAddressItsSenderPublishedTest.cpp
    integration/AnOriginIsTheAddressItsSenderPublishedAotTest.cpp
    integration/AnEventNoProcessorDeliveredHasNoOriginTest.cpp
    integration/AnEventNoProcessorDeliveredHasNoOriginAotTest.cpp
    integration/AHostNamesItsOriginInItsOwnTermsTest.cpp
    integration/AHostNamesItsOriginInItsOwnTermsAotTest.cpp
    integration/ASendContentExprIsThePayloadTest.cpp
    integration/ASendContentExprIsThePayloadAotTest.cpp
    integration/InlineContentIsReadByItsDataModelTest.cpp
    integration/InlineContentIsReadByItsDataModelAotTest.cpp
    integration/ASendReachesOnlyWhatItsTargetNamesTest.cpp
    integration/ASendReachesOnlyWhatItsTargetNamesAotTest.cpp
    integration/ADelayedSendReachesWhatItsTargetNamesTest.cpp
    integration/ADelayedSendReachesWhatItsTargetNamesAotTest.cpp
    integration/ADelayedHttpSendIsPostedWhenDueTest.cpp
    integration/ADelayedHttpSendIsPostedWhenDueAotTest.cpp
    integration/ATargetExpressionIsRoutedAsItsLiteralIsTest.cpp
    integration/ATargetExpressionIsRoutedAsItsLiteralIsAotTest.cpp
    integration/ASessionIsReachedByItsIdWrittenOrComputedTest.cpp
    integration/ASessionIsReachedByItsIdWrittenOrComputedAotTest.cpp
    integration/EventDataArrivesAsSentTest.cpp
    integration/EventDataArrivesAsSentAotTest.cpp
    integration/XmlDataIsADomTreeTest.cpp
    integration/XmlDataIsADomTreeAotTest.cpp
    integration/AiLoopAotTest.cpp
    integration/HostProcessorAotTest.cpp
    integration/DelayedHostSendAotTest.cpp
    integration/HostInvokerAotTest.cpp
    # docs/adr/0084, D4 and D6: the Interpreter's host processor door, and the
    # requests both engines hand the host, held to one table.
    integration/HostDoorTest.cpp
    integration/HostRequestTest.cpp
    integration/HostRequestAotTest.cpp
    # docs/adr/0084: what another thread has for the generated engine enters
    # through its inbox, while the owner runs macrosteps.
    integration/WhatAnotherThreadPostsEntersThroughTheInboxAotTest.cpp
    # docs/adr/0084, D8: the same for the Interpreter, whose owner is the thread
    # running its macrosteps; it reads inbox_probe.scxml as written.
    integration/WhatAnotherThreadPostsEntersThroughTheInboxTest.cpp
    # What a host's thread reads of the Interpreter's machine while the
    # scheduler's drives it; `cpp-thread-safe-suites` runs it under
    # ThreadSanitizer.
    integration/ARunIsReadWhileAnotherThreadDrivesItTest.cpp
    integration/NativeActionAotTest.cpp
    # NL→IR Item C1 Path A: the typed `_event.data` view read out of the data
    # wire every producer but the generated inject seam fills. A gate of its
    # own rather than a case in NativeActionAotTest, because what it measures
    # is the CARRIER, not the effect: the same guard, asked through both.
    integration/EventSchemaLiftedAotTest.cpp
    integration/ConfigurationEntryAotTest.cpp
    integration/ParallelCurrentStateAotTest.cpp
    integration/ParallelRegionRootExternalDomainTest.cpp
    integration/ParallelRegionRootExternalDomainAotTest.cpp
    integration/ParallelCompletionRaisesDoneStateTest.cpp
    integration/ParallelCompletionRaisesDoneStateAotTest.cpp
    integration/ParallelDoneStateIsDeliveredTest.cpp
    integration/ParallelDoneStateIsDeliveredAotTest.cpp
    integration/SendParamPayloadTest.cpp
    integration/SendParamPayloadAotTest.cpp
    integration/InvokeParamSeedsDeclaredChildDataTest.cpp
    integration/InvokeParamSeedsDeclaredChildDataAotTest.cpp
    # docs/adr/0098: a handed value is declared in place of the child's
    # top-level <data>, whose own value is then never evaluated.
    integration/AChildTakesAHandedValueInPlaceOfItsDataTest.cpp
    integration/AChildTakesAHandedValueInPlaceOfItsDataAotTest.cpp
    integration/InvokeParamErrorStartsTheChildTest.cpp
    integration/InvokeParamErrorStartsTheChildAotTest.cpp
    integration/EmptyFinalizeUpdatesTheLocationTest.cpp
    integration/EmptyFinalizeUpdatesTheLocationAotTest.cpp
    # §scxml-6.5: a <raise> and a <send> in a <finalize>, which the generated
    # backends refuse, run on the Interpreter.
    integration/AFinalizeRaisesAndSendsTest.cpp
    integration/HostEventReachesTheChildTest.cpp
    integration/HostEventReachesTheChildAotTest.cpp
    integration/SCXMLEventTest.cpp
    integration/ParallelStateIntegrationTest.cpp
    integration/SCXMLParallelParsingTest.cpp
    integration/ParallelStateEndToEndTest.cpp
    integration/SCXMLParallelComplianceTest.cpp
    integration/ParallelWithAHistoryChildCompletesTest.cpp
    integration/SCXMLForeachIntegrationTest.cpp
    integration/HistoryStateIntegrationTest.cpp
    integration/StaticCodegenIntegrationTest.cpp
    mocks/MockActionExecutor.cpp
    mocks/MockEventRaiser.cpp
)

# HTTP-related tests (Native builds only)
if(NOT EMSCRIPTEN)
    target_sources(integration_tests PRIVATE
        integration/EventSchedulingTest.cpp
        integration/AnUndeliveredHttpSendIsErrorCommunicationTest.cpp
        integration/HttpEventTargetTest.cpp
        integration/SimpleMockHttpServer.cpp
        w3c/W3CHttpTestServer.cpp
    )
endif()

add_dependencies(integration_tests sce_runtime)


target_include_directories(integration_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

# Interpreter-channel integration tests read the same canonical fixture the
# AOT channel compiles through `sce_generate_static_integration_test`, so
# both engines are held to one machine instead of two hand-kept copies.
target_compile_definitions(integration_tests
    PRIVATE
        SCE_PROJECT_ROOT="${CMAKE_SOURCE_DIR}"
        # The numbers ExternalChainIsBoundedTest and ExternalChainIsBoundedAotTest
        # are held to (ARCHITECTURE.md, "External-Event Budget"), the table every
        # engine's test of that document reads.
        SCE_EXTERNAL_EVENT_BUDGET_TABLE="${CMAKE_SOURCE_DIR}/tests/external_event_budget/budget_outcomes.json"
)



target_link_libraries(integration_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        GTest::gmock
        pthread
)




endif() # SCE_TEST_FAMILY_INTEGRATION

# The engine's own suites (test family `engine`).
if(SCE_TEST_FAMILY_ENGINE)

# ============================================================================
# 7. Model Layer Tests
# ============================================================================
add_executable(model_tests
    model/DataModelItemTest.cpp
)

add_dependencies(model_tests sce_runtime)


target_include_directories(model_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)



target_link_libraries(model_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
)



# ============================================================================
# 8. Concurrency and Deadlock Tests
# ============================================================================
add_executable(concurrency_tests
    concurrency/DeadlockReproductionTest.cpp
    concurrency/StdThreadDispatcherTest.cpp
    concurrency/AsyncStateMachineTest.cpp
    # Also in event_queue_thread_safety_tests below: here the queue takes no
    # lock, there it does, and a handler that uses the queue must work in both.
    concurrency/EventQueueManagerProcessAllTest.cpp
    mocks/MockEventRaiser.cpp
)

target_include_directories(concurrency_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/sce/src
        ${CMAKE_SOURCE_DIR}/tests
)

target_link_libraries(concurrency_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        GTest::gmock
        pthread
)

# ============================================================================
# 8a. Qt Dispatcher Tests (Optional - requires SCE_DISPATCHER_QT)
# ============================================================================
if(SCE_DISPATCHER_QT)
    # Find Qt for test file (uses Qt headers directly)
    find_package(Qt6 COMPONENTS Core QUIET)
    if(NOT Qt6_FOUND)
        find_package(Qt5 COMPONENTS Core REQUIRED)
        set(QT_TEST_LIBRARIES Qt5::Core)
    else()
        set(QT_TEST_LIBRARIES Qt6::Core)
    endif()

    add_executable(qt_dispatcher_tests
        concurrency/QtDispatcherTest.cpp
    )

    target_include_directories(qt_dispatcher_tests
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
    )

    target_link_libraries(qt_dispatcher_tests
        PRIVATE
            sce_qt_dispatcher
            ${QT_TEST_LIBRARIES}
            GTest::gtest_main
            pthread
    )

    apply_sce_test_policies(qt_dispatcher_tests)

    add_test(NAME QtDispatcherTests COMMAND qt_dispatcher_tests)
    list(APPEND SCE_TEST_TARGETS qt_dispatcher_tests)
    message(STATUS "SCE Tests: Qt dispatcher tests enabled")
endif()

# ============================================================================
# 8b. GLib Dispatcher Tests (Optional - requires SCE_DISPATCHER_GLIB)
# ============================================================================
if(SCE_DISPATCHER_GLIB)
    add_executable(glib_dispatcher_tests
        concurrency/GLibDispatcherTest.cpp
    )

    target_include_directories(glib_dispatcher_tests
        PRIVATE
            ${CMAKE_SOURCE_DIR}
            ${CMAKE_SOURCE_DIR}/sce/include
            ${CMAKE_SOURCE_DIR}/tests
            ${GLIB_INCLUDE_DIRS}
    )

    target_link_libraries(glib_dispatcher_tests
        PRIVATE
            sce_glib_dispatcher
            GTest::gtest_main
            pthread
    )

    apply_sce_test_policies(glib_dispatcher_tests)

    add_test(NAME GLibDispatcherTests COMMAND glib_dispatcher_tests)
    list(APPEND SCE_TEST_TARGETS glib_dispatcher_tests)
    message(STATUS "SCE Tests: GLib dispatcher tests enabled")
endif()

# ============================================================================
# 9. TXML Converter Tests (W3C SCXML Compliance Testing)
# ============================================================================
add_executable(txml_converter_tests
    w3c/TXMLConverterTest.cpp
    w3c/impl/TXMLConverter.cpp
)

target_include_directories(txml_converter_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
)



target_link_libraries(txml_converter_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)



add_dependencies(txml_converter_tests sce_runtime)


endif() # SCE_TEST_FAMILY_ENGINE

# ============================================================================
# The event queue built thread-safe (test family `thread_safe`)
# ============================================================================
# EventQueueManager (sce/include/core/EventQueueManager.h) takes its lock only
# where SCE_THREAD_SAFE is defined, and a tree configured with
# -DSCE_THREAD_SAFE=ON makes that definition PUBLIC on sce_base. The cases race
# the queue from many threads, so they mean something only in such a tree: the
# program is declared there alone, takes the definition from sce_base as any
# program of that configuration does, and its source refuses to compile without
# it. Every other tree configures the option OFF; `scripts/gate cpp-thread-safe`
# configures it ON, under ThreadSanitizer, and runs this program.
#
# The cases of processAll whose handler uses the queue it drains are compiled
# here too (and in concurrency_tests, where the queue takes no lock): with the
# lock, a drain that kept it while the handler ran waited on itself.
if(SCE_THREAD_SAFE AND SCE_TEST_FAMILY_THREAD_SAFE)
    add_executable(event_queue_thread_safety_tests
        concurrency/EventQueueManagerThreadSafetyTest.cpp
        concurrency/EventQueueManagerProcessAllTest.cpp
    )

    target_link_libraries(event_queue_thread_safety_tests
        PRIVATE
            sce_base
            GTest::gtest_main
            Threads::Threads
    )

    apply_sce_test_policies(event_queue_thread_safety_tests)

    add_test(NAME EventQueueManagerThreadSafetyTests COMMAND event_queue_thread_safety_tests)
    # Twenty threads raising and popping a thousand events each, under the
    # ThreadSanitizer the gate builds the tree with, which runs a program
    # several times slower.
    set_tests_properties(EventQueueManagerThreadSafetyTests PROPERTIES TIMEOUT 300)
endif()

# ============================================================================
# 9. W3C SCXML Compliance Tests - Native and WASM
# ============================================================================
# The W3C runner and the interactive suite, with the registry and machines
# they are built from, are declared in w3c/W3CPrograms.cmake: the tree without
# threads (build_wasm_web) declares them too, to run the host-driven engine
# the browser runs, so they are one file both trees include (test family
# `w3c`, cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_W3C)
    include(${CMAKE_CURRENT_SOURCE_DIR}/w3c/W3CPrograms.cmake)
endif()

# Test family `integration` (cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_INTEGRATION)

# The integration fixtures, the machines integration_tests compiles beside them,
# and the feature-conformance programs. Declared under Emscripten as natively:
# integration_tests is one of the engine's suites, which the emscripten tree
# builds and runs under Node (`cpp-suite-wasm`), and its AOT sources include
# these machines. They were fenced to native builds once, which left
# integration_tests declared under Emscripten without the machines it compiles.
#
# Output directory for generated static integration-fixture code. Distinct
# from STATIC_W3C_OUTPUT_DIR so the build system treats W3C and integration
# trees as separate §6.2.6 drift contexts.
set(STATIC_INTEGRATION_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/integration_static_generated")

# Parallel CMake function for integration fixtures
# (`integration_resources/<stem>/<stem>.scxml` → `<output>/<stem>_sm.h` and its saved unit).
include(${CMAKE_SOURCE_DIR}/cmake/SCEStaticIntegrationFixture.cmake)

# Initialize integration-fixture header accumulator. sce_generate_static_integration_test
# appends to this in parent scope; the integration_tests target then DEPENDS on it.
set(GENERATED_INTEGRATION_HEADERS "")

# Integration fixtures.
# Build-time generation only (no committed tree); the build itself is the
# §6.2.6 freshness invariant.
sce_generate_static_integration_test(donedata_local_invoke ${STATIC_INTEGRATION_OUTPUT_DIR})

sce_generate_static_integration_test(autoforward_event_fields ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10 + 3.12.1: `_event.name` is the name an event arrived under, and
# a transition on `request` takes `request.new` whether or not the document
# writes it. The IRP corpus never reads a name the document does not write.
sce_generate_static_integration_test(an_event_keeps_the_name_it_was_sent_under ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.12.1 + 5.10: a `<send eventexpr>` computes its event's name, so the
# document cannot have written it; a transition on `request` takes `request.new`,
# `*` takes the rest, and `_event.name` is the whole name — over the external and
# the internal queue, now and after a delay.
#
# This document declares its transitions as constant data
# (`sce:transition-table="emit"`): nothing here reads the table, and the build of
# this channel is what proves it compiles. Its wildcard transitions and its
# several events are the shapes of an entry that has no single id.
sce_generate_static_integration_test(a_computed_event_name_is_matched_like_any_other ${STATIC_INTEGRATION_OUTPUT_DIR})

# SCE Accepted Subset 2.21: a document that declares its transition function
# (`sce:transition-function="emit"`) is generated with a header of its own
# beside the machine, `<stem>_transition_function.h`, which the plan names and
# this command produces. The drivers hold the machine, and the Interpreter
# running the same document, to that function on every (state, event) pair:
# the selection the generator made at build time and the one each engine makes
# at run time are one fact. A flat cycle, and a nested lifecycle that reaches
# every selection rule the function is computed by.
sce_generate_static_integration_test(flat_lifecycle ${STATIC_INTEGRATION_OUTPUT_DIR})
sce_generate_static_integration_test(nested_lifecycle ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML C.1: `_event.origin` must be the sender's published
# `_ioprocessors` location, and that location must be a usable <send>
# target. Test336 and test350 both send to the session they already are, so
# the corpus never puts a second session on the other end.
sce_generate_static_integration_test(event_origin_is_a_location ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10: `_sessionid` names the session, so two live sessions carry
# two ids. C.1.1 derives the published address from that id, which is what
# makes one shared id a routing defect and not a cosmetic one. The corpus
# runs one session per test and cannot ask.
sce_generate_static_integration_test(session_ids_are_distinct ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: Appendix D `mainEventLoop` forwards every event dequeued from
# the external queue to each autoforward child and excludes only the cancel
# event, and §6.4.2 puts `done.invoke.<id>` on that queue. Two concurrent
# invokes are what it takes to observe the forward, which is why no IRP test
# covers it.
sce_generate_static_integration_test(autoforward_done_invoke ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: the negative half of the same loop. The internal drain has
# no forwarding step, so `error.execution` (§6.2, unsupported `<send>` type)
# must never reach an autoforward child — excluded by the queue it was
# raised onto, not by a filter that recognises its name.
sce_generate_static_integration_test(autoforward_internal_queue ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: *where* in the loop the forward happens. Appendix D puts it
# one statement after `externalQueue.dequeue()`, and §6.4.2 in prose "at the
# point at which it removes it from the external event queue". The two
# fixtures above are blind to this by construction — queue order alone cannot
# tell the enqueue from the dequeue, so the parent marks the child directly
# with `<send target="#_inv_probe">` from inside a transition body.
sce_generate_static_integration_test(autoforward_dequeue_point ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML Appendix D: *when* the invokes start relative to the external
# dequeue. `mainEventLoop` completes the macrostep on eventless and internal
# transitions alone, runs `invoke(inv)`, and only then reaches
# `externalQueue.dequeue()`. The fixture above cannot see this axis — its
# child opens the exchange, so it is alive before anything is queued; here the
# parent queues for itself in `<onentry>` and the child starts second.
sce_generate_static_integration_test(invoke_precedes_external_dequeue ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML Appendix D: the same order, reached mid-run. `statesToInvoke` is
# filled by `enterStates` inside `microstep`, so a state entered by an external
# event's transition arms an invoke that must start before the next event is
# dequeued. The fixture above enters its invoking state at initialization and
# cannot see an engine that drains the external queue to exhaustion per step.
sce_generate_static_integration_test(invoke_precedes_dequeue_midrun ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.1.2: an event no transition matches is discarded, and the host
# that fed it in can find out. A self transition, a targetless internal
# transition and a discard all leave the configuration alone, so the outcome is
# not derivable from any other accessor — the Interpreter has reported it all
# along and the generated engines were silent.
sce_generate_static_integration_test(discarded_event_is_observable ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML B.2.8.1: the clause's third reading — "otherwise" the content
# becomes a space-normalized string — is a fallback, and a fallback is where a
# belief leaves the system quietly. A host that built `{"done":true}` and got
# `{"done":` past a truncation sees the document evaluate `_event.data.done`,
# find nothing, and take exactly the transition it would have taken had the
# field been legitimately absent. The clause mandates the fallback and says
# nothing about telling anyone; this fixture is what the engines say instead.
sce_generate_static_integration_test(undecodable_payload_is_reported ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.13 + Appendix D: a machine that reached a top-level final state
# has exited the interpreter, so an event handed to it afterwards is refused.
# The refusal is the clause; the silence around it is what left a consumer
# rewriting a guard four times for an event the engine never looked at.
sce_generate_static_integration_test(unseen_event_is_reported ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.3: typed readers of `<data>` ids that are keywords or no
# identifier in some backend. C++ has no escape for a keyword, so `auto` gets
# no reader in any backend, and `screen-rules` — which used to be emitted as
# the name `screen-rules()` — reads as `screen_rules()`.
sce_generate_static_integration_test(typed_reader_names ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.12.2: the processor raises its own failures as `error.*` on the
# internal queue, and the clause says they are ignored when nothing matches
# them. Ignoring them is the clause; being unable to say it happened is not —
# and the party that cannot see it is the host, which never wrote the document.
# The sibling above stops at the external queue because an author's unmatched
# `<raise>` has both ends inside the document; an error event's sender is the
# engine, so that reasoning does not reach it.
sce_generate_static_integration_test(unhandled_error_is_observable ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.12.2 again, from the other side: the clause bounds what happens
# to an error nobody answers, and says nothing about one that IS answered by a
# handler failing the same way every time. The failure raises the error, the
# same transition answers it, and the drain never empties — measured
# 2026-08-19 at 37,000 links a second with the configuration unmoved, which an
# unattended supervisor reads as a healthy idle machine.
sce_generate_static_integration_test(error_cascade_is_bounded ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.13: a macrostep is a chain of microsteps ending where nothing is
# enabled by NULL, and Appendix D's Principles and Constraints say that chain
# need not exist ("A macrostep may not [terminate] ... This is currently
# allowed"). The ceiling is this engine declining a document the specification
# permits, so the decline is published rather than logged — and the fixture's
# bounded chain is exactly the ceiling's length, which is where the AOT
# engine's own off-by-one used to call `stop()` on a document that had already
# settled.
sce_generate_static_integration_test(eventless_macrostep_is_bounded ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.13 from the other branch of the same inner loop: a macrostep ends
# where nothing is enabled by NULL AND the internal queue is empty, so a
# `<raise>` answered by a transition that raises again never reaches either
# condition. The eventless ceiling did nothing for that document — the queue
# drain had no budget at all — and neither C++ engine returned from it.
sce_generate_static_integration_test(internal_chain_is_bounded ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML Appendix D's inner loop returns to `selectEventlessTransitions()`
# after every microstep and drains the internal queue there, without asking
# whether the microstep moved the machine — W3C SCXML 3.13 defines a transition
# with no `target` as one that exits and enters nothing and runs its content in
# place. Both C++ engines used to end the macrostep at such a transition, so the
# chain its content enabled was never walked and the host was handed a
# configuration the clause says is not stable.
sce_generate_static_integration_test(targetless_transition_completes_macrostep ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2 + 6.3: `<cancel>` drops a delayed `<send>` that has not been
# dispatched, and a host that ticks after two fire times have passed must still
# see them dispatched one macrostep apart. Draining the scheduler queue to
# exhaustion first makes the later entry undroppable before the earlier one's
# transitions have run, so the cancel executes against a queue the event has
# already left.
sce_generate_static_integration_test(late_tick_honours_cancel ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: a child session's `<send delay>` is a deadline of the machine
# that invoked it, because the parent is what ticks its children — so the answer
# to "when do I next need a tick?" has to count the child's timers. The fixture
# sits beside its AOT driver rather than under `integration_resources/` for the
# reason `tools/codegen/trees/rust-integration.toml` states:
# C11 and the C++ Interpreter expose no such query, so a stem there would
# commit to channels with nothing to assert. It has an inline `<invoke>`, so it
# is generated through this function (which declares the child's files) rather
# than `sce_add_state_machine`.
sce_generate_static_integration_test(a_child_timer_is_a_deadline_of_its_parent ${STATIC_INTEGRATION_OUTPUT_DIR}
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/a_child_timer_is_a_deadline_of_its_parent.scxml)

# A machine that answers an event by sending itself the next one never lets the
# external queue empty, and every macrostep of it ends, so the microstep ceiling
# never applies: the host call that drained it did not return. The fixture holds
# every engine to one budget on external events (ARCHITECTURE.md "External-Event
# Budget"). It sits beside its drivers rather than under `integration_resources/`
# for the reason `tools/codegen/trees/rust-integration.toml` states.
sce_generate_static_integration_test(external_chain_is_bounded ${STATIC_INTEGRATION_OUTPUT_DIR}
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/external_chain_is_bounded.scxml)

# docs/adr/0132: a run that ended leaves nothing for the next run its machine
# starts: no event it raised, no delayed send it armed, no budget it spent. The
# fixture sits beside its two C++ drivers rather than under
# integration_resources/: the Rust, Go, Kotlin, Python and Swift engines hold the
# same contract in their runtime suites over machines written by hand, and the
# C11 engine clears its whole machine at each start.
sce_generate_static_integration_test(a_new_run_takes_nothing_an_ended_run_left ${STATIC_INTEGRATION_OUTPUT_DIR}
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/a_new_run_takes_nothing_an_ended_run_left.scxml)

# W3C SCXML 3.12.1: `wild`, `wild.` and `wild.*` are "functionally equivalent",
# and a bare `.*` is an empty token prefix that matches every event. Each case
# is positive polarity because the four W3C documents that write a bare `.*`
# write it as a catch-all to fail, which an engine matching nothing on `.*`
# passes by never taking the transition it must not take.
sce_generate_static_integration_test(event_descriptor_spellings_agree ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.12.1 + 3.13: a wildcard matches every event and changes nothing
# else — its `cond` still decides whether it is enabled, and an internal one
# targeting a descendant of its compound source still does not exit that
# source. No W3C document writes a wildcard with either.
sce_generate_static_integration_test(wildcard_in_document_order ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.7: a `<final>` nested inside a compound state completes that
# state, not the session — Appendix D `enterStates` ends the session only when
# the final's parent is the `<scxml>` element. The fixture rests in the nested
# final so the completion predicate is sampled while the machine is still live.
sce_generate_static_integration_test(nested_final_not_terminal ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.4: one event can enable a transition in more than one region of a
# `<parallel>`, and every such region takes its own in the same microstep. Both
# engines reach a transition's domain through the same shared helper, so the
# fixture is asymmetric on purpose: one region's transition on the event is an
# external self-transition, whose domain Appendix D resolves through `findLCCA`
# over `getProperAncestors` — candidates that never include the state itself.
# Answering with the state left `computeExitSet`'s climb without a stopping
# point, so the exit set reached the enclosing `<parallel>` and preempted the
# other region. The fixture's own guard, not the harness, decides the verdict:
# `settled` is reachable only once both regions' assignments have run.
sce_generate_static_integration_test(parallel_regions_take_own_transitions ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.4, the axis after the one above: a region that took an external
# self-transition still holds an atomic state, so it answers the NEXT event.
# The two are separate fixtures because the sibling's question can be answered
# correctly by a configuration that is already broken — measured 2026-08-14,
# the sibling's whole driver stays green under the defect
# `parallel_microstep_owns_exit_and_entry.cases` restores. What differs is
# which region the engine's current-state pointer rests in: re-exiting a leaf
# the microstep has already moved OUT of is harmless, and re-exiting one it
# just RE-ENTERED is the loss. So the self-transitioning region is first in
# document order here, and second there.
sce_generate_static_integration_test(parallel_self_transition_keeps_its_leaf ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.3 + Appendix D: a compound state entered only because the target
# lies inside it takes no default initial child. Appendix D asks that as two
# functions — `addDescendantStatesToEnter` for the target,
# `addAncestorStatesToEnter` for the states between it and the LCCA — and an
# engine with one entry function answers both with the first, leaving two
# children of one compound state active. The fixture carries a `<parallel>` it
# never uses because that block is emitted only for machines that have one;
# measured 2026-08-15, the same document without it passes while the defect is
# still in the templates.
sce_generate_static_integration_test(ancestor_entry_is_not_default_entry ${STATIC_INTEGRATION_OUTPUT_DIR})

# Appendix D as docs/adr/0191 amends it: a state is entered only where it is
# not active. computeEntrySet enters the ancestors of a transition's targets
# that are not active, up to the scxml element, and what a history stands for
# with its ancestors that are not active. Each fixture is a chart on which the
# recommendation as written enters an active state or leaves a parallel state
# out below its active region, and counts each state's entries.
sce_generate_static_integration_test(single_region_deep_history ${STATIC_INTEGRATION_OUTPUT_DIR})
sce_generate_static_integration_test(history_below_domain ${STATIC_INTEGRATION_OUTPUT_DIR})
sce_generate_static_integration_test(history_chain_below_domain ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML Appendix D exitStates: a state leaves the configuration AFTER its
# own <onexit> — onexit, cancelInvoke, configuration.delete(s). The handlers
# record what In() answered while they ran; the configuration after the
# microstep is the same whatever order an engine used.
sce_generate_static_integration_test(onexit_runs_before_the_state_leaves ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML Appendix D exitInterpreter: a run ends by exiting every state it is
# still in — at a top-level <final> after a step, and on stop() — innermost
# first, leaving the configuration empty. The handlers record what ran.
sce_generate_static_integration_test(the_run_ends_by_exiting_every_state ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.3 / Appendix D enterStates, late binding: a state's <data> is
# bound on its FIRST entry only. The state is entered twice with its value
# changed in between; its <onentry> records what it saw each time.
sce_generate_static_integration_test(late_data_binds_on_first_entry ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10.1: `_event.type` names the queue an event was taken from. An
# external event is queued ahead of two internal ones; each records its type.
sce_generate_static_integration_test(event_type_names_its_queue ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: cancelling an invocation raises no event in the invoking
# session. Leaving `p` cancels a child that never ends; the next state counts
# any `cancel.invoke` that reaches it.
sce_generate_static_integration_test(cancelling_an_invoke_raises_nothing ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: an invoke whose state leaves within its macrostep is never
# attempted. The only invoke is one no processor runs, so an attempt would
# raise §6.4.1 error.execution; the next state counts any that arrives.
sce_generate_static_integration_test(an_invoke_left_before_it_starts_raises_nothing ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.7: a <donedata> pair that cannot be evaluated raises
# error.execution and is ignored; done.state.<parent> and the <parallel>'s
# done event are raised all the same, carrying the pairs that survive.
sce_generate_static_integration_test(a_bad_donedata_pair_is_ignored ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.7.1 + 4.9: a <send> whose <param> cannot be read raises
# error.execution and goes without that pair, and the error ends its block.
sce_generate_static_integration_test(a_bad_send_param_ends_its_block ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10 + 6.2: a <send>'s payload is the data of the event it sends,
# and a data-less event dequeued before it carries none.
sce_generate_static_integration_test(a_payload_rides_on_its_own_event ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML C.1: an event a session sends to itself names its origin — now
# and after a delay — and a target that evaluates to nothing reaches no one.
sce_generate_static_integration_test(a_self_sent_event_names_its_origin ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10.1 + C.1 (docs/adr/0090): the origin of an event the SCXML
# processor delivers is its sender's published location on every route, and a
# reply to it arrives; an event no processor delivered has none; a host names
# the origin of what it delivers in its own terms. The last two are built with
# the host types their drivers register.
sce_generate_static_integration_test(an_origin_is_the_address_its_sender_published ${STATIC_INTEGRATION_OUTPUT_DIR})
sce_generate_static_integration_test(an_event_no_processor_delivered_has_no_origin ${STATIC_INTEGRATION_OUTPUT_DIR}
    HOST_PROCESSOR x-sce-host)
sce_generate_static_integration_test(a_host_names_its_origin_in_its_own_terms ${STATIC_INTEGRATION_OUTPUT_DIR}
    HOST_INVOKER x-sce-host)

# W3C SCXML 5.6.2: a <send>'s <content expr> is its payload as a value, and one
# that fails sends '' and ends the block.
sce_generate_static_integration_test(a_send_content_expr_is_the_payload ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML B.2: inline <content> text is the value its data model reads it as
# — a <send>'s `21` the number under ECMAScript, a <donedata>'s XML a
# document — from a child that needs no script engine, where the reading used
# to follow from the engine instead.
sce_generate_static_integration_test(inline_content_is_read_by_its_data_model ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.4 + B.2: <assign location="v" expr="_event.data"/> leaves the
# DOM a <send>'s XML <content> arrived as in `v`, and in a member path too:
# the engine runs the assignment, so the value never leaves it.
sce_generate_static_integration_test(an_assignment_keeps_the_document_it_is_given ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2 + 6.4 + C.1: a <send> reaches what its target names and carries
# its payload there; a target that names nothing is reported.
sce_generate_static_integration_test(a_send_reaches_only_what_its_target_names ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2 + 6.4 + C.1: a delay postpones a <send>, it does not change
# where the send goes; a target gone when the delay elapses is reported.
sce_generate_static_integration_test(a_delayed_send_reaches_what_its_target_names ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2.4 + C.2: a delay is a property of the send, not of the
# processor it names — a delayed BasicHTTP send is POSTed when due, and
# <cancel> reaches it while it waits.
sce_generate_static_integration_test(a_delayed_http_send_is_posted_when_due ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2.4 + C.1: a targetexpr is routed as the same value written in
# target is, at once or after a delay.
sce_generate_static_integration_test(a_target_expression_is_routed_as_its_literal_is ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML C.1: a session is reached by its id, written or computed, when it is
# the sender, its parent or a running child, and by nothing else.
sce_generate_static_integration_test(a_session_is_reached_by_its_id_written_or_computed ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: an invoked child's replies reach the parent's external queue
# when sent, ahead of the host's later events, with no clock advanced.
sce_generate_static_integration_test(a_child_reply_arrives_without_a_tick ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4: every event an invoked child sends to `#_parent` reaches the
# parent, however many it sends before the parent next takes one.
sce_generate_static_integration_test(a_child_may_send_many_events_in_one_tick ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 4.9 + 4.6: an error raised inside a <foreach> body ends the block
# that contains the <foreach> — in <onentry> and in transition content — and
# it is the only error that element's failure raises.
sce_generate_static_integration_test(an_error_inside_a_foreach_ends_its_block ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 4.9: an error ends the block it was raised in — whichever element
# raised it — and no other block; a nested <foreach> keeps its own collection.
sce_generate_static_integration_test(an_error_ends_the_block_it_was_raised_in ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.7.1 + 6.4: a <param> of an <invoke> that cannot be read costs
# error.execution and its pair, and the child still starts; a namelist that
# cannot be read ends the element with one error and no child.
sce_generate_static_integration_test(a_bad_invoke_argument_is_reported_once ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2 + 4.9: a <send> whose own argument (namelist, eventexpr,
# targetexpr, delayexpr, idlocation, typeexpr) cannot be evaluated raises
# error.execution, discards the message, and ends its block.
sce_generate_static_integration_test(a_bad_send_argument_discards_its_message ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2: a <send> delay is read as one CSS2 time (ARCHITECTURE.md,
# "Durations") — a bare number, static or computed, is the argument error, and
# two valid delays arrive in the order exact decimal gives them.
sce_generate_static_integration_test(a_delay_is_a_css2_time ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.10 + B.2: the payload a HOST hands the machine has to reach the
# datamodel as a value. `raiseExternalEvent(name, data)` and
# `processEvent(event, metadata)` both take one, and until this fixture every
# caller in the repository passed the empty string — so the boundary an
# embedder calls was measured by nothing on any channel, while the payload
# paths the W3C suite does cover all originate inside the document and are
# lowered separately.
sce_generate_static_integration_test(event_data_arrives_as_sent ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML B.2: a `<data>` element's XML content is "the corresponding DOM
# structure" the appendix asks for, and a document walks it with DOM Level 1
# Core's vocabulary. Measured 2026-08-18, every backend supplied three methods
# instead — the two the W3C IRP suite reads plus a non-standard `getTagName` —
# so `doc.tagName`, `doc.firstChild` and `doc.childNodes.length` answered nil on
# all seven channels with the whole suite green. The per-binding tests measure
# the engines directly; this fixture is what asks whether a DOCUMENT reaches
# them, through the generated `<data>` initializer and the lowered guards.
sce_generate_static_integration_test(xml_data_is_a_dom_tree ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.4 + 3.7: a `<parallel>` completes when every region has reached a
# `<final>`, and that raises `done.state.<parallel>`. A parallel owns no
# `<final>` directly — the regions do — so a rule that registers the event by
# walking from a final to its parent never reaches it, while the C++ and C11
# emitters raise it anyway from the grandparent. The result was generated code
# naming an undeclared enumerator, which `check` cannot see because acceptance
# is decided before anything is compiled. Registering the fixture here is what
# turns that into a build failure.
sce_generate_static_integration_test(parallel_completion_raises_done_state ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 3.4 + 3.7, the other half: declared is not delivered. The fixture
# above cannot listen for `done.state.run` — a transition's `event` attribute
# is itself a registration site, so a listener there would register the event
# no matter what the `<final>` walk does and leave that fixture unable to fail.
# What it proves is therefore that the enumeration DECLARES the event, which
# the build proves by compiling.
#
# A backend that names the enumerator and never raises it, or raises it into a
# queue nothing selects from, compiles clean and passes there. This fixture
# listens, and its verdict is a top-level `<final>` the completion event alone
# can reach.
sce_generate_static_integration_test(parallel_done_state_is_delivered ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4.1: an `<invoke>` whose `type` names no processor this platform
# implements is valid SCXML that must raise `error.execution` — not a document
# to reject at build time. AOT used to drop such an `<invoke>` from the model
# entirely, so there was no observable at all where the Interpreter had one;
# the fixture rests in `probe` if any backend still does. It has no child:
# §6.4.1 classification happens on `type` alone, before any child document
# would be resolved, so codegen emits none here.
sce_generate_static_integration_test(invoke_unsupported_type ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4.3: an `<invoke>` naming its target through an expression must
# evaluate that expression at invoke-fire time and raise `error.execution`
# when it cannot. Separate from whether the evaluated string selects the child
# — it does not on this path (docs/SCE_ACCEPTED_SUBSET.md §2.13) — which is
# exactly why the fixture is built on the FAILURE: a successful evaluation is
# indistinguishable from no evaluation once the stub child answers.
sce_generate_static_integration_test(invoke_expression_failure_is_reported
    ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4.3: the value a `srcexpr` computes selects the child, out of
# the set `sce:candidates` declares. The two candidates announce themselves
# differently, so a machine that ran the wrong one — or ran a stub and
# ignored the value — reaches `fail` instead of `pass`. Its children are those
# candidates rather than a hybrid stub: with a set declared there is no stub to
# generate.
sce_generate_static_integration_test(invoke_candidate_selects_the_child
    ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.4.1 + 6.4.3: a hybrid invoke's `<param>`s and `namelist` reach
# the chosen candidate exactly as a static invoke's reach its child — filtered
# by THAT candidate's `<data>`, which is why the two candidates declare
# different names.
sce_generate_static_integration_test(a_hybrid_invoke_carries_its_arguments
    ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 5.5 + 6.3.1: donedata rides `done.invoke.<id>` wherever the child
# reaches its final state, not only where it finalises during start-up. The
# `donedata_local_invoke` fixture pins the payload shapes on a child that is
# already final at invoke time and is blind to this; here the child answers an
# event first and reaches `<final>` two macrosteps in.
sce_generate_static_integration_test(donedata_late_completion ${STATIC_INTEGRATION_OUTPUT_DIR})

# W3C SCXML 6.2: a `<send>` carries its `<param>` payload on both the paths
# that had no runtime witness — from a `datamodel="null"` child (which needs
# no script engine, so param emission must be judged per send rather than per
# machine) and to `#_internal` (whose raise used to take no event data). The
# two land in distinct final states so a failure names the path.
sce_generate_static_integration_test(send_param_payload ${STATIC_INTEGRATION_OUTPUT_DIR})

# §scxml-6.4.3: an `<invoke>` `<param>` gives a declared `<data>` of the
# invoked session the value the INVOKING session produced, and a name that
# matches no top-level `<data>` there is not added at all. The W3C IRP param
# surface passes literals only, which evaluate the same in either data model,
# so the four phases here are what separate "the parent evaluated this" from
# "the child evaluated this text".
sce_generate_static_integration_test(invoke_param_seeds_declared_child_data ${STATIC_INTEGRATION_OUTPUT_DIR})

# §scxml-6.4 (docs/adr/0098): the value a child is handed is the initial value
# of its top-level <data> of that name, in place of its own, whose expr is then
# never evaluated; a state's <data>, early- or late-bound, and an undeclared
# name take none; an object arrives whole; the child's <script>, first
# <onentry> and first macrostep read the handed values.
sce_generate_static_integration_test(a_child_takes_a_handed_value_in_place_of_its_data ${STATIC_INTEGRATION_OUTPUT_DIR})

# §scxml-5.7.1 under §scxml-6.4: a `<param>` of an `<invoke>` whose expression
# will not evaluate. Two clauses meet — 6.4.2 terminates the element when "the
# evaluation of its arguments produces an error", 5.7.1 reports the failure and
# ignores the name and value — and 5.7.1 governs, because it delegates only the
# SUCCESSFUL name and value to the context and names `<invoke>` in that
# sentence. No IRP document asks it here: test343 settles the same clause from
# the `<donedata>` side and nothing reaches the invoke context, which is why
# five channels were silent and one cancelled the whole invoke.
sce_generate_static_integration_test(invoke_param_error_starts_the_child ${STATIC_INTEGRATION_OUTPUT_DIR})

# §scxml-6.5.2: an EMPTY `<finalize>` means the automatic data-model update —
# "for each item in the 'namelist' attribute and each such <param> element,
# the Processor MUST update the corresponding location as if by <assign>" —
# and an absent one means the opposite: "the automatic update does not take
# place if the <finalize> element is absent as opposed to empty". The corpus
# holds two `<finalize>` documents (W3C 233/234) and zero empty ones, so the
# clause had no witness; it had no implementation either, because
# `finalize_content` is one string and an empty element was indistinguishable
# from a missing one.
sce_generate_static_integration_test(empty_finalize_updates_the_location ${STATIC_INTEGRATION_OUTPUT_DIR})

# §scxml-D-mainEventLoop: the preliminary `<finalize>` / autoforward step is
# owed to the external event, not to the queue it arrived on. This engine has
# a second door — `processEvent()` hands an event straight to transition
# selection — and the four sibling `autoforward_*` stems only ever drive it
# through the drain, so none of them can see a step that runs at one door and
# not the other.
sce_generate_static_integration_test(host_event_reaches_the_child ${STATIC_INTEGRATION_OUTPUT_DIR})

# Every fixture registered above is declared here, after its plan and every
# other one were asked of the generator in one batch
# (cmake/SCEStaticIntegrationFixture.cmake). A fixture registered below this
# line is refused.
sce_declare_registered_static_integration_tests()

# Wire the integration headers + include path into the integration_tests
# target now that `sce_declare_registered_static_integration_tests` has populated
# GENERATED_INTEGRATION_HEADERS in this scope. The target itself was
# defined earlier (around the "Integration Tests" section), but its
# generated-source dependencies must be appended after the build-time
# headers are known so Ninja schedules codegen before compilation.
target_sources(integration_tests PRIVATE ${GENERATED_INTEGRATION_HEADERS})
target_include_directories(integration_tests PRIVATE ${STATIC_INTEGRATION_OUTPUT_DIR})

# docs/adr/0115, D4 and D8: the machine of a_computed_event_name_is_matched_like_any_other
# built with its trace port on (SCE_TRACE_PORT=1), which integration_tests builds
# with nothing set. The driver sets a port and a transition observer and holds the
# steps the port is told to the document: a start, an event step per transition off
# the queue its event came by, under the name it was sent under, and a stop; and
# the transitions those steps took to the ones the observer is told. The W3C
# documents docs/formal has models of take no external event, so this program is
# the one that holds the external step. Its own program: the switch changes the
# machine's engine, so the machine is compiled with it on in no program that also
# compiles it with it off.
set(_trace_port_headers ${GENERATED_INTEGRATION_HEADERS})
list(FILTER _trace_port_headers INCLUDE REGEX "/a_computed_event_name_is_matched_like_any_other[^/]*$")
add_executable(integration_trace_port_tests
    integration/ATracedRunTellsEachStepItTakesAotTest.cpp
    ${_trace_port_headers}
)
target_include_directories(integration_trace_port_tests
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
        ${CMAKE_SOURCE_DIR}/tests
        ${STATIC_INTEGRATION_OUTPUT_DIR}
)
target_compile_definitions(integration_trace_port_tests PRIVATE SCE_TRACE_PORT=1)
target_link_libraries(integration_trace_port_tests
    PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
)
apply_sce_test_policies(integration_trace_port_tests)
add_test(NAME IntegrationTracePort COMMAND integration_trace_port_tests)
set_tests_properties(IntegrationTracePort PROPERTIES TIMEOUT 60)

# The AI supervision loop is the one integration fixture whose canonical
# document lives under `examples/` rather than `integration_resources/`, so it
# is generated directly rather than through
# `sce_generate_static_integration_test`. That is deliberate on both counts.
#
# It stays an example because its value is being readable: it is the worked
# answer to "what does a statechart supervising a long-running session look
# like", and a reader finds it under examples/. And it stays out of the stem
# contract in docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md because that contract
# commits a fixture to all seven backend channels off ONE canonical document,
# while this document is deliberately asked in two channels only — here and
# `backends/rust/tests/tests/ai_loop.rs`. Two engines are what the clauses need
# (a topology change only one of them honours fails on the other); committing
# generated trees for the other five would advertise coverage nobody asked for.
#
# Why the assertions are here and not in the example's own driver: the driver
# checks the OUTCOME of four scripted runs, and an outcome cannot see a
# configuration. Measured 2026-08-13 — deleting the shared history filter
# outright left all four of its scenarios green. The per-clause questions are
# about configurations, so they live with the rest of the integration suite.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/examples/ai_loop/ai_loop.scxml
    HOST_PROCESSOR x-sce-host
)

# §scxml-6.2.5: the host-served Event I/O Processor, compiled for C++ with the
# same declaration `tools/codegen/trees/rust-integration.toml` passes for Rust.
# The fixture lives beside the build tests rather than under
# `integration_resources/` for the reason `ai_loop` does: a stem there is a
# seven-channel commitment (19 sites, enforced by
# `integration_stem_registration.rs`), and five of those backends have no
# registry to dispatch into — `reject_host_processors_in_unsupported_lang`
# still refuses the declaration for each of them by name.
#
# The declaration has to be spelled HERE and not only in the driver: codegen
# decides at compile time whether a `<send type>` site dispatches or refuses,
# so a test registering a handler against a machine built without the flag
# would meet the refusal and read as a feature that does not work.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_host_processor.scxml
    HOST_PROCESSOR x-sce-host
)

# §scxml-6.2.4 + §scxml-6.3: the delay side of the same surface. A separate
# document rather than a `delay` added to the one above, because that one is
# driven with `step()` and this one can only be driven with `tick()`: folding
# them together would put a clock under every assertion the first one makes,
# and a fixture measuring two things cannot say which of them broke.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_delayed_host_send.scxml
    HOST_PROCESSOR x-sce-host
)

# §scxml-6.4.1: the invoke half of the host seam. A separate declaration from
# the processor one because they are separate contracts — a host that can
# deliver an event is not thereby able to run a process with a lifetime — and
# the flag has to be spelled HERE for the reason the processor one does:
# codegen decides at compile time whether an `<invoke type>` starts or refuses.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml
    HOST_INVOKER x-sce-host
)

# docs/adr/0084, D4: the requests a host-served <send> and a host-run <invoke>
# hand the host, which HostRequestAotTest compares with the table the
# Interpreter's HostRequestTest is held to. Declared as processor and as
# invoker, since the document makes both kinds of request.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_host_request.scxml
    HOST_PROCESSOR x-sce-host
    HOST_INVOKER x-sce-host
)

# The same table's request under the null data model, whose inline <content> is
# its space-normalized string; the document makes a send and nothing else.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/host_processor/statechart_host_request_null.scxml
    HOST_PROCESSOR x-sce-host
)

# docs/adr/0084: the machine WhatAnotherThreadPostsEntersThroughTheInboxAotTest
# posts to from other threads. It sits beside its driver, as
# parallel_current_state.scxml does, and the C11 machine is driven with it too
# (backends/c/tests/CMakeLists.txt); the declaration is the one above, since its
# `job` is a host-run invocation.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/inbox_probe.scxml
    HOST_INVOKER x-sce-host
)

# docs/adr/0147, D3: the same machine's inbox, each run written as its history and
# judged by `sce-codegen check-inbox-history` against docs/formal/InboxService.tla,
# as every runtime's inbox history is, through the script the C11 machine's runs
# are judged by. Built with the machine's inbox port on (SCE_INBOX_PORT=1), so the
# engine tells the recorder each event it puts on the machine's external queue and
# whether its inbox held it. Its own program, for the trace port's reason above:
# the switch changes the machine's engine, so the machine is compiled with it on in
# no program that also compiles it with it off. The record is a fixture its checks
# require; the first run written again with an own event read at its push, after a
# post its drain did not read returned, must be refused, so a check that could only
# pass, or a recorder rule that made no difference, would show here.
add_executable(integration_inbox_history_recorder integration/inbox_history_recorder.cpp)
sce_add_state_machine(
    TARGET integration_inbox_history_recorder
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/inbox_probe.scxml
    HOST_INVOKER x-sce-host
)
target_include_directories(integration_inbox_history_recorder
    PRIVATE
        ${CMAKE_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
)
target_compile_definitions(integration_inbox_history_recorder PRIVATE SCE_INBOX_PORT=1)
target_link_libraries(integration_inbox_history_recorder
    PRIVATE
        sce_runtime
        Threads::Threads
)
apply_sce_test_policies(integration_inbox_history_recorder)
set(_sce_cpp_inbox_histories "${CMAKE_CURRENT_BINARY_DIR}/inbox_histories_cpp")
add_test(NAME cpp_inbox_history_record
    COMMAND integration_inbox_history_recorder "${_sce_cpp_inbox_histories}"
)
set_tests_properties(cpp_inbox_history_record PROPERTIES
    FIXTURES_SETUP cpp_inbox_histories
    TIMEOUT 120
)
add_test(NAME cpp_inbox_history_check
    COMMAND "${CMAKE_COMMAND}"
            "-DCODEGEN=${SCE_CODEGEN}"
            "-DDIR=${_sce_cpp_inbox_histories}/runs"
            -DMINIMUM=8
            -P "${CMAKE_SOURCE_DIR}/tests/forge/conformance/check_inbox_histories.cmake"
)
set_tests_properties(cpp_inbox_history_check PROPERTIES
    FIXTURES_REQUIRED cpp_inbox_histories
    TIMEOUT 300
)
add_test(NAME cpp_inbox_history_check_at_the_push
    COMMAND "${CMAKE_COMMAND}"
            "-DCODEGEN=${SCE_CODEGEN}"
            "-DDIR=${_sce_cpp_inbox_histories}/at_the_push"
            -DMINIMUM=1
            -P "${CMAKE_SOURCE_DIR}/tests/forge/conformance/check_inbox_histories.cmake"
)
set_tests_properties(cpp_inbox_history_check_at_the_push PROPERTIES
    FIXTURES_REQUIRED cpp_inbox_histories
    PASS_REGULAR_EXPRESSION "inbox histories refused"
    TIMEOUT 300
)

# docs/adr/0084, D2 as amended at step 10: the tree whose host posts a child's
# ending from inside the parent's macrostep, which the same driver posts to. No
# scenario replays it, since a scenario has no step for such a post. Its `clock`
# is a standard host type, which a `sce-static` document needs no declaration for.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/static_invoke_ending_order.scxml
)

# §scxml-G-7: `<sce:action>` native host dispatch, compiled for C++ from the
# same document the Rust, Go, Kotlin, Python and C11 channels drive
# (`tools/codegen/trees/rust-integration.toml`,
# `tools/codegen/trees/go-integration.toml` and
# `tools/codegen/trees/kotlin-integration.toml` commit the three that keep a tree).
#
# No declaration flag here, unlike the three above, and that is the difference
# between the two seams rather than an omission: a host-served `<send type>` is
# a build-time DECLARATION because the document names a processor the platform
# may not have, while `<sce:action>` names an operation the document itself
# declares — codegen reads it from the element and emits an interface the host
# must implement to compile at all.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/event_schema/statechart_native_action.scxml
)

# NL→IR Item C1 Path A: the same document the Rust, Go, Kotlin, Python and C11
# channels drive for the OTHER carrier — the `data` wire every producer but the
# generated inject seam fills. Compiled here for C++ so all six answer the same
# guard the same way whichever producer sent its event.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/event_schema/statechart_lifted.scxml
)

# A product line's machine for every build (docs/adr/0057 §6 and §10), the C++
# lane of what `backends/c/tests` holds C11 to.
#
# `tests/product_line/session.scxml` is generated once for every build of its
# feature model, its members under `#if` over the features' macros, and once
# for each feature set alone. The generator checks the first against the
# second token for token before it writes it; this hands the question to the
# compiler and to a run. One program per feature set compiles both machines
# with that set's `-D` and drives them through every run of up to four events:
# they must agree on everything a host observes of a machine. The namespace
# prefixes keep the two machines apart in one program.
#
# One more test compiles the machine for every build under a set the model
# does not admit (a feature without the one it requires), which its header
# refuses with an `#error`.
set(_SCE_PRODUCT_LINE "${CMAKE_SOURCE_DIR}/tests/product_line")
set(_SCE_CPP_FEATURE_DIR "${CMAKE_CURRENT_BINARY_DIR}/feature_conformance")

sce_codegen_generation(_SCE_CPP_FEATURE_LIFTED
    DOCUMENT "${_SCE_PRODUCT_LINE}/session.scxml"
    OUTPUT_DIR "${_SCE_CPP_FEATURE_DIR}/lifted"
    LANGUAGE cpp
    INPUT_ROOT "${_SCE_PRODUCT_LINE}"
    ARGS --cpp-namespace-prefix lifted
    COMMENT "Generating the C++ machine for every build of tests/product_line/session.scxml")

# Each feature set: its name, the features it turns on, and the macros a build
# of it defines.
set(_SCE_CPP_FEATURE_SETS none unicast accept)
set(_SCE_CPP_FEATURES_none "")
set(_SCE_CPP_FEATURES_unicast "session-unicast")
set(_SCE_CPP_FEATURES_accept "session-unicast,session-unicast-accept")
set(_SCE_CPP_DEFINES_none "")
set(_SCE_CPP_DEFINES_unicast SCE_FEATURE_SESSION_UNICAST)
set(_SCE_CPP_DEFINES_accept SCE_FEATURE_SESSION_UNICAST SCE_FEATURE_SESSION_UNICAST_ACCEPT)

foreach(_SET ${_SCE_CPP_FEATURE_SETS})
    sce_codegen_generation(_SCE_CPP_FEATURE_ALONE_${_SET}
        DOCUMENT "${_SCE_PRODUCT_LINE}/session.scxml"
        OUTPUT_DIR "${_SCE_CPP_FEATURE_DIR}/${_SET}/alone"
        LANGUAGE cpp
        INPUT_ROOT "${_SCE_PRODUCT_LINE}"
        ARGS "--features=${_SCE_CPP_FEATURES_${_SET}}" --cpp-namespace-prefix alone
        COMMENT "Generating the C++ machine of tests/product_line/session.scxml for `${_SET}`")

    add_executable(cpp_feature_conformance_${_SET}
        integration/TheMachineForEveryBuildIsEachBuildsOwnAotTest.cpp
        ${_SCE_CPP_FEATURE_LIFTED_HEADERS}
        ${_SCE_CPP_FEATURE_ALONE_${_SET}_HEADERS}
    )
    target_compile_definitions(cpp_feature_conformance_${_SET} PRIVATE
        ${_SCE_CPP_DEFINES_${_SET}}
    )
    # The program names each machine by its directory: `lifted/` beside the
    # feature sets' own, and `alone/` in this set's.
    target_include_directories(cpp_feature_conformance_${_SET} PRIVATE
        ${CMAKE_SOURCE_DIR}/sce/include
        "${_SCE_CPP_FEATURE_DIR}" "${_SCE_CPP_FEATURE_DIR}/${_SET}"
    )
    target_link_libraries(cpp_feature_conformance_${_SET} PRIVATE
        sce_runtime
        GTest::gtest_main
        pthread
    )
    sce_pin_cxx17(cpp_feature_conformance_${_SET})
    apply_sce_test_policies(cpp_feature_conformance_${_SET})
    add_test(NAME cpp_feature_conformance_${_SET}
        COMMAND cpp_feature_conformance_${_SET}
    )
    set_tests_properties(cpp_feature_conformance_${_SET} PROPERTIES
        TIMEOUT 120
        LABELS "integration;aot"
    )
endforeach()

if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    add_test(NAME cpp_feature_conformance_refuses_a_broken_edge
        COMMAND ${CMAKE_CXX_COMPILER} -std=c++17 -fsyntax-only -x c++
                -I${CMAKE_SOURCE_DIR}/sce/include
                "-I$<JOIN:$<TARGET_PROPERTY:sce_runtime,INTERFACE_INCLUDE_DIRECTORIES>,;-I>"
                -DSCE_FEATURE_SESSION_UNICAST_ACCEPT
                ${_SCE_CPP_FEATURE_LIFTED_HEADERS}
        COMMAND_EXPAND_LISTS
    )
    # The compiler fails either way; the test is that it fails on the model's
    # refusal, which names the edge.
    set_tests_properties(cpp_feature_conformance_refuses_a_broken_edge PROPERTIES
        TIMEOUT 60
        LABELS "integration;aot"
        PASS_REGULAR_EXPRESSION "feature `session-unicast-accept` requires `session-unicast`"
    )
endif()

# W3C SCXML 3.4: `getCurrentState()` names an atomic state in a parallel
# machine. Its fixture sits beside the test rather than under
# `integration_resources/`, and that is a decision rather than an oversight:
# a stem there is a seven-channel commitment (19 sites, enforced by
# `integration_stem_registration.rs`), and the clause it pins is already
# honoured by the Rust and Go engines — `resolve_current_state_to_leaf` and
# `resolveCurrentStateToLeaf` respectively. Committing generated trees to six
# backends to re-ask a question five of them answer correctly would advertise
# coverage nobody needed. The convention followed instead is
# `tests/api/timer_test.scxml`: the document lives next to the test that
# compiles it.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/parallel_current_state.scxml
)

# W3C SCXML Appendix D: `findLCCA` filters the proper ancestors with
# `isCompoundStateOrScxmlElement`, so a `<parallel>` is never a transition
# domain and an external transition on a REGION ROOT resolves to the document
# root. Its fixture sits beside its test for the reason the one above does —
# a stem under `integration_resources/` is a seven-channel commitment, and the
# Rust and Go engines still answer this the old way, so committing generated
# trees for them would register a contract they do not yet meet.
#
# It also cannot be asked of `examples/ai_loop/ai_loop.scxml`, the other
# parallel machine questioned per-clause here: that document is exactly where
# the divergence was found and it was repaired by spelling `type="internal"`,
# which is what its region-root transitions meant. The repair left no
# committed document reaching the external form.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/parallel_region_root_external_domain.scxml
)

# A host guard deciding a transition: `cond="cpp:climate.shouldCool()"` on an
# `<sce:context>` object, with every effect an `<sce:action>`. The fixture sits
# beside StaticCodegenIntegrationTest because a `cpp:` guard is C++ source no
# other backend lowers, so a stem under `integration_resources/` could not be
# generated by the channels that registration commits to. Until this line the
# test included a header kept by hand for an API the generator no longer emits,
# and no step ever generated this document.
sce_add_state_machine(
    TARGET integration_tests
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/integration/test_thermostat.scxml
)
endif() # SCE_TEST_FAMILY_INTEGRATION


# ============================================================================
# SCE Mesh compile verification test
# ============================================================================
# Validates that generated mesh transport code compiles against generated SM
# headers. Compilation success = test pass (runtime assertions live in
# the *_runtime_verification tests below).
# Test family `mesh` (cmake/SCETestFamilies.cmake), in a tree with SCE_ENABLE_MESH.
if(SCE_ENABLE_MESH AND NOT EMSCRIPTEN AND SCE_TEST_FAMILY_MESH)
    set(MESH_TEST_DIR "${CMAKE_CURRENT_SOURCE_DIR}/mesh")
    set(MESH_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_generated")

    # The §9.6 two-host fixtures, which run the parent and the worker in two
    # Linux network namespaces joined by a veth pair (the SOME/IP and Zenoh
    # scxml-invoke and donedata crossdev fixtures, and the SOME/IP region and
    # machine liveness ones). These exercise SOME/IP-SD multicast and Zenoh
    # peer-mesh discovery across a real network stack — loopback alone
    # cannot route multicast, and a single routing table cannot reproduce
    # the production "two ECUs on one wire" topology the cross-device
    # classifier targets.
    #
    # When ON, ctest registers them via the helper in
    # tests/cmake/two_host_test.cmake. The orchestrator
    # (tests/mesh/run_two_host_fixture.sh) makes the namespaces itself, for
    # each run and without root, inside a user namespace; on a machine that
    # does not let an unprivileged process make one it exits 77, Skipped.
    # The option is Linux's alone; the main tree's configure in
    # scripts/gates/lib.sh turns it on, and the C++ suite runs them.
    option(SCE_ENABLE_NETNS_TESTS
        "Register the §9.6 two-host fixtures, which make their own network \
namespaces in a user namespace and need no root"
        OFF)

    # Every generation of a Mesh fixture is declared from the generator's
    # plan of it (`sce_codegen_generation`, cmake/SCECodegenPlan.cmake): one
    # command per machine, which writes the machine and, with a deploy, the
    # transport the deploy routes it through. What a generation reads (the
    # deploy, the templates, the sibling documents of its source set, the
    # `vsomeip.json` a device names) is the depfile it writes, not a list
    # kept here.
    include(${CMAKE_SOURCE_DIR}/cmake/SCECodegenPlan.cmake)

    # sce_mesh_fixture_generations(<HEADERS_VAR>
    #     OUTPUT_DIR <dir> MACHINES <machine>...
    #     [DEPLOY <deploy.yaml>] [SOURCE_DIR <dir>] [ARGS <arg>...]
    #     [LABEL <text>])
    #
    #   The shape most fixtures below share: the generation of each machine's
    #   document, `<SOURCE_DIR>/<machine>.scxml` (SOURCE_DIR is MESH_TEST_DIR
    #   when not given), into OUTPUT_DIR, with DEPLOY and ARGS when given, each
    #   declared from its plan. HEADERS_VAR is set to every header they write,
    #   which is what the fixture's targets compile: the generator expressions
    #   `sce_codegen_generation` hands each call, since every generation of
    #   this directory is declared when the directory ends, after the plans of
    #   all of them were asked of the generator in one batch.
    function(sce_mesh_fixture_generations HEADERS_VAR)
        cmake_parse_arguments(PARSE_ARGV 1 _MFG ""
            "OUTPUT_DIR;DEPLOY;SOURCE_DIR;LABEL" "MACHINES;ARGS")
        if(_MFG_UNPARSED_ARGUMENTS OR NOT _MFG_OUTPUT_DIR OR NOT _MFG_MACHINES)
            message(FATAL_ERROR
                "sce_mesh_fixture_generations(${HEADERS_VAR}): OUTPUT_DIR and MACHINES are "
                "required (unexpected: ${_MFG_UNPARSED_ARGUMENTS})")
        endif()
        set(_SOURCE_DIR "${MESH_TEST_DIR}")
        if(_MFG_SOURCE_DIR)
            set(_SOURCE_DIR "${_MFG_SOURCE_DIR}")
        endif()
        set(_LABEL "Mesh")
        if(_MFG_LABEL)
            set(_LABEL "${_MFG_LABEL}")
        endif()
        # The deploy only when given: an empty value after a keyword is read
        # differently across CMake versions (CMP0174).
        set(_DEPLOY "")
        if(_MFG_DEPLOY)
            set(_DEPLOY DEPLOY "${_MFG_DEPLOY}")
        endif()
        set(_HEADERS "")
        foreach(_MACHINE ${_MFG_MACHINES})
            sce_codegen_generation(_MFG
                DOCUMENT "${_SOURCE_DIR}/${_MACHINE}.scxml"
                OUTPUT_DIR "${_MFG_OUTPUT_DIR}"
                LANGUAGE cpp
                ${_DEPLOY}
                ARGS ${_MFG_ARGS}
                COMMENT "${_LABEL}: Generating ${_MACHINE}")
            list(APPEND _HEADERS ${_MFG_HEADERS})
        endforeach()
        set(${HEADERS_VAR} ${_HEADERS} PARENT_SCOPE)
    endfunction()

    # ── MeshEnvelope codec unit tests ─────────────────────────────
    # Pure unit tests on the CBOR envelope codec — no codegen, no
    # transport, no scheduler. Catches wire-format regressions early.
    add_executable(mesh_envelope_codec_test
        mesh/MeshEnvelopeCodecTest.cpp
    )

    target_include_directories(mesh_envelope_codec_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_envelope_codec_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_envelope_codec_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_envelope_codec_test)

    add_test(NAME mesh_envelope_codec_verification COMMAND mesh_envelope_codec_test)

    # ── InvokeCorrelation unit tests (SCE_MESH.md §9.5 F2) ────────
    # Pure unit tests on the `<invoke type="sce:mesh-rpc">` correlation
    # registry. Verifies the state machine (register → reply / deadline
    # / cancel) and the two race conditions §9.5 defines as benign
    # drop. No transport, no scheduler — the scheduler-driven deadline
    # timing path is exercised end-to-end in F4 integration tests.
    add_executable(mesh_invoke_correlation_test
        mesh/InvokeCorrelationTest.cpp
    )

    target_include_directories(mesh_invoke_correlation_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_invoke_correlation_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_invoke_correlation_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_invoke_correlation_test)

    add_test(NAME mesh_invoke_correlation_verification COMMAND mesh_invoke_correlation_test)

    # ── RetryingDispatcher unit tests (SCE_MESH.md §16.7 row 3) ──
    # Pure unit tests on the retry layer wrapping OutboundBuffer's
    # dispatcher boundary. Verifies the contract pinned in
    # `sce/include/mesh/RetryingDispatcher.h`: transient retry +
    # success, exhaustion with attempts==max_retries+1, terminal
    # fast-fail (retryable=false) with attempts==1, cancel-preempts-
    # retry, defensive max_retries=0 pass-through, exponential
    # backoff timing, jitter band bounds. The MeshDeadlineScheduler
    # is real (the timing-sensitive scheduler-thread path is what
    # we're verifying); no transport, no OutboundBuffer integration —
    # the wiring through OutboundBuffer is verified separately in
    # the codegen E2E flaky-transport ctest.
    add_executable(mesh_retrying_dispatcher_test
        mesh/RetryingDispatcherTest.cpp
    )

    target_include_directories(mesh_retrying_dispatcher_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_retrying_dispatcher_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_retrying_dispatcher_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_retrying_dispatcher_test)

    add_test(NAME mesh_retrying_dispatcher_verification COMMAND mesh_retrying_dispatcher_test)

    # ── The https binding (docs/adr/0107, D2): its client, and the
    #    conformance kit its adapters are held to ──
    include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/mesh_https.cmake)

    # ── Deadline preempts retry composition (SCE_MESH.md §16.7 row 3
    #    follow-up) ────────────────────────────────────────────────
    # Pins the wiring contract emitted by the codegen deadline lambda:
    # `invoke_correlation_.handleDeadline(uuid)` followed by
    # `cancelEnvelopeRetryById(uuid)`. Drives RetryingDispatcher +
    # InvokeCorrelation + MeshDeadlineScheduler directly so the
    # composition contract is verified without a full someip / zenoh
    # transport in the loop.
    add_executable(mesh_deadline_preempts_retry_test
        mesh/test_mesh_deadline_preempts_retry.cpp
    )

    target_include_directories(mesh_deadline_preempts_retry_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_deadline_preempts_retry_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_deadline_preempts_retry_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_deadline_preempts_retry_test)

    add_test(NAME mesh_deadline_preempts_retry_verification
             COMMAND mesh_deadline_preempts_retry_test)

    # ── AuthClassifier unit tests (SCE_MESH.md §16.7 row 10) ──────
    # Pins the Q3-lock keyword set the row-10 classifier uses to
    # decide row 1 TRANSPORT_UNAVAILABLE vs row 10 UNAUTHORIZED for
    # zenoh ZException::what() inputs. Sole consumer is the generated
    # router's ZException catch block, so a regression here directly
    # breaks the §16.7 row 10 emit contract.
    add_executable(mesh_auth_classifier_test
        mesh/AuthClassifierTest.cpp
    )

    target_include_directories(mesh_auth_classifier_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_auth_classifier_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_auth_classifier_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_auth_classifier_test)

    add_test(NAME mesh_auth_classifier_verification
             COMMAND mesh_auth_classifier_test)

    # ── AuthClassifier axis-6 CI fixture (docs/SCE_AXIS_6_PATTERNS.md
    # A6-001) ─────────────────────────────────────────────────────
    # Dynamic verification gate: exercises isZenohAuthFailMessage
    # against the actually-linked zenoh-cpp binary by triggering a
    # real mTLS handshake failure between two in-process Sessions.
    # Catches zenoh-cpp upgrade-time drift in the auth-fail error
    # text before consumers see the regression.
    #
    # Gated on BOTH `openssl` (binary, for fresh per-test cert
    # generation) and zenoh-cpp (for the actual handshake). Either
    # missing, the fixture is not built. We need only the executable —
    # the test runtime shells out for cert generation rather than
    # linking against libssl. find_package is called here directly so
    # the gate doesn't depend on the zenoh-cpp compile block farther
    # down evaluating before this one.
    find_program(OPENSSL_EXECUTABLE openssl)
    find_package(zenohc QUIET)
    find_package(zenohcxx QUIET)
    if(OPENSSL_EXECUTABLE AND zenohc_FOUND AND zenohcxx_FOUND)
        add_executable(mesh_auth_classifier_ci_fixture
            mesh/AuthClassifierCIFixture.cpp
        )

        target_include_directories(mesh_auth_classifier_ci_fixture
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
        )

        target_link_libraries(mesh_auth_classifier_ci_fixture
            PRIVATE
                sce_mesh_common
                zenohcxx::zenohc
                GTest::gtest_main
                pthread
        )

        target_compile_features(mesh_auth_classifier_ci_fixture PRIVATE cxx_std_17)

        apply_sce_test_policies(mesh_auth_classifier_ci_fixture)

        add_test(NAME mesh_auth_classifier_ci_verification
                 COMMAND mesh_auth_classifier_ci_fixture)
        # This fixture opens zenoh sessions and drops them mid-run, which
        # surfaces libzenohc's own unreleased runtime allocations to
        # LeakSanitizer under a Debug (ASan) build. The suppression is scoped
        # to that shared object — see tests/sanitizers/lsan_zenoh.supp for the
        # measurements that rule out an SCE-side missing close.
        set_tests_properties(mesh_auth_classifier_ci_verification PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "LSAN_OPTIONS=suppressions=${CMAKE_CURRENT_SOURCE_DIR}/sanitizers/lsan_zenoh.supp")
    else()
        message(STATUS "axis-6: openssl binary or zenoh-cpp not found — skipping mesh_auth_classifier_ci_fixture")
    endif()

    # ── SomeipAvailabilityProbe unit tests (docs/SCE_AXIS_6_PATTERNS.md
    # A6-002) ─────────────────────────────────────────────────────
    # Pins the defensive-idempotent absorption contract: the probe
    # invokes the caller's handler at least once even if the mock
    # vsomeip application skips the initial-edge callback, and the
    # synthesized invocation carries the application's current
    # is_available() state. The probe is templated on the application
    # type, so the test uses a minimal duck-typed mock — no vsomeip
    # runtime dependency in the test fixture itself, only the vsomeip
    # headers (availability_handler_t typedef + primitive_types).
    # vsomeip3 major-version pinned — vsomeip4 would require review
    # of the initial-callback contract against the probe's assumptions.
    find_package(vsomeip3 3 QUIET)
    if(vsomeip3_FOUND)
        add_executable(mesh_someip_availability_probe_test
            mesh/SomeipAvailabilityProbeTest.cpp
        )

        target_include_directories(mesh_someip_availability_probe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
        )

        target_link_libraries(mesh_someip_availability_probe_test
            PRIVATE
                vsomeip3
                GTest::gtest_main
                pthread
        )

        target_compile_features(mesh_someip_availability_probe_test PRIVATE cxx_std_17)

        apply_sce_test_policies(mesh_someip_availability_probe_test)

        add_test(NAME mesh_someip_availability_probe_verification
                 COMMAND mesh_someip_availability_probe_test)
    else()
        message(STATUS "axis-6: vsomeip3 not found — skipping mesh_someip_availability_probe_test")
    endif()

    # ── DedupRouter unit tests (SCE_MESH.md §10.5) ────────────────
    # Pure unit tests on the per-sender envelope-id dedup filter.
    # Verifies the 256-entry ring (novel/repeat/eviction/wrap) plus
    # per-sender isolation and a concurrency smoke. Wired into the
    # generated TransportRouter via `admit(env.source, env.id)` on
    # inbound call sites for transports whose descriptor declares
    # `supplies_dedup: false`.
    add_executable(mesh_dedup_router_test
        mesh/DedupRouterTest.cpp
    )

    target_include_directories(mesh_dedup_router_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_dedup_router_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_dedup_router_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_dedup_router_test)

    add_test(NAME mesh_dedup_router_verification COMMAND mesh_dedup_router_test)

    # ── OrderingBuffer unit tests (SCE_MESH.md §10.6) ─────────────
    # Pure unit tests on the per-sender sequence-ordered admit layer.
    # Verifies in-order/out-of-order/gap-fill/gap-timeout/per-sender
    # isolation/straggler-drop invariants. Wired into the generated
    # TransportRouter via `admit(env.source, env)` on inbound call
    # sites for bindings whose `ordering: required` combines with a
    # transport whose descriptor declares `supplies_ordering: false`.
    add_executable(mesh_ordering_buffer_test
        mesh/OrderingBufferTest.cpp
    )

    target_include_directories(mesh_ordering_buffer_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_ordering_buffer_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_ordering_buffer_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_ordering_buffer_test)

    add_test(NAME mesh_ordering_buffer_verification COMMAND mesh_ordering_buffer_test)

    # ── CausalLayer unit tests (docs/adr/0085, section 9.2) ───────
    # One copy's side of a causal broadcast group, the tests of section
    # 9.2 the Rust core holds: drop, deliver, the two holds, no gap
    # timeout, repair, the cut, the mark, retention, the verdict,
    # write-ahead, incarnation and the view. Every decision is the rule
    # generated from sce:std/mesh, reached through CausalRules.cpp in
    # sce_mesh_common.
    add_executable(mesh_causal_layer_test
        mesh/CausalLayerTest.cpp
    )

    target_include_directories(mesh_causal_layer_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_causal_layer_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_causal_layer_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_causal_layer_test)

    add_test(NAME mesh_causal_layer_verification COMMAND mesh_causal_layer_test)

    # ── CausalRoute unit tests (docs/adr/0085, sections 3.2 and 9.2) ──
    # The router's side of one causal binding, the routes the Rust
    # router holds: write-ahead, a route used once started, repair on a
    # link that comes back, the period, the view (row 18), an untagged
    # envelope (row 4), and three copies on lossy, reordering links whose
    # envelopes cross the wire as the codec's CBOR.
    add_executable(mesh_causal_route_test
        mesh/CausalRouteTest.cpp
    )

    target_include_directories(mesh_causal_route_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_causal_route_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_causal_route_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_causal_route_test)

    add_test(NAME mesh_causal_route_verification COMMAND mesh_causal_route_test)

    # ── The causal route through the generated router, per transport ──
    # docs/adr/0085, section 3.2: one source, compiled against the router
    # generated from `deploy_causal_<NAME>.yaml`, whose `#motor` binding is
    # the route of a causal group over the transport KIND. Each transport's
    # inbound entry point hands the peer's envelopes to the route before
    # the engine; shm and local also read what the router releases. The
    # transports that need an SDK register beside their SDK's other tests.
    function(sce_mesh_causal_injection_test NAME)
        cmake_parse_arguments(PARSE_ARGV 1 _MCI "" "KIND;DEFINE;RESOURCE_LOCK" "LIBS;MACHINES")
        set(_OUT "${CMAKE_CURRENT_BINARY_DIR}/mesh_causal_${NAME}_generated")
        # The sender and its local peer, unless the fixture names its own.
        set(_MACHINES brake motor)
        if(_MCI_MACHINES)
            set(_MACHINES ${_MCI_MACHINES})
        endif()
        sce_mesh_fixture_generations(_MCI_HEADERS
            OUTPUT_DIR "${_OUT}" MACHINES ${_MACHINES}
            DEPLOY "${MESH_TEST_DIR}/deploy_causal_${NAME}.yaml"
            LABEL "Mesh causal (${NAME})")
        add_executable(mesh_causal_${NAME}_test
            mesh/test_mesh_causal_injection.cpp
            ${_MCI_HEADERS}
        )
        target_include_directories(mesh_causal_${NAME}_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${_OUT}"
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )
        target_link_libraries(mesh_causal_${NAME}_test
            PRIVATE
                sce_base
                sce_mesh_common
                ${_MCI_LIBS}
                pthread
        )
        target_compile_definitions(mesh_causal_${NAME}_test
            PRIVATE "SCE_CAUSAL_TRANSPORT_KIND=\"${_MCI_KIND}\"" ${_MCI_DEFINE})
        target_compile_features(mesh_causal_${NAME}_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_causal_${NAME}_test)
        add_test(NAME mesh_causal_${NAME}_verification COMMAND mesh_causal_${NAME}_test)
        set_tests_properties(mesh_causal_${NAME}_verification PROPERTIES TIMEOUT 10)
        if(_MCI_RESOURCE_LOCK)
            set_tests_properties(mesh_causal_${NAME}_verification PROPERTIES
                RESOURCE_LOCK ${_MCI_RESOURCE_LOCK})
        endif()
    endfunction()

    sce_mesh_causal_injection_test(custom_tcp KIND custom_tcp)
    sce_mesh_causal_injection_test(local KIND local DEFINE SCE_CAUSAL_LOCAL)
    # The brake's channel is `/sce_brake_motor`, which the shm runtime test
    # also creates.
    sce_mesh_causal_injection_test(shm KIND shm DEFINE SCE_CAUSAL_SHM
        RESOURCE_LOCK sce_mesh_shm_brake_motor)

    # ── OutboundBuffer unit tests (SCE_MESH.md §10.10 + §16.7 row 9) ─
    # Pure unit tests on the per-target readiness-gated admit layer.
    # Sibling DedupRouter / OrderingBuffer tests cover their inbound
    # invariants; this one closes the §16.7 row 9 BACKPRESSURE_DROP
    # contract — admit-time overflow drops the newest envelope and
    # raises `error.communication`. Existing E2E fixtures
    # (`mesh_someip_late_boot`, `mesh_zenoh_publisher_first`) cover
    # the orthogonal drain path; together they pin the §10.10
    # OutboundBuffer surface end-to-end.
    add_executable(mesh_outbound_buffer_test
        mesh/OutboundBufferTest.cpp
    )

    target_include_directories(mesh_outbound_buffer_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_outbound_buffer_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_outbound_buffer_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_outbound_buffer_test)

    add_test(NAME mesh_outbound_buffer_verification COMMAND mesh_outbound_buffer_test)

    # ── custom_tcp SocketOptions unit tests (SCE_MESH.md §16.8.3) ──
    # The behavioural half of the socket-layer configuration axis: that
    # the runtime applies the options it is handed. The declaration half
    # (a deploy.yaml value reaching the emitted struct) is the cargo test
    # `mesh_custom_tcp_socket_options`; the two can fail independently,
    # so both exist.
    add_executable(mesh_custom_tcp_socket_options_test
        mesh/CustomTcpSocketOptionsTest.cpp
    )

    target_include_directories(mesh_custom_tcp_socket_options_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_custom_tcp_socket_options_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_custom_tcp_socket_options_test PRIVATE cxx_std_20)

    apply_sce_test_policies(mesh_custom_tcp_socket_options_test)

    add_test(NAME mesh_custom_tcp_socket_options_verification
             COMMAND mesh_custom_tcp_socket_options_test)

    # ── CommunicationError unit tests (SCE_MESH.md §10.10.1 + §16.7) ─
    # Pins the JSON render shape of `_event.data` for `error.communication`
    # events raised by the mesh runtime (MISSING_SEQUENCE + ORDERING_GAP
    # catalogue rows landed in Session E2-gap-recovery). Byte-compare on
    # the happy path keeps the SCXML-author-visible contract stable.
    add_executable(mesh_communication_error_test
        mesh/CommunicationErrorTest.cpp
    )

    target_include_directories(mesh_communication_error_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_communication_error_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_communication_error_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_communication_error_test)

    add_test(NAME mesh_communication_error_verification COMMAND mesh_communication_error_test)

    # ── ReasonCode catalog drift guard (SCE_MESH.md §16.7) ──────────
    # Reason-code catalog binding — binds the C++ `SCE::Mesh::ReasonCode`
    # enum + `kReasonCodeTable` to the canonical §16.7 row catalog
    # in SCE_MESH.md. Bidirectional coverage assertion catches:
    #   * variant added to enum without §16.7 row update;
    #   * §16.7 row added without enum extension;
    #   * wire-string typo in either source.
    # The markdown path is injected via target_compile_definitions so
    # the test resolves the file deterministically regardless of the
    # working directory (CI, packaging, IDE runs).
    add_executable(mesh_reason_code_catalog_test
        mesh/ReasonCodeCatalogTest.cpp
    )

    target_include_directories(mesh_reason_code_catalog_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_reason_code_catalog_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_reason_code_catalog_test PRIVATE cxx_std_17)

    target_compile_definitions(mesh_reason_code_catalog_test
        PRIVATE
            SCE_MESH_MD_PATH="${CMAKE_SOURCE_DIR}/SCE_MESH.md"
    )

    apply_sce_test_policies(mesh_reason_code_catalog_test)

    add_test(NAME mesh_reason_code_catalog_verification COMMAND mesh_reason_code_catalog_test)

    # ── MeshDeadlineScheduler unit tests (SCE_MESH.md §9.5 F3c) ───
    # Pure unit tests on the callback-based deadline timer that backs
    # the mesh-rpc `_mesh_deadline_ms` behaviour. Covers the register /
    # fire / cancel / shutdown state machine plus the cancel-vs-fire
    # race and re-register-after-cancel edge cases. No codegen, no
    # transport — the end-to-end wiring is exercised in F4.
    add_executable(mesh_deadline_scheduler_test
        mesh/MeshDeadlineSchedulerTest.cpp
    )

    target_include_directories(mesh_deadline_scheduler_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_deadline_scheduler_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_deadline_scheduler_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_deadline_scheduler_test)

    add_test(NAME mesh_deadline_scheduler_verification COMMAND mesh_deadline_scheduler_test)

    # ── MeshDispatch unit tests (SCE_MESH.md §9.5 G1) ────────────
    # Pure unit tests on the envelope-to-engine dispatch helper used by
    # ShmChannel::drain, TransportRouter::onIncoming, and local
    # TransportRouter::route_send. Locks in the inbound-vs-outbound pattern
    # classification so `RpcRequest` stays deliverable on the receiver side
    # (a prior revision rejected it, which hid the §9.5 request path end-to-end).
    add_executable(mesh_dispatch_test
        mesh/MeshDispatchTest.cpp
    )

    target_include_directories(mesh_dispatch_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_dispatch_test
        PRIVATE
            sce_mesh_common
            # ChildSessionAdapter.h's §9.3 envelope builders stamp a UUID v7
            # id, which lives in sce_base. sce_mesh_common deliberately does
            # not pull sce_base in (it links only header-only sce_core), so
            # the dependency is declared here rather than
            # widening the library's tier for one test.
            sce_base
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_dispatch_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_dispatch_test)

    add_test(NAME mesh_dispatch_verification COMMAND mesh_dispatch_test)

    # SCE_MESH.md §16.5: ParallelCompletionTracker — per-`<parallel>` root
    # partition barrier primitive used by the rule-12 codegen branch in
    # `mesh/cpp/parallel_final.jinja2`. Header-only; this suite exercises
    # threshold / single-shot / reset semantics without runtime wiring.
    add_executable(mesh_parallel_completion_tracker_test
        mesh/ParallelCompletionTrackerTest.cpp
    )

    target_include_directories(mesh_parallel_completion_tracker_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_parallel_completion_tracker_test
        PRIVATE
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_parallel_completion_tracker_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_parallel_completion_tracker_test)

    add_test(NAME mesh_parallel_completion_tracker_verification
             COMMAND mesh_parallel_completion_tracker_test)

    # brake with the local deploy (its machine and its transport), motor
    # without one: the receiving end, which routes nothing.
    sce_codegen_generation(_MESH_LOCAL_BRAKE
        DOCUMENT "${MESH_TEST_DIR}/brake.scxml" OUTPUT_DIR "${MESH_OUTPUT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy.yaml"
        COMMENT "Mesh: Generating brake (local transport)")
    sce_codegen_generation(_MESH_LOCAL_MOTOR
        DOCUMENT "${MESH_TEST_DIR}/motor.scxml" OUTPUT_DIR "${MESH_OUTPUT_DIR}" LANGUAGE cpp
        COMMENT "Mesh: Generating motor")
    set(MESH_LOCAL_HEADERS ${_MESH_LOCAL_BRAKE_HEADERS} ${_MESH_LOCAL_MOTOR_HEADERS})

    add_executable(mesh_compile_test
        mesh/test_mesh_local.cpp
        ${MESH_LOCAL_HEADERS}
    )

    target_include_directories(mesh_compile_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_OUTPUT_DIR}
    )

    target_link_libraries(mesh_compile_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_compile_test PRIVATE cxx_std_17)
    sce_pin_cxx17(mesh_compile_test)

    apply_sce_test_policies(mesh_compile_test)

    add_test(NAME mesh_compile_verification COMMAND mesh_compile_test)

    # ── SCE_MESH §14: first-party `partitions:` end-to-end fixture ──
    # Drives a deploy.yaml whose `partitions:` block fully covers the
    # two `<parallel>` regions of motor_partition.scxml through the
    # full sce-build pipeline:
    #   parse_deploy → validate_partitions_schema (rules 6-10)
    #                → validate_partitions_against_scxml (rules 1/2/11)
    #                → compile_mesh_transport
    # Every §14 rule was covered only by Rust unit tests until this
    # fixture; the C++ build never exercised the CLI path. A regression
    # that bypassed `validate_partitions_against_scxml` from sce-codegen
    # would have shipped silently. Build success here proves the chain.
    #
    # The machine declares no bindings, so compile_mesh_transport's
    # `lib.rs:1092` early-return fires after validation succeeds and no
    # transport.h is emitted — this fixture's job is the §14 path, not
    # another transport-router compile.
    set(MESH_PARTITIONS_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_partitions_generated")

    sce_codegen_generation(_MESH_PARTITIONS_MOTOR
        DOCUMENT "${MESH_TEST_DIR}/motor_partition.scxml"
        OUTPUT_DIR "${MESH_PARTITIONS_OUTPUT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_partitions.yaml"
        COMMENT "Mesh partitions: Generating motor_partition via §14 deploy validation")

    add_executable(mesh_partitions_test
        mesh/test_mesh_partitions.cpp
        ${_MESH_PARTITIONS_MOTOR_HEADERS}
    )

    target_include_directories(mesh_partitions_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_PARTITIONS_OUTPUT_DIR}
    )

    target_link_libraries(mesh_partitions_test
        PRIVATE
            sce_base
    )

    target_compile_features(mesh_partitions_test PRIVATE cxx_std_17)
    # This target compiles the only generated statechart in the tree whose
    # source has parallel states, so it is the one place the done.state
    # branch of process_transition reaches a compiler. That branch emitted
    # `std::string_view::starts_with` — C++20 — and shipped green because
    # nothing here built at the standard the runtime advertises.
    sce_pin_cxx17(mesh_partitions_test)

    apply_sce_test_policies(mesh_partitions_test)

    add_test(NAME mesh_partitions_verification COMMAND mesh_partitions_test)

    # ── SCE_MESH §14 rule 12 / §16.5: inter-partition wire-21 E2E ──
    # End-to-end verification that a non-root partition's region-final
    # entry actually delivers a `ParallelRegionDone` envelope to the
    # root partition over the inter-partition shm channel — closing the
    # rule-12 atomic bundle's "Open runtime gap" carve-out (SCE_MESH.md
    # §14 L2844). Two partition-specific binaries are built from the
    # same `motor_partition.scxml` with `--partition motor_left`
    # (Root) and `--partition motor_right` (NonRoot); a driver fork+
    # execs both and asserts both return 0.
    #
    # The Root binary's TransportRouter ctor opens
    # `/sce_p21_motor_right_motor_left` in `Mode::Open`; the NonRoot
    # binary's ctor creates the same shm name in `Mode::Create` and
    # installs the wire-21 send callback on the SM via
    # `setParallelRegionDoneCallback`. Until this fixture landed, the
    # NonRoot's `sendParallelRegionDone` body was a fail-loud
    # `throw std::runtime_error(...)` — the runtime side of rule 12
    # had no end-to-end consumer (`feedback_built_but_unconsumed`).
    set(MESH_PARTITION_RULE12_LEFT_DIR  "${CMAKE_CURRENT_BINARY_DIR}/mesh_partition_rule12_left_generated")
    set(MESH_PARTITION_RULE12_RIGHT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_partition_rule12_right_generated")

    # One generation per partition: each writes that partition's machine
    # and the transport its deploy routes it through.
    sce_codegen_generation(_MESH_RULE12_LEFT
        DOCUMENT "${MESH_TEST_DIR}/motor_partition.scxml"
        OUTPUT_DIR "${MESH_PARTITION_RULE12_LEFT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_partitions.yaml"
        ARGS --partition motor_left
        COMMENT "Mesh rule 12: Generating motor_partition (Root partition motor_left)")
    sce_codegen_generation(_MESH_RULE12_RIGHT
        DOCUMENT "${MESH_TEST_DIR}/motor_partition.scxml"
        OUTPUT_DIR "${MESH_PARTITION_RULE12_RIGHT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_partitions.yaml"
        ARGS --partition motor_right
        COMMENT "Mesh rule 12: Generating motor_partition (NonRoot partition motor_right)")

    add_executable(mesh_partition_rule12_left_proc
        mesh/test_mesh_partition_rule12_left_proc.cpp
        ${_MESH_RULE12_LEFT_HEADERS}
    )
    target_include_directories(mesh_partition_rule12_left_proc
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_PARTITION_RULE12_LEFT_DIR}
    )
    target_link_libraries(mesh_partition_rule12_left_proc
        PRIVATE
            sce_base
            sce_mesh_common
    )
    target_compile_features(mesh_partition_rule12_left_proc PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_partition_rule12_left_proc)

    add_executable(mesh_partition_rule12_right_proc
        mesh/test_mesh_partition_rule12_right_proc.cpp
        ${_MESH_RULE12_RIGHT_HEADERS}
    )
    target_include_directories(mesh_partition_rule12_right_proc
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_PARTITION_RULE12_RIGHT_DIR}
    )
    target_link_libraries(mesh_partition_rule12_right_proc
        PRIVATE
            sce_base
            sce_mesh_common
    )
    target_compile_features(mesh_partition_rule12_right_proc PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_partition_rule12_right_proc)

    add_executable(mesh_partition_rule12_e2e
        mesh/test_mesh_partition_rule12_e2e.cpp
    )
    target_compile_definitions(mesh_partition_rule12_e2e
        PRIVATE
            MESH_PARTITION_RULE12_LEFT_BIN="$<TARGET_FILE:mesh_partition_rule12_left_proc>"
            MESH_PARTITION_RULE12_RIGHT_BIN="$<TARGET_FILE:mesh_partition_rule12_right_proc>"
    )
    add_dependencies(mesh_partition_rule12_e2e
        mesh_partition_rule12_left_proc
        mesh_partition_rule12_right_proc
    )
    target_compile_features(mesh_partition_rule12_e2e PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_partition_rule12_e2e)

    add_test(NAME mesh_partition_rule12_e2e COMMAND mesh_partition_rule12_e2e)

    # ── SCE_MESH §16.5 L3500 — barrier-timeout runtime E2E pair ──
    # The rule-12 wire-21 test above exercises the happy-path
    # convergence with a generous (5000 ms) timeout so the timer never
    # arms to completion. This pair fires the §16.7 row 6 raise path
    # and the cancel-wins-race invariant under a CI-fast 150 ms timeout.
    #
    # Shared codegen: `deploy_partitions_barrier_fast.yaml` drives both
    # Root and NonRoot partition headers, differing from the rule-12
    # generation only in the baked `barrier_timeout_ms` constant. The
    # `error.communication` transition lives on `motor_partition.scxml`
    # itself and is required by the §16.5 observability guard
    # (`reject_barrier_timeout_without_handler` in generator.rs) — a
    # machine with a finite `barrier_timeout_ms:` and no handler fails
    # codegen before this block would get a chance to build.
    set(MESH_BARRIER_TIMEOUT_LEFT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_barrier_timeout_left_generated")
    set(MESH_BARRIER_TIMEOUT_RIGHT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_barrier_timeout_right_generated")

    sce_codegen_generation(_MESH_BARRIER_TIMEOUT_LEFT
        DOCUMENT "${MESH_TEST_DIR}/motor_partition.scxml"
        OUTPUT_DIR "${MESH_BARRIER_TIMEOUT_LEFT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_partitions_barrier_fast.yaml"
        ARGS --partition motor_left
        COMMENT "Mesh §16.5 barrier-timeout: Generating motor_partition (Root motor_left, fast)")
    sce_codegen_generation(_MESH_BARRIER_TIMEOUT_RIGHT
        DOCUMENT "${MESH_TEST_DIR}/motor_partition.scxml"
        OUTPUT_DIR "${MESH_BARRIER_TIMEOUT_RIGHT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_partitions_barrier_fast.yaml"
        ARGS --partition motor_right
        COMMENT "Mesh §16.5 barrier-timeout: Generating motor_partition (NonRoot motor_right, fast)")

    add_executable(mesh_barrier_timeout_root_proc
        mesh/test_mesh_barrier_timeout_root_proc.cpp
        ${_MESH_BARRIER_TIMEOUT_LEFT_HEADERS}
    )
    target_include_directories(mesh_barrier_timeout_root_proc
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_BARRIER_TIMEOUT_LEFT_DIR}
    )
    target_link_libraries(mesh_barrier_timeout_root_proc
        PRIVATE
            sce_base
            sce_mesh_common
    )
    target_compile_features(mesh_barrier_timeout_root_proc PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_barrier_timeout_root_proc)

    add_executable(mesh_barrier_timeout_right_proc
        mesh/test_mesh_barrier_timeout_right_proc.cpp
        ${_MESH_BARRIER_TIMEOUT_RIGHT_HEADERS}
    )
    target_include_directories(mesh_barrier_timeout_right_proc
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_BARRIER_TIMEOUT_RIGHT_DIR}
    )
    target_link_libraries(mesh_barrier_timeout_right_proc
        PRIVATE
            sce_base
            sce_mesh_common
    )
    target_compile_features(mesh_barrier_timeout_right_proc PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_barrier_timeout_right_proc)

    add_executable(mesh_barrier_timeout_e2e
        mesh/test_mesh_barrier_timeout_e2e.cpp
    )
    target_compile_definitions(mesh_barrier_timeout_e2e
        PRIVATE
            MESH_BARRIER_TIMEOUT_ROOT_BIN="$<TARGET_FILE:mesh_barrier_timeout_root_proc>"
            MESH_BARRIER_TIMEOUT_RIGHT_BIN="$<TARGET_FILE:mesh_barrier_timeout_right_proc>"
    )
    add_dependencies(mesh_barrier_timeout_e2e
        mesh_barrier_timeout_root_proc
        mesh_barrier_timeout_right_proc
    )
    target_compile_features(mesh_barrier_timeout_e2e PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_barrier_timeout_e2e)

    add_test(NAME mesh_barrier_timeout_fires_e2e
             COMMAND mesh_barrier_timeout_e2e fires)
    add_test(NAME mesh_barrier_timeout_cancels_e2e
             COMMAND mesh_barrier_timeout_e2e cancels)
    # The rule-12 e2e, the barrier-timeout fires/cancels pair, and any
    # future motor-partition harness share the same shm channel name
    # (`/sce_p21_motor_right_motor_left`, derived from the partition
    # identifiers that both deploy yamls reuse). `ctest -j` against
    # that shared segment races on `shm_unlink` and `Mode::Create`.
    # The RESOURCE_LOCK serialises the family so each test owns the
    # channel end-to-end; test-wise cost is a few seconds on parallel
    # runs, correctness-wise the lock removes a latent CI flake.
    set_tests_properties(
        mesh_partition_rule12_e2e
        mesh_barrier_timeout_fires_e2e
        mesh_barrier_timeout_cancels_e2e
        PROPERTIES RESOURCE_LOCK motor_partition_shm
    )

    # ── SCE_MESH §9.5: <invoke type="sce:mesh-rpc"> plumbing verification ──
    # Byte-golden regression for `invoke_sites` threading from analyzer
    # through codegen::TargetContext into the transport template. A drop of
    # that plumbing (e.g. TargetContext field removed) yields a router
    # without invokeMeshRpc / cancelMeshRpc — this test fails to link.
    set(MESH_INVOKE_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_invoke_generated")

    # Both machines with the same deploy, so the §9.5 round-trip test can
    # host two linked routers in-process: the deploy declares a
    # motor_invoke → #brake_invoke local binding, which gives the receiver
    # side of the round-trip the TransportRouter class it instantiates.
    set(MESH_INVOKE_HEADERS "")
    foreach(_machine brake_invoke motor_invoke)
        sce_codegen_generation(_MESH_INVOKE_${_machine}
            DOCUMENT "${MESH_TEST_DIR}/${_machine}.scxml"
            OUTPUT_DIR "${MESH_INVOKE_OUTPUT_DIR}" LANGUAGE cpp
            DEPLOY "${MESH_TEST_DIR}/deploy_invoke.yaml"
            COMMENT "Mesh: Generating ${_machine} (§9.5 invoke plumbing)")
        list(APPEND MESH_INVOKE_HEADERS ${_MESH_INVOKE_${_machine}_HEADERS})
    endforeach()

    add_executable(mesh_invoke_compile_test
        mesh/test_mesh_invoke_compile.cpp
        ${MESH_INVOKE_HEADERS}
    )

    target_include_directories(mesh_invoke_compile_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_INVOKE_OUTPUT_DIR}
    )

    target_link_libraries(mesh_invoke_compile_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_invoke_compile_test PRIVATE cxx_std_17)
    sce_pin_cxx17(mesh_invoke_compile_test)

    apply_sce_test_policies(mesh_invoke_compile_test)

    add_test(NAME mesh_invoke_compile_verification COMMAND mesh_invoke_compile_test)

    # ── SCE_MESH §9.6 Session F scaffold — SESSION_F_NOT_IMPLEMENTED ─
    # Closes the silent-broken window declared in SCE_MESH.md §9.6
    # line 1396: documents using `<invoke type="scxml" src="#peer">`
    # parse cleanly; until Session F lands the wire runtime (patterns
    # 14-20), the parent must raise `error.execution` with reason
    # `SESSION_F_NOT_IMPLEMENTED` per §10.7.1. Exercises the full
    # chain — classifier (`inject_partition_context_for` marks the
    # invoke via `remote_mesh_target`), template filter
    # (`scxml_remote` routes to the raise site), codegen emission
    # (entry-action `engine.raise(Error_execution, ...)`), and the
    # parent's runtime observation via a transition on
    # `error.execution`. No transport — the raise is local.
    set(MESH_SESSION_F_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_generated")

    sce_codegen_generation(_MESH_SESSION_F_PARENT
        DOCUMENT "${MESH_TEST_DIR}/parent_session_f.scxml"
        OUTPUT_DIR "${MESH_SESSION_F_OUTPUT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f.yaml"
        COMMENT "Mesh §9.6: Generating parent_session_f (Session F scaffold)")

    add_executable(mesh_session_f_not_implemented_test
        mesh/test_mesh_session_f_not_implemented.cpp
        ${_MESH_SESSION_F_PARENT_HEADERS}
    )

    target_include_directories(mesh_session_f_not_implemented_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_not_implemented_test
        PRIVATE
            sce_runtime
    )

    target_compile_features(mesh_session_f_not_implemented_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_not_implemented_test)

    add_test(NAME mesh_session_f_not_implemented_verification
             COMMAND mesh_session_f_not_implemented_test)

    # ── SCE_MESH §9.6 Session F wire round-trip ───────────────────
    # Exercises the transport-present half of the §9.6 line 1396
    # contract: parent emits wire-14 InvokeStart via shm, the worker's
    # `pumpScxmlInvokeRequests` routes it to `WorkerSessionHost`, which
    # instantiates an AOT child and answers wire-15 InvokeStarted then
    # wire-18 InvokeDone; the parent raises `done.invoke.*` and its
    # transition observes it. Single-process test — both routers share
    # the host process so the shm segments exchange data without fork.
    # Complements the transport-absent test above, which takes the
    # local SESSION_F_TRANSPORT_UNAVAILABLE raise instead.
    set(MESH_SESSION_F_WIRED_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_wired_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_WIRED_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_WIRED_OUTPUT_DIR}"
        MACHINES parent_session_f_wired worker_session_f_wired
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_wired.yaml"
        LABEL "Mesh §9.6")

    add_executable(mesh_session_f_wire_roundtrip_test
        mesh/test_mesh_session_f_wire_roundtrip.cpp
        ${MESH_SESSION_F_WIRED_HEADERS}
    )

    target_include_directories(mesh_session_f_wire_roundtrip_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_WIRED_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_wire_roundtrip_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_wire_roundtrip_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_wire_roundtrip_test)

    add_test(NAME mesh_session_f_wire_roundtrip
             COMMAND mesh_session_f_wire_roundtrip_test)

    # ── SCE_MESH §9.6 WorkerSessionHost unit tests ────────────────
    # Drives the worker's `WorkerSessionHost::onWire14` directly with a
    # recording publisher, reusing the generated headers above: no router
    # is constructed, so no shm segment is opened. Pins that a wire-14
    # whose `<parent_machine>:<invoke_id>` is no XML Nmtoken brings no
    # child session up and is answered as a failed bring-up (§9.3,
    # wire-20 then wire-18).
    add_executable(mesh_worker_session_host_test
        mesh/WorkerSessionHostTest.cpp
        ${MESH_SESSION_F_WIRED_HEADERS}
    )

    target_include_directories(mesh_worker_session_host_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_WIRED_OUTPUT_DIR}
    )

    target_link_libraries(mesh_worker_session_host_test
        PRIVATE
            sce_runtime
            sce_mesh_common
            GTest::gtest_main
            pthread
    )

    target_compile_features(mesh_worker_session_host_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_worker_session_host_test)

    add_test(NAME mesh_worker_session_host_verification COMMAND mesh_worker_session_host_test)

    # ── SCE_MESH §9.6.6 rule 3 cross-partition synth override ─────
    # Closes §16.9 F exit criterion #4: "Inline <content> synthesized
    # child executes on a different partition." Unlike the §9.6.2
    # author-declared pair above (parent + worker both in source), here
    # the child's document is written by the parent's generation, into its
    # output directory. To keep tests/mesh/ source-tree clean, the parent
    # + deploy.yaml are staged into the build output dir first, so the
    # child's document lands inside the build tree. Three stages (staging →
    # parent generation → the child's partition's generation): the child's
    # `.scxml` is an intermediate output, not an author input.
    #
    # Each file has one producer. The deploy places the child on its own
    # partition, so its machine is that partition's: the parent's
    # generation writes the child's document and not its machine
    # (`ScxmlInvokeInfo::carries_a_child_written_with_its_parent`), and
    # stage 3 alone writes the child's machine and transport, shaped as a
    # peer. The parent's generation wrote the child's header as well, shaped
    # for a parent in its own process, and stage 3 then overwrote the file
    # its rule declared.
    #
    # No file of either generation is named here. Both are the generator's
    # answer, asked of the parent's document when the tree is configured
    # (`sce_codegen_plan` with CHILD_GENERATIONS): the parent's run, and the
    # run of the child's partition, which the generator plans from the
    # document the parent's run would write, with the arguments it states
    # for it (`--deploy`).
    set(MESH_SYNTH_OVERRIDE_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_synth_invoke_override_generated")

    # Stage 1: stage the author inputs into the build dir when the tree is
    # configured, because the parent's generation is planned from the staged
    # document. `configure_file` makes an edit to either reconfigure the
    # tree, which is when the plan is asked again.
    file(MAKE_DIRECTORY "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}")
    configure_file("${MESH_TEST_DIR}/parent_synth_inline.scxml"
        "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}/parent_synth_inline.scxml" COPYONLY)
    configure_file("${MESH_TEST_DIR}/deploy_synth_inline.yaml"
        "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}/deploy_synth_inline.yaml" COPYONLY)

    # Stages 2 and 3, from one call. Stage 2 is the parent's generation: what
    # it writes (its machine and transport, the child's document) is declared
    # from the generator's answer (`sce_codegen_generation`,
    # cmake/SCECodegenPlan.cmake), not listed here.
    #
    # Stage 3 is the child's partition's generation, with --deploy, from the
    # document stage 2 wrote. Running against it engages
    # `classify_remote_scxml_invokes` and `collect_scxml_remote_peers` on the
    # child's model; the §9.6.6 rule-3 infix inversion inside the latter adds
    # the parent as an inbound peer, flipping `is_remote_invoke_target=true`.
    # Codegen then picks the non-templated WorkerSessionHost shape. This is
    # NOT the `--as-child` path used by `w3c_static_generated`: that path
    # assumes a local-child shape, which would skip the mesh transport
    # emission this test exercises. It owns the child's machine and
    # transport, which no other rule writes. It is the generation the
    # parent's plan holds for the child (`--plan-children` plans the run of
    # each partition the deploy places an in-line child on, from the
    # document the parent's run would write), which CHILD_GENERATIONS
    # declares beside the parent's with the arguments the plan states, and
    # it waits for the parent's machine as well as the child's document, as
    # every planned child generation waits for the generation that writes
    # its document. The deploy it reads is one the parent's generation
    # depends on, and that generation rewrites the document this one reads.
    # The headers the call hands back are both generations'.
    sce_codegen_generation(_MESH_SYNTH_OVERRIDE_PARENT
        DOCUMENT "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}/parent_synth_inline.scxml"
        OUTPUT_DIR "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}/deploy_synth_inline.yaml"
        CHILD_GENERATIONS
        COMMENT "Mesh §9.6.6: Generating parent_synth_inline and the document of its child")

    add_executable(mesh_synth_invoke_override_e2e_test
        mesh/test_mesh_synth_invoke_override_e2e.cpp
        ${_MESH_SYNTH_OVERRIDE_PARENT_HEADERS}
    )

    target_include_directories(mesh_synth_invoke_override_e2e_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SYNTH_OVERRIDE_OUTPUT_DIR}
    )

    target_link_libraries(mesh_synth_invoke_override_e2e_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_synth_invoke_override_e2e_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_synth_invoke_override_e2e_test)

    add_test(NAME mesh_synth_invoke_override_e2e
             COMMAND mesh_synth_invoke_override_e2e_test)

    # ── SCE_MESH §9.6.2 wire-16 + §9.6.4 finalize verification ─────
    # Parent has `datamodel="lua"` so its codegen emits script engine;
    # worker is a remote inbound peer so its codegen hits the new
    # `is_remote_invoke_target=true` shape — `<send target="#_parent">`
    # routes through `performMeshSend` → adapter's mesh callback →
    # wire-16 envelope. `<finalize>` fires before the parent's
    # transition selection (W3C §6.5) and the cond-guarded transition
    # observes the flipped datamodel variable.
    set(MESH_SESSION_F_EVENTFUL_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_eventful_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_EVENTFUL_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_EVENTFUL_OUTPUT_DIR}"
        MACHINES parent_session_f_eventful worker_session_f_eventful
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_eventful.yaml"
        LABEL "Mesh §9.6.2 eventful")

    add_executable(mesh_session_f_eventful_test
        mesh/test_mesh_session_f_eventful.cpp
        ${MESH_SESSION_F_EVENTFUL_HEADERS}
    )

    target_include_directories(mesh_session_f_eventful_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_EVENTFUL_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_eventful_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_eventful_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_eventful_test)

    add_test(NAME mesh_session_f_eventful
             COMMAND mesh_session_f_eventful_test)

    # ── SCE_MESH §9.6.3 origin endpoints: a reply reaches the sender ──
    # The parent answers the child's `ping` by sending `pong` to the
    # event's origin, the child session's endpoint, with the SCXML
    # processor's type (wire-17); the child answers `ack` to the origin of
    # `pong`, the parent session's endpoint (wire-16). docs/adr/0090.
    set(MESH_SESSION_F_REPLY_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_reply_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_REPLY_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_REPLY_OUTPUT_DIR}"
        MACHINES parent_session_f_reply worker_session_f_reply
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_reply.yaml"
        LABEL "Mesh §9.6.3 reply round trip")

    add_executable(mesh_session_f_reply_test
        mesh/test_mesh_session_f_reply.cpp
        ${MESH_SESSION_F_REPLY_HEADERS}
    )

    target_include_directories(mesh_session_f_reply_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_REPLY_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_reply_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_reply_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_reply_test)

    add_test(NAME mesh_session_f_reply
             COMMAND mesh_session_f_reply_test)

    # ── SCE_MESH §9.6.5 autoforward="true" verification (wire-17) ──
    # Parent autoforwards external `trigger` onto the child; child
    # transitions to `<final>` and wire-18 fires.
    set(MESH_SESSION_F_AUTOFWD_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_autoforward_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_AUTOFWD_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_AUTOFWD_OUTPUT_DIR}"
        MACHINES parent_session_f_autoforward worker_session_f_autoforward
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_autoforward.yaml"
        LABEL "Mesh §9.6.5 autoforward")

    add_executable(mesh_session_f_autoforward_test
        mesh/test_mesh_session_f_autoforward.cpp
        ${MESH_SESSION_F_AUTOFWD_HEADERS}
    )

    target_include_directories(mesh_session_f_autoforward_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_AUTOFWD_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_autoforward_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_autoforward_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_autoforward_test)

    add_test(NAME mesh_session_f_autoforward
             COMMAND mesh_session_f_autoforward_test)

    # ── SCE_MESH §9.6 wire-19 InvokeCancel verification ────────────
    # Parent exits the invoking state via `<transition event="stop">`;
    # onexit emits wire-19. Worker adapter cancels and erases session.
    set(MESH_SESSION_F_CANCEL_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_cancel_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_CANCEL_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_CANCEL_OUTPUT_DIR}"
        MACHINES parent_session_f_cancel worker_session_f_cancel
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_cancel.yaml"
        LABEL "Mesh §9.6 cancel")

    add_executable(mesh_session_f_cancel_test
        mesh/test_mesh_session_f_cancel.cpp
        ${MESH_SESSION_F_CANCEL_HEADERS}
    )

    target_include_directories(mesh_session_f_cancel_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_CANCEL_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_cancel_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_cancel_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_cancel_test)

    add_test(NAME mesh_session_f_cancel
             COMMAND mesh_session_f_cancel_test)

    # ── SCE_MESH §16.7 row 5 sub-atomic C peer-down emit ──────────
    # Parent has a §9.6 `<invoke type="scxml">` and an
    # `<transition event="error.communication" target="lost"/>`. The
    # test driver posts `InboxPeerLost` to the parent's inbox from a
    # thread of its own, as the TransportRouter peer-down handlers
    # (Zenoh liveliness DELETE, SOMEIP machine availability) do in
    # production, and the owner applies it with the Policy's
    # `failScxmlRemoteInvokesForPeer`. Verifies that contract: erase
    # the activeInvokes_ entry, raise
    # `error.communication{INVOKE_CHILD_LOST,...}` on the external
    # queue, idempotent on repeat call.
    set(MESH_SESSION_F_PEER_DROP_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_peer_drop_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_PEER_DROP_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_PEER_DROP_OUTPUT_DIR}"
        MACHINES parent_session_f_peer_drop worker_session_f_peer_drop
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_peer_drop.yaml"
        LABEL "Mesh §16.7 row 5 sub-atomic C")

    add_executable(mesh_session_f_peer_drop_test
        mesh/test_mesh_session_f_peer_drop.cpp
        ${MESH_SESSION_F_PEER_DROP_HEADERS}
    )

    target_include_directories(mesh_session_f_peer_drop_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_PEER_DROP_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_peer_drop_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_peer_drop_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_peer_drop_test)

    add_test(NAME mesh_session_f_peer_drop
             COMMAND mesh_session_f_peer_drop_test)

    # ── SCE_MESH §9.6.2 wire-18 donedata (W3C SCXML 5.5 / 6.3.1) ──
    # Three machines: parent sequentially invokes one worker whose
    # `<donedata>` is a `<param>` and a second worker whose `<donedata>`
    # is a `<content expr>`. Closes the c06fae17 deferral
    # (`ChildSessionAdapter::getDonedata()` previously returned empty)
    # and the f3aa83ba `(void)donedata;` marker in the wire-18 receive
    # branch. Both branches round-trip through
    # `StaticExecutionEngine::stashDonedataAtFinal` on the worker engine
    # and `EventDataHelper::jsonStringToScriptValue` on the parent.
    set(MESH_SESSION_F_DONEDATA_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_donedata_generated")

    sce_mesh_fixture_generations(MESH_SESSION_F_DONEDATA_HEADERS
        OUTPUT_DIR "${MESH_SESSION_F_DONEDATA_OUTPUT_DIR}"
        MACHINES parent_session_f_donedata worker_session_f_donedata_param
                 worker_session_f_donedata_content worker_session_f_donedata_nested
        DEPLOY "${MESH_TEST_DIR}/deploy_session_f_donedata.yaml"
        LABEL "Mesh §9.6.2 donedata")

    add_executable(mesh_session_f_donedata_test
        mesh/test_mesh_session_f_donedata.cpp
        ${MESH_SESSION_F_DONEDATA_HEADERS}
    )

    target_include_directories(mesh_session_f_donedata_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SESSION_F_DONEDATA_OUTPUT_DIR}
    )

    target_link_libraries(mesh_session_f_donedata_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_session_f_donedata_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_session_f_donedata_test)

    add_test(NAME mesh_session_f_donedata
             COMMAND mesh_session_f_donedata_test)

    # ── SCE_MESH §9.5 srcexpr compile verification ──────────────
    # Forces the srcexpr `{% if invoke_info.srcexpr %}` branches in
    # entry_exit_actions.jinja2 + state_machine.jinja2 to render and
    # compile. Until this fixture landed, no SCXML in-tree used
    # `<invoke type="sce:mesh-rpc" srcexpr="...">`, so the
    # srcexpr code sat "built but unconsumed" — the member declaration
    # was even trapped inside the scxml/hybrid guard until this session
    # moved it out. Compile-only test with sce_scripting linked so the
    # generated `assertScriptSession()` + `evaluateExpression(...)` calls
    # resolve without pulling a concrete engine at runtime.
    set(MESH_SRCEXPR_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_srcexpr_generated")

    # The client with the deploy (§9.5 srcexpr runtime target and its
    # plumbing), the receiver without one.
    sce_mesh_fixture_generations(_MESH_SRCEXPR_CLIENT_HEADERS
        OUTPUT_DIR "${MESH_SRCEXPR_OUTPUT_DIR}" MACHINES srcexpr_client
        DEPLOY "${MESH_TEST_DIR}/deploy_srcexpr.yaml" LABEL "Mesh srcexpr")
    sce_mesh_fixture_generations(_MESH_SRCEXPR_MOTOR_HEADERS
        OUTPUT_DIR "${MESH_SRCEXPR_OUTPUT_DIR}" MACHINES motor_srcexpr
        LABEL "Mesh srcexpr")

    add_executable(mesh_srcexpr_compile_test
        mesh/test_mesh_srcexpr_compile.cpp
        ${_MESH_SRCEXPR_CLIENT_HEADERS}
        ${_MESH_SRCEXPR_MOTOR_HEADERS}
    )

    target_include_directories(mesh_srcexpr_compile_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SRCEXPR_OUTPUT_DIR}
    )

    # The generated srcexpr entry block evaluates in the script session the
    # machine's start established, whose engine resolves through `ScriptEngineProvider::getScriptEngine()` in
    # sce_scripting — the tier this links, and nothing above it. It used
    # to link sce_runtime as well, because the scripting tier called back
    # into it (EventRaiserService, Event, StateMachine) and naming the
    # interpreter resolved that only under an order-insensitive linker:
    # GNU ld refused mesh_synth_invoke_override_e2e_test for exactly this
    # on 2026-09-24. With no sce_runtime here, a back-edge that returns
    # fails this link under every linker.
    target_link_libraries(mesh_srcexpr_compile_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_srcexpr_compile_test PRIVATE cxx_std_17)
    sce_pin_cxx17(mesh_srcexpr_compile_test)

    apply_sce_test_policies(mesh_srcexpr_compile_test)

    add_test(NAME mesh_srcexpr_compile_verification COMMAND mesh_srcexpr_compile_test)

    # ── SCE_MESH §9.5 srcexpr target miss runtime verification ──
    # Runtime counterpart to mesh_srcexpr_compile_verification. The
    # compile test takes method pointers but never executes the raise
    # path; this fixture drives the §9.5 L1340 / §10.7.1 pre-envelope
    # setup-fault tier end-to-end — srcexpr resolves to a name absent
    # from deploy.yaml, performMeshInvoke returns false, and the
    # single error.execution raise fires. The scxml's `observe` state
    # also traps a 35340cc7 double-raise regression via a transition
    # to `double_raise_detected`.
    #
    # Same linkage as mesh_srcexpr_compile_test (sce_base +
    # sce_scripting + sce_mesh_common): the script engine that
    # machine's start establishes its session in, and no interpreter.
    set(MESH_SRCEXPR_MISS_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_srcexpr_miss_generated")

    # The client with the deploy, the phantom binding's stub without one.
    sce_mesh_fixture_generations(_MESH_SRCEXPR_MISS_CLIENT_HEADERS
        OUTPUT_DIR "${MESH_SRCEXPR_MISS_OUTPUT_DIR}" MACHINES srcexpr_miss
        DEPLOY "${MESH_TEST_DIR}/deploy_srcexpr_miss.yaml" LABEL "Mesh srcexpr miss")
    sce_mesh_fixture_generations(_MESH_SRCEXPR_MISS_MOTOR_HEADERS
        OUTPUT_DIR "${MESH_SRCEXPR_MISS_OUTPUT_DIR}" MACHINES motor_srcexpr
        LABEL "Mesh srcexpr miss")

    add_executable(mesh_srcexpr_miss_test
        mesh/test_mesh_srcexpr_miss.cpp
        ${_MESH_SRCEXPR_MISS_CLIENT_HEADERS}
        ${_MESH_SRCEXPR_MISS_MOTOR_HEADERS}
    )

    target_include_directories(mesh_srcexpr_miss_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SRCEXPR_MISS_OUTPUT_DIR}
    )

    target_link_libraries(mesh_srcexpr_miss_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_srcexpr_miss_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_srcexpr_miss_test)

    add_test(NAME mesh_srcexpr_miss_verification COMMAND mesh_srcexpr_miss_test)

    # Round-trip runtime verification: exercises mesh-rpc end-to-end with
    # two linked routers in-process so an integration-level regression
    # (silent drop of auto-propagated _event.invokeid, dispatchToSender
    # not reached via linkTo, InvokeCorrelation not firing done.invoke)
    # surfaces here as brake stuck outside State::Ok. Separate TU from
    # the compile-only fixture so the two failure modes stay distinguishable.
    add_executable(mesh_invoke_rpc_runtime_test
        mesh/test_mesh_invoke_rpc_runtime.cpp
        ${MESH_INVOKE_HEADERS}
    )

    target_include_directories(mesh_invoke_rpc_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_INVOKE_OUTPUT_DIR}
    )

    # brake_invoke's done.invoke guard is ECMAScript, so the driver injects
    # the build's engine; ScriptEngineProvider is in sce_scripting, and no
    # interpreter is linked (the tier mesh_srcexpr_miss_test links).
    target_link_libraries(mesh_invoke_rpc_runtime_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_invoke_rpc_runtime_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_invoke_rpc_runtime_test)

    add_test(NAME mesh_invoke_rpc_runtime_verification COMMAND mesh_invoke_rpc_runtime_test)

    # ── SCE_MESH §9.5 round trip whose reply is a delayed <send> to a peer ──
    # W3C SCXML 6.2: the delay postpones the reply without changing where it
    # goes. Its own documents, because the reply site is the thing under test
    # and the immediate pair above must keep its immediate reply: one pair
    # writes the peer in `target`, the `_expr` pair reads it from `targetexpr`.
    set(MESH_DELAYED_REPLY_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_delayed_reply_generated")
    sce_mesh_fixture_generations(MESH_DELAYED_REPLY_HEADERS
        OUTPUT_DIR "${MESH_DELAYED_REPLY_OUTPUT_DIR}"
        MACHINES brake_delayed_reply motor_delayed_reply
                 brake_delayed_reply_expr motor_delayed_reply_expr
        DEPLOY "${MESH_TEST_DIR}/deploy_delayed_reply.yaml"
        LABEL "Mesh §9.5 delayed reply")

    add_executable(mesh_delayed_reply_runtime_test
        mesh/test_mesh_delayed_reply_runtime.cpp
        ${MESH_DELAYED_REPLY_HEADERS}
    )

    target_include_directories(mesh_delayed_reply_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_DELAYED_REPLY_OUTPUT_DIR}
    )

    # sce_runtime for the script engine the `targetexpr` responder evaluates.
    target_link_libraries(mesh_delayed_reply_runtime_test
        PRIVATE
            sce_runtime
            sce_mesh_common
    )

    target_compile_features(mesh_delayed_reply_runtime_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_delayed_reply_runtime_test)

    add_test(NAME mesh_delayed_reply_runtime_verification COMMAND mesh_delayed_reply_runtime_test)

    # §9.5 correlation scope: adjudicates the §14.6 "Same-target
    # constraint" clause against the runtime. A reply carrying a live
    # invoke_id but a source that is not the invoke's target — and not
    # any machine in the topology — is injected into the client router.
    # Two control arms (correct source / novel invoke_id) isolate the
    # correlation axis so the verdict cannot be a fixture artifact.
    add_executable(mesh_cross_target_rpc_reply_test
        mesh/test_mesh_cross_target_rpc_reply.cpp
        ${MESH_INVOKE_HEADERS}
    )

    target_include_directories(mesh_cross_target_rpc_reply_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_INVOKE_OUTPUT_DIR}
    )

    # Same engine tier as mesh_invoke_rpc_runtime_test (brake_invoke guard).
    target_link_libraries(mesh_cross_target_rpc_reply_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_cross_target_rpc_reply_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_cross_target_rpc_reply_test)

    add_test(NAME mesh_cross_target_rpc_reply_verification
             COMMAND mesh_cross_target_rpc_reply_test)

    # ── SCE_MESH §9.5 under `datamodel="sce-static"` (docs/adr/0005, decision 5) ──
    # The `<param>`s of a Mesh request are read from the machine's own fields when
    # the invocation starts. The machine has no script engine, and the test is
    # linked without one: the link is the proof that no param reached an engine.
    # The request is observed where the router hands it to its link, so no
    # transport is involved; the peer is only the machine type the router is
    # parameterised on.
    set(MESH_STATIC_INVOKE_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_static_invoke_generated")
    sce_mesh_fixture_generations(MESH_STATIC_INVOKE_HEADERS
        OUTPUT_DIR "${MESH_STATIC_INVOKE_OUTPUT_DIR}"
        MACHINES brake_static_invoke motor_static_invoke
        DEPLOY "${MESH_TEST_DIR}/deploy_static_invoke.yaml"
        LABEL "Mesh §9.5 static invoke")

    add_executable(mesh_static_invoke_request_test
        mesh/test_mesh_static_invoke_request.cpp
        ${MESH_STATIC_INVOKE_HEADERS}
    )

    # The checked arithmetic a static machine's params use (`sce/forge/algorithm.h`)
    # arrives with sce_base, which carries sce_forge_runtime through sce_core.
    target_include_directories(mesh_static_invoke_request_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_STATIC_INVOKE_OUTPUT_DIR}
    )

    target_link_libraries(mesh_static_invoke_request_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_static_invoke_request_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_static_invoke_request_test)

    add_test(NAME mesh_static_invoke_request_verification
             COMMAND mesh_static_invoke_request_test)

    # ── The same request naming its peer by `srcexpr` (docs/adr/0005, decision 7) ──
    # The peer is a string the machine computes from its own fields when the
    # invocation starts, looked up among the bindings the deployment declares. The
    # test is linked without a script engine for the reason the one above is.
    set(MESH_STATIC_SRCEXPR_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_static_srcexpr_generated")
    sce_mesh_fixture_generations(MESH_STATIC_SRCEXPR_HEADERS
        OUTPUT_DIR "${MESH_STATIC_SRCEXPR_OUTPUT_DIR}"
        MACHINES brake_static_srcexpr motor_static_srcexpr
        DEPLOY "${MESH_TEST_DIR}/deploy_static_srcexpr.yaml"
        LABEL "Mesh §9.5 static srcexpr")

    add_executable(mesh_static_invoke_srcexpr_test
        mesh/test_mesh_static_invoke_srcexpr.cpp
        ${MESH_STATIC_SRCEXPR_HEADERS}
    )

    target_include_directories(mesh_static_invoke_srcexpr_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_STATIC_SRCEXPR_OUTPUT_DIR}
    )

    target_link_libraries(mesh_static_invoke_srcexpr_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_static_invoke_srcexpr_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_static_invoke_srcexpr_test)

    add_test(NAME mesh_static_invoke_srcexpr_verification
             COMMAND mesh_static_invoke_srcexpr_test)

    # §9.5 deadline expiry: motor never replies, 50ms deadline fires
    # error.invoke on the scheduler thread, which posts it to brake's inbox
    # (docs/adr/0084). The inbox is what orders the scheduler thread's post
    # before the main thread's step(), so this test builds without
    # SCE_THREAD_SAFE: no queue of the engine is touched off its owner.
    add_executable(mesh_invoke_deadline_test
        mesh/test_mesh_invoke_deadline_expiry.cpp
        ${MESH_INVOKE_HEADERS}
    )

    target_include_directories(mesh_invoke_deadline_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_INVOKE_OUTPUT_DIR}
    )

    # Same engine tier as mesh_invoke_rpc_runtime_test (brake_invoke guard).
    target_link_libraries(mesh_invoke_deadline_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_invoke_deadline_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_invoke_deadline_test)

    add_test(NAME mesh_invoke_deadline_expiry_verification COMMAND mesh_invoke_deadline_test)

    # §9.5 cancel via abort: brake exits Computing on `abort`, onexit
    # cancels the correlation. Late reply from motor is silently dropped.
    add_executable(mesh_invoke_cancel_test
        mesh/test_mesh_invoke_cancel_abort.cpp
        ${MESH_INVOKE_HEADERS}
    )

    target_include_directories(mesh_invoke_cancel_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_INVOKE_OUTPUT_DIR}
    )

    # Same engine tier as mesh_invoke_rpc_runtime_test (brake_invoke guard).
    target_link_libraries(mesh_invoke_cancel_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
    )

    target_compile_features(mesh_invoke_cancel_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_invoke_cancel_test)

    add_test(NAME mesh_invoke_cancel_abort_verification COMMAND mesh_invoke_cancel_test)

    # ── shm_transport compile verification ──────────────
    set(MESH_SHM_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_shm_generated")

    # brake with the shm deploy, motor without one.
    sce_codegen_generation(_MESH_SHM_BRAKE
        DOCUMENT "${MESH_TEST_DIR}/brake.scxml" OUTPUT_DIR "${MESH_SHM_OUTPUT_DIR}" LANGUAGE cpp
        DEPLOY "${MESH_TEST_DIR}/deploy_shm.yaml"
        COMMENT "Mesh shm: Generating brake (shm transport)")
    sce_codegen_generation(_MESH_SHM_MOTOR
        DOCUMENT "${MESH_TEST_DIR}/motor.scxml" OUTPUT_DIR "${MESH_SHM_OUTPUT_DIR}" LANGUAGE cpp
        COMMENT "Mesh shm: Generating motor")

    add_executable(mesh_shm_compile_test
        mesh/test_mesh_shm.cpp
        ${_MESH_SHM_BRAKE_HEADERS}
        ${_MESH_SHM_MOTOR_HEADERS}
    )

    target_include_directories(mesh_shm_compile_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SHM_OUTPUT_DIR}
    )

    target_link_libraries(mesh_shm_compile_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_shm_compile_test PRIVATE cxx_std_17)
    sce_pin_cxx17(mesh_shm_compile_test)

    apply_sce_test_policies(mesh_shm_compile_test)

    add_test(NAME mesh_shm_compile_verification COMMAND mesh_shm_compile_test)

    # ── local_transport runtime verification ─────────────────────
    # Exercises the full send chain: brake <send target="#motor"/>
    # → engine.raiseExternal → onMeshSend → router.wireTo lambda
    # → motor.processEvent. Compile-only tests cannot catch a missing
    # callback wire-up; this one fails if the chain regresses.
    add_executable(mesh_local_runtime_test
        mesh/test_mesh_local_runtime.cpp
        ${MESH_LOCAL_HEADERS}
    )

    target_include_directories(mesh_local_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_OUTPUT_DIR}
    )

    target_link_libraries(mesh_local_runtime_test
        PRIVATE
            sce_base
            sce_mesh_common
    )

    target_compile_features(mesh_local_runtime_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_local_runtime_test)

    add_test(NAME mesh_local_runtime_verification COMMAND mesh_local_runtime_test)

    # ── EventQueueBridge runtime verification ────────────────────
    # The bridge is the forge runtime's SCQ queue. mesh_compile_test only
    # checks that it compiles; this runs it: capacity and order, the places
    # it hands out, and many producer threads against one consumer losing
    # nothing and reordering nothing.
    if(NOT TARGET Threads::Threads)
        find_package(Threads REQUIRED)
    endif()
    add_executable(mesh_event_queue_bridge_test
        mesh/test_mesh_event_queue_bridge.cpp
    )

    target_include_directories(mesh_event_queue_bridge_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
    )

    target_link_libraries(mesh_event_queue_bridge_test
        PRIVATE
            sce_mesh_common
            Threads::Threads
    )

    target_compile_features(mesh_event_queue_bridge_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_event_queue_bridge_test)

    add_test(NAME mesh_event_queue_bridge_verification COMMAND mesh_event_queue_bridge_test)

    # ── shm_transport runtime verification (fork-based) ──────────
    # Parent sends via router; child opens shm and drains. Proves
    # READY_MAGIC handshake, end-to-end event delivery, and
    # shm_unlink ownership across process boundary.
    add_executable(mesh_shm_runtime_test
        mesh/test_mesh_shm_runtime.cpp
        ${_MESH_SHM_BRAKE_HEADERS}
        ${_MESH_SHM_MOTOR_HEADERS}
    )

    target_include_directories(mesh_shm_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SHM_OUTPUT_DIR}
    )

    target_link_libraries(mesh_shm_runtime_test
        PRIVATE
            sce_base
            sce_mesh_common
            rt       # POSIX shm_open / shm_unlink
            pthread
    )

    target_compile_features(mesh_shm_runtime_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_shm_runtime_test)

    add_test(NAME mesh_shm_runtime_verification COMMAND mesh_shm_runtime_test)
    set_tests_properties(mesh_shm_runtime_verification PROPERTIES
        TIMEOUT 30
        # The channel name "/sce_brake_motor" is fixed by the test's
        # deploy_shm.yaml, so parallel ctest invocations would collide
        # on a single POSIX shm object. Real deployments assign unique
        # names per binding; for testing we serialize with RESOURCE_LOCK.
        RESOURCE_LOCK sce_mesh_shm_brake_motor)

    # ── Session E2-1: custom_tcp reference transport (SCE_MESH.md §16.8.3)
    # Proves end-to-end FireForget across a real TCP loopback connection
    # plus per-sender FIFO conformance over 100 sequential sends. Uses
    # the same brake/motor SCXML as the local/shm tests but with two
    # routers and a CBOR-framed TCP wire.
    set(MESH_TCP_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_custom_tcp_generated")

    # Loopback port the harness binds. Cache variable so a developer
    # whose workstation already owns the default can override at
    # configure time (`-DSCE_TEST_CUSTOM_TCP_PORT=55822`). The same
    # value is substituted into deploy_custom_tcp.yaml.in via
    # configure_file AND propagated to the test binary as a compile
    # macro, so the codegen-baked port and the in-test recording
    # server's port stay in lockstep — diverging them would fail at
    # the test's parse_endpoint regression check.
    # Every fixed port in this file sits BELOW the kernel's ephemeral
    # floor, and that is the whole of the collision defence.
    #
    # These were in the IANA *dynamic* range (49152-65535), chosen for
    # being "not a registered service" — which is true and is the wrong
    # property. Linux hands out 32768-60999 (`ip_local_port_range`) to
    # every `bind(port 0)`, so a fixed port up there is one the kernel
    # may give to any sibling test at any moment. `RESOURCE_LOCK`
    # cannot help: it serialises tests that declare the same lock, and
    # the competitor here is an ephemeral bind that declares nothing.
    #
    # Measured 2026-08-12: `mesh_session_f_crossdev_donedata` failed a
    # full-suite run on `TransportRouter::init` while its own sibling
    # workers held 33837/36605/45821 — and all six fixed ports in this
    # file were in the range, so five of them were unlucky-not-yet
    # rather than safe. `sce-repository-tests/tests/fixed_test_ports.rs` keeps
    # them out of it.
    set(SCE_TEST_CUSTOM_TCP_PORT "20821" CACHE STRING
        "TCP loopback port for the custom_tcp harness test (below the kernel ephemeral floor)")
    # The configured deploy.yaml lives in the build dir, so its `source:`
    # paths must be relative-from-there to the SCXML files in the source
    # tree. (deploy.rs rejects absolute `source:` per the portability
    # contract — TopologyError::AbsoluteSourcePath.) Compute the relative
    # prefix at configure time so out-of-source builds work without
    # hard-coding the layout.
    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_TCP_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_custom_tcp.yaml.in"
        "${MESH_TCP_OUTPUT_DIR}/deploy_custom_tcp.yaml"
        @ONLY)

    sce_mesh_fixture_generations(MESH_TCP_HEADERS
        OUTPUT_DIR "${MESH_TCP_OUTPUT_DIR}"
        MACHINES brake motor
        DEPLOY "${MESH_TCP_OUTPUT_DIR}/deploy_custom_tcp.yaml"
        LABEL "Mesh custom_tcp")

    add_executable(mesh_custom_tcp_runtime_test
        mesh/test_mesh_custom_tcp_runtime.cpp
        ${MESH_TCP_HEADERS}
    )

    target_include_directories(mesh_custom_tcp_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_TCP_OUTPUT_DIR}
    )

    target_link_libraries(mesh_custom_tcp_runtime_test
        PRIVATE
            sce_base
            sce_mesh_common
            pthread
    )

    target_compile_features(mesh_custom_tcp_runtime_test PRIVATE cxx_std_17)
    target_compile_definitions(mesh_custom_tcp_runtime_test PRIVATE
        SCE_TEST_CUSTOM_TCP_PORT=${SCE_TEST_CUSTOM_TCP_PORT})

    apply_sce_test_policies(mesh_custom_tcp_runtime_test)

    add_test(NAME mesh_custom_tcp_runtime_verification
             COMMAND mesh_custom_tcp_runtime_test)
    set_tests_properties(mesh_custom_tcp_runtime_verification PROPERTIES
        TIMEOUT 30
        # Loopback port from SCE_TEST_CUSTOM_TCP_PORT — serialise to
        # avoid bind() collisions when ctest runs in parallel. The lock
        # key includes the port so an override picks a different lock
        # bucket from the default 20821 (matters when a developer runs
        # parallel ctest invocations against different ports).
        RESOURCE_LOCK sce_mesh_custom_tcp_${SCE_TEST_CUSTOM_TCP_PORT})

    # ── custom_tcp multi-pattern realization (SCE_MESH.md §mesh-10.4.4)
    # Sibling of the FireForget test above, differing on exactly one axis:
    # the bindings carry RPC / FieldAccess / PubSub events and motor
    # declares a `server:` block. Proves the patterns the transport
    # advertises are the patterns it actually serves — a capability the
    # registry claims but no template arm realizes is a correctness bug,
    # not a documentation gap.
    set(MESH_TCP_MULTI_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_tcp_multi_generated")

    # Distinct from SCE_TEST_CUSTOM_TCP_PORT so the two custom_tcp tests
    # can run concurrently; each takes its own RESOURCE_LOCK bucket.
    set(SCE_TEST_TCP_MULTI_PORT "20831" CACHE STRING
        "TCP loopback port for the custom_tcp multi-pattern test (below the kernel ephemeral floor)")

    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_TCP_MULTI_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_tcp_multi.yaml.in"
        "${MESH_TCP_MULTI_OUTPUT_DIR}/deploy_tcp_multi.yaml"
        @ONLY)

    sce_mesh_fixture_generations(MESH_TCP_MULTI_HEADERS
        OUTPUT_DIR "${MESH_TCP_MULTI_OUTPUT_DIR}"
        MACHINES brake_tcp_multi motor_tcp_multi
        DEPLOY "${MESH_TCP_MULTI_OUTPUT_DIR}/deploy_tcp_multi.yaml"
        LABEL "Mesh custom_tcp multi-pattern")

    add_executable(mesh_tcp_multipattern_runtime_test
        mesh/test_mesh_tcp_multipattern_runtime.cpp
        ${MESH_TCP_MULTI_HEADERS})

    target_include_directories(mesh_tcp_multipattern_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_TCP_MULTI_OUTPUT_DIR}
    )

    target_link_libraries(mesh_tcp_multipattern_runtime_test
        PRIVATE
            sce_base
            sce_mesh_common
            pthread
    )

    target_compile_features(mesh_tcp_multipattern_runtime_test PRIVATE cxx_std_17)
    target_compile_definitions(mesh_tcp_multipattern_runtime_test PRIVATE
        SCE_TEST_TCP_MULTI_PORT=${SCE_TEST_TCP_MULTI_PORT})

    apply_sce_test_policies(mesh_tcp_multipattern_runtime_test)

    add_test(NAME mesh_tcp_multipattern_verification
             COMMAND mesh_tcp_multipattern_runtime_test)
    set_tests_properties(mesh_tcp_multipattern_verification PROPERTIES
        TIMEOUT 60
        RESOURCE_LOCK sce_mesh_tcp_multi_${SCE_TEST_TCP_MULTI_PORT})

    # ── custom_tcp server response deadline (SCE Mesh §9.5) ──
    # The custom_tcp arm of the deadline matrix. Where SOME/IP fills a
    # slot the protocol reserved (MT_ERROR / E_TIMEOUT), custom_tcp owns
    # its own framing — so what makes the notice correct is not a field
    # but its route: back on the stream the request arrived on, which is
    # exactly the handle the deadline releases.
    set(MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_tcp_server_deadline_generated")

    # Distinct from the two custom_tcp ports above so all three fixtures
    # can run concurrently; each takes its own RESOURCE_LOCK bucket.
    set(SCE_TEST_TCP_SERVER_DEADLINE_PORT "20841" CACHE STRING
        "TCP loopback port for the custom_tcp server-deadline test (below the kernel ephemeral floor)")

    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_tcp_server_deadline.yaml.in"
        "${MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR}/deploy_tcp_server_deadline.yaml"
        @ONLY)

    sce_mesh_fixture_generations(MESH_TCP_SERVER_DEADLINE_HEADERS
        OUTPUT_DIR "${MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR}"
        MACHINES brake_tcp_server_deadline motor_tcp_server_deadline
        DEPLOY "${MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR}/deploy_tcp_server_deadline.yaml"
        LABEL "Mesh custom_tcp server deadline")

    add_executable(mesh_tcp_server_deadline_test
        mesh/test_mesh_tcp_server_deadline.cpp
        ${MESH_TCP_SERVER_DEADLINE_HEADERS})

    target_include_directories(mesh_tcp_server_deadline_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_TCP_SERVER_DEADLINE_OUTPUT_DIR}
            ${MESH_TEST_DIR}
    )

    target_link_libraries(mesh_tcp_server_deadline_test
        PRIVATE
            sce_base
            sce_mesh_common
            pthread
    )

    target_compile_features(mesh_tcp_server_deadline_test PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_tcp_server_deadline_test)

    add_test(NAME mesh_tcp_server_deadline_verification
             COMMAND mesh_tcp_server_deadline_test)
    set_tests_properties(mesh_tcp_server_deadline_verification PROPERTIES
        TIMEOUT 60
        RESOURCE_LOCK sce_mesh_tcp_server_deadline_${SCE_TEST_TCP_SERVER_DEADLINE_PORT})

    # ── custom_tcp machine-lifetime subscription (SCE Mesh §13) ──
    # The fixture the registry's `supports_machine_lifetime_subscribe` flag
    # waited on. Its subscriber document carries zero SCXML `<send>`s, so
    # every frame the router writes is attributable to deploy.yaml
    # `machines.<name>.subscriptions:` and to nothing else — which is what
    # lets the test assert on frame identity rather than on a delivery that
    # several paths could have produced.
    set(MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_tcp_machine_lifetime_generated")

    # Distinct from the custom_tcp ports above so all four fixtures can run
    # concurrently; each takes its own RESOURCE_LOCK bucket.
    set(SCE_TEST_TCP_MACHINE_LIFETIME_PORT "20851" CACHE STRING
        "TCP loopback port for the custom_tcp machine-lifetime subscribe test (below the kernel ephemeral floor)")

    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_tcp_machine_lifetime_subscribe.yaml.in"
        "${MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR}/deploy_tcp_machine_lifetime_subscribe.yaml"
        @ONLY)

    sce_mesh_fixture_generations(MESH_TCP_MACHINE_LIFETIME_HEADERS
        OUTPUT_DIR "${MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR}"
        MACHINES brake_tcp_machine_lifetime_subscribe motor_tcp_machine_lifetime_subscribe
        DEPLOY "${MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR}/deploy_tcp_machine_lifetime_subscribe.yaml"
        LABEL "Mesh custom_tcp machine-lifetime")

    add_executable(mesh_tcp_machine_lifetime_subscribe_test
        mesh/test_mesh_tcp_machine_lifetime_subscribe.cpp
        ${MESH_TCP_MACHINE_LIFETIME_HEADERS})

    target_include_directories(mesh_tcp_machine_lifetime_subscribe_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_TCP_MACHINE_LIFETIME_OUTPUT_DIR}
            ${MESH_TEST_DIR}
    )

    target_link_libraries(mesh_tcp_machine_lifetime_subscribe_test
        PRIVATE
            sce_base
            sce_mesh_common
            pthread
    )

    target_compile_features(mesh_tcp_machine_lifetime_subscribe_test PRIVATE cxx_std_17)
    target_compile_definitions(mesh_tcp_machine_lifetime_subscribe_test PRIVATE
        SCE_TEST_TCP_MACHINE_LIFETIME_PORT=${SCE_TEST_TCP_MACHINE_LIFETIME_PORT})

    apply_sce_test_policies(mesh_tcp_machine_lifetime_subscribe_test)

    add_test(NAME mesh_tcp_machine_lifetime_subscribe_runtime
             COMMAND mesh_tcp_machine_lifetime_subscribe_test)
    set_tests_properties(mesh_tcp_machine_lifetime_subscribe_runtime PROPERTIES
        TIMEOUT 60
        RESOURCE_LOCK sce_mesh_tcp_machine_lifetime_${SCE_TEST_TCP_MACHINE_LIFETIME_PORT})

    # ── Generated mesh code compiles at C++17 (SCE_MESH.md §10.4) ──
    # `sce_mesh_common` declares `cxx_std_17` PUBLIC, so every consumer
    # linking it may build at 17 — but `target_compile_features` states a
    # MINIMUM, and this project's global `CMAKE_CXX_STANDARD 20` means the
    # mesh targets that declare `cxx_std_17` all actually compile at
    # `-std=c++20`. A C++20-only construct in the mesh template therefore
    # built green everywhere in-tree while breaking any downstream honouring
    # the declared contract.
    #
    # This target is the ceiling those declarations are not: setting the
    # CXX_STANDARD property (rather than a compile feature) pins the exact
    # dialect, so the violation becomes a build error where it is written.
    # Reuses the custom_tcp multi-pattern generated routers — the densest
    # emitted mesh output in the tree — rather than generating a fixture of
    # its own.
    add_executable(mesh_cxx17_conformance_test
        mesh/MeshCxx17ConformanceTest.cpp
        ${MESH_TCP_MULTI_HEADERS})

    target_include_directories(mesh_cxx17_conformance_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_TCP_MULTI_OUTPUT_DIR}
    )

    target_link_libraries(mesh_cxx17_conformance_test
        PRIVATE
            sce_base
            sce_mesh_common
            pthread
    )

    # The point of the target: an exact standard, not a floor.
    sce_pin_cxx17(mesh_cxx17_conformance_test)

    apply_sce_test_policies(mesh_cxx17_conformance_test)

    add_test(NAME mesh_cxx17_conformance COMMAND mesh_cxx17_conformance_test)

    # ── SCE_MESH.md §16.8.3 two-process orchestration smoke ────────
    # Proves the bash orchestrator in tests/mesh/run_two_process_fixture.sh
    # correctly:
    #   (1) spawns the worker, waits for its "LISTEN_ENDPOINT=host:port"
    #       stderr handshake line, resolved by Server::local_endpoint()
    #       after a bind on "127.0.0.1:0" (A1 ephemeral + A2 readback);
    #   (2) exports the endpoint as MESH_PEER_ENDPOINT and launches the
    #       parent, which connects its CustomTcp::Client there and sends
    #       one envelope (the runtime-override pattern consumed by
    #       Stage B cross-device fixtures);
    #   (3) SIGTERMs the worker after the parent exits and propagates the
    #       parent's exit code as the ctest result.
    # Unlike the other mesh tests this one uses a kernel-ephemeral port,
    # so it needs no RESOURCE_LOCK against SCE_TEST_CUSTOM_TCP_PORT.
    add_executable(mesh_two_process_smoke_worker
        mesh/test_two_process_smoke_worker.cpp)
    target_include_directories(mesh_two_process_smoke_worker
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include)
    target_link_libraries(mesh_two_process_smoke_worker
        PRIVATE sce_base sce_mesh_common pthread)
    target_compile_features(mesh_two_process_smoke_worker PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_two_process_smoke_worker)

    add_executable(mesh_two_process_smoke_parent
        mesh/test_two_process_smoke_parent.cpp)
    target_include_directories(mesh_two_process_smoke_parent
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include)
    target_link_libraries(mesh_two_process_smoke_parent
        PRIVATE sce_base sce_mesh_common pthread)
    target_compile_features(mesh_two_process_smoke_parent PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_two_process_smoke_parent)

    include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/two_process_test.cmake)
    sce_register_two_process_mesh_test(
        NAME    mesh_two_process_smoke
        WORKER  mesh_two_process_smoke_worker
        PARENT  mesh_two_process_smoke_parent
        TIMEOUT 30)

    # ── Session 3 Stage B: cross-device wire-14/15/18 lifecycle ────
    # Real TransportRouter on both sides of a TCP loopback boundary.
    # The worker hosts `worker_session_f_wired` with a kernel-ephemeral
    # listen (`"127.0.0.1:0"`), announces the assigned port via
    # `custom_tcp_local_endpoint()` on stderr, and the parent consumes
    # it through `PortOverride::peer_connect_endpoints`. Parent's own
    # listen uses a static CMake-configurable port so the worker's
    # reply channel resolves at codegen time without a reverse
    # handshake. The SCXMLs are reused from deploy_session_f_wired.yaml
    # verbatim — the crossdev variant differs only in deploy.yaml
    # topology (two ecus) + per-peer `transport: custom_tcp` binding.
    set(MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_crossdev_lifecycle_generated")

    set(SCE_TEST_CROSSDEV_LIFECYCLE_PORT "20823" CACHE STRING
        "Static TCP loopback port the crossdev lifecycle parent Server binds \
(below the kernel ephemeral floor). Override with \
-DSCE_TEST_CROSSDEV_LIFECYCLE_PORT=N when the default collides; \
RESOURCE_LOCK keys off the value so parallel ctest stays safe.")

    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_session_f_crossdev_lifecycle.yaml.in"
        "${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR}/deploy_session_f_crossdev_lifecycle.yaml"
        @ONLY)

    foreach(_role parent worker)
        sce_mesh_fixture_generations(MESH_CROSSDEV_LIFECYCLE_${_role}_HEADERS
            OUTPUT_DIR "${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR}"
            MACHINES ${_role}_session_f_wired
            DEPLOY "${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR}/deploy_session_f_crossdev_lifecycle.yaml"
            LABEL "Mesh §9.6 crossdev lifecycle")
    endforeach()

    add_executable(mesh_session_f_crossdev_lifecycle_worker
        mesh/test_mesh_session_f_crossdev_lifecycle_worker.cpp
        ${MESH_CROSSDEV_LIFECYCLE_worker_HEADERS})
    target_include_directories(mesh_session_f_crossdev_lifecycle_worker
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR})
    target_link_libraries(mesh_session_f_crossdev_lifecycle_worker
        PRIVATE sce_runtime sce_mesh_common)
    target_compile_features(mesh_session_f_crossdev_lifecycle_worker PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_session_f_crossdev_lifecycle_worker)

    add_executable(mesh_session_f_crossdev_lifecycle_parent
        mesh/test_mesh_session_f_crossdev_lifecycle_parent.cpp
        ${MESH_CROSSDEV_LIFECYCLE_parent_HEADERS})
    target_include_directories(mesh_session_f_crossdev_lifecycle_parent
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_CROSSDEV_LIFECYCLE_OUTPUT_DIR})
    target_link_libraries(mesh_session_f_crossdev_lifecycle_parent
        PRIVATE sce_runtime sce_mesh_common GTest::gtest GTest::gtest_main)
    target_compile_features(mesh_session_f_crossdev_lifecycle_parent PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_session_f_crossdev_lifecycle_parent)

    sce_register_two_process_mesh_test(
        NAME    mesh_session_f_crossdev_lifecycle
        WORKER  mesh_session_f_crossdev_lifecycle_worker
        PARENT  mesh_session_f_crossdev_lifecycle_parent
        TIMEOUT 30)
    set_tests_properties(mesh_session_f_crossdev_lifecycle PROPERTIES
        # Lock on the parent's static Server port so parallel ctest
        # cannot collide across this fixture and any future test that
        # reuses the same port cache variable.
        RESOURCE_LOCK sce_mesh_crossdev_lifecycle_${SCE_TEST_CROSSDEV_LIFECYCLE_PORT})

    # ── Session 3 Stage B: cross-device wire-18 donedata coverage ──
    # Three worker shapes (param / content / nested) on one ecu, each
    # binding its own kernel-ephemeral Server. Worker announces all
    # three ports via `LISTEN_ENDPOINT_<peer>=` lines + `LISTEN_READY`
    # barrier; the orchestrator exports each as
    # `MESH_PEER_ENDPOINT_<peer>` and the parent seeds
    # `PortOverride::peer_connect_endpoints` with three entries in one
    # shot. SCXMLs reused verbatim from deploy_session_f_donedata.yaml
    # — the crossdev variant differs only in the two-device topology
    # plus three `transport: custom_tcp` bindings.
    set(MESH_CROSSDEV_DONEDATA_OUTPUT_DIR
        "${CMAKE_CURRENT_BINARY_DIR}/mesh_session_f_crossdev_donedata_generated")

    set(SCE_TEST_CROSSDEV_DONEDATA_PORT "20824" CACHE STRING
        "Static TCP loopback port the crossdev donedata parent Server binds \
(below the kernel ephemeral floor). Separate from SCE_TEST_CROSSDEV_LIFECYCLE_PORT so \
parallel ctest runs of the two crossdev fixtures don't serialise; override \
with -DSCE_TEST_CROSSDEV_DONEDATA_PORT=N on collision.")

    file(RELATIVE_PATH SCE_MESH_TEST_DIR_REL
        "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}" "${MESH_TEST_DIR}")
    configure_file(
        "${MESH_TEST_DIR}/deploy_session_f_crossdev_donedata.yaml.in"
        "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}/deploy_session_f_crossdev_donedata.yaml"
        @ONLY)

    sce_mesh_fixture_generations(MESH_CROSSDEV_DONEDATA_PARENT_HEADERS
        OUTPUT_DIR "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}"
        MACHINES parent_session_f_donedata
        DEPLOY "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}/deploy_session_f_crossdev_donedata.yaml"
        LABEL "Mesh §9.6 crossdev donedata")
    sce_mesh_fixture_generations(MESH_CROSSDEV_DONEDATA_WORKER_HEADERS
        OUTPUT_DIR "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}"
        MACHINES worker_session_f_donedata_param worker_session_f_donedata_content
                 worker_session_f_donedata_nested
        DEPLOY "${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR}/deploy_session_f_crossdev_donedata.yaml"
        LABEL "Mesh §9.6 crossdev donedata")

    add_executable(mesh_session_f_crossdev_donedata_worker
        mesh/test_mesh_session_f_crossdev_donedata_worker.cpp
        ${MESH_CROSSDEV_DONEDATA_WORKER_HEADERS})
    target_include_directories(mesh_session_f_crossdev_donedata_worker
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR})
    target_link_libraries(mesh_session_f_crossdev_donedata_worker
        PRIVATE sce_runtime sce_mesh_common)
    target_compile_features(mesh_session_f_crossdev_donedata_worker PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_session_f_crossdev_donedata_worker)

    add_executable(mesh_session_f_crossdev_donedata_parent
        mesh/test_mesh_session_f_crossdev_donedata_parent.cpp
        ${MESH_CROSSDEV_DONEDATA_PARENT_HEADERS})
    target_include_directories(mesh_session_f_crossdev_donedata_parent
        PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_CROSSDEV_DONEDATA_OUTPUT_DIR})
    target_link_libraries(mesh_session_f_crossdev_donedata_parent
        PRIVATE sce_runtime sce_mesh_common GTest::gtest GTest::gtest_main)
    target_compile_features(mesh_session_f_crossdev_donedata_parent PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_session_f_crossdev_donedata_parent)

    sce_register_two_process_mesh_test(
        NAME    mesh_session_f_crossdev_donedata
        WORKER  mesh_session_f_crossdev_donedata_worker
        PARENT  mesh_session_f_crossdev_donedata_parent
        TIMEOUT 45)
    set_tests_properties(mesh_session_f_crossdev_donedata PROPERTIES
        # Lock on parent's static Server port so parallel runs against
        # the same port cache variable serialise cleanly.
        RESOURCE_LOCK sce_mesh_crossdev_donedata_${SCE_TEST_CROSSDEV_DONEDATA_PORT})

    # ── End-to-end payload verification ────────────────────────────
    # Proves <param> data survives: sender → JSON → wire → drain
    # → raiseExternal → _event.data → receiver cond matches.
    set(MESH_SHM_PAYLOAD_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_shm_payload_generated")

    # The sender with the deploy, the receiver without one.
    sce_mesh_fixture_generations(_MESH_SHM_PAYLOAD_BRAKE_HEADERS
        OUTPUT_DIR "${MESH_SHM_PAYLOAD_OUTPUT_DIR}" MACHINES brake_payload
        DEPLOY "${MESH_TEST_DIR}/deploy_shm_payload.yaml" LABEL "Mesh shm payload")
    sce_mesh_fixture_generations(_MESH_SHM_PAYLOAD_MOTOR_HEADERS
        OUTPUT_DIR "${MESH_SHM_PAYLOAD_OUTPUT_DIR}" MACHINES motor_payload
        LABEL "Mesh shm payload")

    add_executable(mesh_shm_payload_runtime_test
        mesh/test_mesh_shm_payload_runtime.cpp
        ${_MESH_SHM_PAYLOAD_BRAKE_HEADERS}
        ${_MESH_SHM_PAYLOAD_MOTOR_HEADERS}
    )

    target_include_directories(mesh_shm_payload_runtime_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            ${MESH_SHM_PAYLOAD_OUTPUT_DIR}
    )

    # The script engine tier and no interpreter, as mesh_srcexpr_compile_test
    # links: the generated machines resolve their engine through
    # ScriptEngineProvider in sce_scripting.
    target_link_libraries(mesh_shm_payload_runtime_test
        PRIVATE
            sce_base
            sce_scripting
            sce_mesh_common
            rt
            pthread
    )

    target_compile_features(mesh_shm_payload_runtime_test PRIVATE cxx_std_17)

    apply_sce_test_policies(mesh_shm_payload_runtime_test)

    add_test(NAME mesh_shm_payload_runtime_verification
             COMMAND mesh_shm_payload_runtime_test)
    set_tests_properties(mesh_shm_payload_runtime_verification PROPERTIES
        TIMEOUT 30
        RESOURCE_LOCK sce_mesh_shm_brake_payload_motor_payload)

    # ── someip_transport compile verification ──────────────────
    # Validates that generated SOME/IP transport code compiles against
    # real vsomeip 3.x headers. Gated on find_package(vsomeip3).
    find_package(vsomeip3 QUIET)
    if(vsomeip3_FOUND)
        set(MESH_SOMEIP_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_generated")

        # brake with the someip deploy, motor without one.
        sce_mesh_fixture_generations(_MESH_SOMEIP_BRAKE_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_OUTPUT_DIR}" MACHINES brake
            DEPLOY "${MESH_TEST_DIR}/deploy_someip.yaml" LABEL "Mesh someip")
        sce_mesh_fixture_generations(_MESH_SOMEIP_MOTOR_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_OUTPUT_DIR}" MACHINES motor LABEL "Mesh someip")
        set(MESH_SOMEIP_HEADERS ${_MESH_SOMEIP_BRAKE_HEADERS} ${_MESH_SOMEIP_MOTOR_HEADERS})

        add_executable(mesh_someip_compile_test
            mesh/test_mesh_someip.cpp
            ${MESH_SOMEIP_HEADERS}
        )

        target_include_directories(mesh_someip_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_compile_test)

        apply_sce_test_policies(mesh_someip_compile_test)

        add_test(NAME mesh_someip_compile_verification COMMAND mesh_someip_compile_test)

        # docs/adr/0085, section 3.2: the causal route over someip, the vector
        # on the method `vsomeip_causal.json` declares for it; hermetic (the
        # application is created, never started).
        sce_mesh_causal_injection_test(someip KIND someip LIBS vsomeip3)
        # The same over a SOME/IP pool: the vector goes to the instance the
        # view's motor serves, a change to the instance its `<param>` names.
        sce_mesh_causal_injection_test(someip_pool KIND someip LIBS vsomeip3
            MACHINES brake_causal_pool DEFINE SCE_CAUSAL_SOMEIP_POOL)

        # ── Session C: SOME/IP multi-pattern compile verification ─────
        # Exercises all 4 SOME/IP capability categories (FireForget,
        # RequestReply, PubSub, FieldAccess) on a single target. Validates
        # that per-field_kind template branches compile against vsomeip 3.7.x.
        set(MESH_SOMEIP_MULTI_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_multi_generated")

        # The client (multi-pattern) and the server (Session E), each with
        # its transport.
        sce_mesh_fixture_generations(MESH_SOMEIP_MULTI_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_MULTI_OUTPUT_DIR}"
            MACHINES brake_someip_multi motor_someip_multi
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_multi.yaml"
            LABEL "Mesh someip multi")

        add_executable(mesh_someip_multipattern_compile_test
            mesh/test_mesh_someip_multipattern.cpp
            ${MESH_SOMEIP_MULTI_HEADERS}
        )

        target_include_directories(mesh_someip_multipattern_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_MULTI_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_multipattern_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_multipattern_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_multipattern_compile_test)
        apply_sce_test_policies(mesh_someip_multipattern_compile_test)
        add_test(NAME mesh_someip_multipattern_compile_verification
                 COMMAND mesh_someip_multipattern_compile_test)

        # ── §13 machine-lifetime subscription over SOME/IP ────────────
        # The subscriber document declares no <send>, so every SOME/IP call
        # in its generated router traces back to deploy.yaml
        # `subscriptions:` resolving against vsomeip.json. Compiling it is
        # what proves the emitted request_event / subscribe / unsubscribe
        # calls type-check against vsomeip 3.x; the Rust-side generation
        # test only proves the text is there.
        set(MESH_SOMEIP_MLSUB_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_machine_lifetime_generated")

        # The subscriber and the publisher, each with its transport.
        sce_mesh_fixture_generations(MESH_SOMEIP_MLSUB_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_MLSUB_OUTPUT_DIR}"
            MACHINES brake_someip_machine_lifetime_subscribe
                     motor_someip_machine_lifetime_subscribe
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_machine_lifetime_subscribe.yaml"
            LABEL "Mesh someip machine-lifetime")

        add_executable(mesh_someip_machine_lifetime_subscribe_test
            mesh/test_mesh_someip_machine_lifetime_subscribe.cpp
            ${MESH_SOMEIP_MLSUB_HEADERS}
        )

        target_include_directories(mesh_someip_machine_lifetime_subscribe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_MLSUB_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_machine_lifetime_subscribe_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_machine_lifetime_subscribe_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_machine_lifetime_subscribe_test)
        apply_sce_test_policies(mesh_someip_machine_lifetime_subscribe_test)
        add_test(NAME mesh_someip_machine_lifetime_subscribe_verification
                 COMMAND mesh_someip_machine_lifetime_subscribe_test)

        # ── §mesh-13 machine-lifetime unsubscribe: the frame itself ──
        # Runtime sibling of the compile test above. The DDS and
        # custom_tcp fixtures assert the unsubscribe by watching delivery
        # stop, which cannot see the `machine_subscriptions_armed_`
        # guard's actual claim — that there is exactly ONE retraction.
        # A duplicate is invisible from the receiving end because
        # delivery has already stopped.
        #
        # SOME/IP is where it is observable: a subscription is an SD
        # SubscribeEventgroup addressed to the offering application, and
        # vsomeip reports every transition to it through
        # register_subscription_handler. This test counts them, so §3's
        # "a second shutdown() emits nothing" is a direct read of the
        # wire rather than an inference.
        add_executable(mesh_someip_machine_lifetime_unsubscribe_test
            mesh/test_mesh_someip_machine_lifetime_unsubscribe.cpp
            ${MESH_SOMEIP_MLSUB_HEADERS}
        )

        target_include_directories(mesh_someip_machine_lifetime_unsubscribe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
                ${MESH_SOMEIP_MLSUB_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_machine_lifetime_unsubscribe_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_machine_lifetime_unsubscribe_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_machine_lifetime_unsubscribe_test)
        add_test(NAME mesh_someip_machine_lifetime_unsubscribe
                 COMMAND mesh_someip_machine_lifetime_unsubscribe_test)
        set_tests_properties(mesh_someip_machine_lifetime_unsubscribe PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_machine_lifetime.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── Session F: SOME/IP runtime E2E ────────────────────────────
        # Exercises both client and server TransportRouters end-to-end
        # via vsomeip internal routing (single process, no daemon).
        # Proves: (a) offer_service + register_message_handler receives
        # requests; (b) handleServerResponse creates vsomeip response;
        # (c) RPC correlation round-trips through CBOR + vsomeip wire.
        add_executable(mesh_someip_runtime_test
            mesh/test_mesh_someip_runtime.cpp
            ${MESH_SOMEIP_MULTI_HEADERS}
        )

        target_include_directories(mesh_someip_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_runtime_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_runtime_test)
        add_test(NAME mesh_someip_runtime
                 COMMAND mesh_someip_runtime_test)
        # vsomeip builds socket paths as "<VSOMEIP_BASE_PATH>/<network>-..."
        # (utility::get_base_path, configuration_impl::load_network). Each
        # mesh_someip_* test declares a unique `network` field in its JSON
        # so /tmp/<network>-* namespaces never collide, which lets ctest -j
        # run them in parallel without a shared routing-socket lock.
        set_tests_properties(mesh_someip_runtime PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_runtime.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── §9.6 Session 4b: SOME/IP scxml-invoke roundtrip ──────────
        # Single-process proof that the §9.6 wire-14/20 lifecycle
        # travels over SOME/IP. Parent + worker each instantiate a
        # dedicated `<machine>_scxml_invoke_app_` vsomeip application
        # (§13 OEM boundary: SCE-reserved services 0x8100..0x81FF
        # never share an application with OEM <send> targets). The
        # fixture trivial-final child reaches `<final>` during
        # initialize(), so the worker emits wire-15 + wire-18 in the
        # same pump tick and the parent reaches State::Pass via
        # done.invoke.remote_inv.
        set(MESH_SOMEIP_SCXML_INVOKE_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_scxml_invoke_generated")

        sce_mesh_fixture_generations(MESH_SOMEIP_SCXML_INVOKE_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_SCXML_INVOKE_OUTPUT_DIR}"
            MACHINES scxml_invoke_someip_parent scxml_invoke_someip_worker
            DEPLOY "${MESH_TEST_DIR}/deploy_scxml_invoke_someip.yaml"
            LABEL "Mesh §9.6 Session 4b")

        add_executable(mesh_someip_scxml_invoke_roundtrip_test
            mesh/test_mesh_someip_scxml_invoke_roundtrip.cpp
            ${MESH_SOMEIP_SCXML_INVOKE_HEADERS}
        )

        target_include_directories(mesh_someip_scxml_invoke_roundtrip_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_SCXML_INVOKE_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_scxml_invoke_roundtrip_test
            PRIVATE
                sce_runtime
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_scxml_invoke_roundtrip_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_scxml_invoke_roundtrip_test)
        add_test(NAME mesh_someip_scxml_invoke_roundtrip
                 COMMAND mesh_someip_scxml_invoke_roundtrip_test)
        set_tests_properties(mesh_someip_scxml_invoke_roundtrip PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_scxml_invoke.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── RFC F.X-2 D8: invokeReceiveSafely boundary ───────────────
        # Defense-in-depth try-catch at the vsomeip → SCE callback
        # boundary inside the consolidated SCE-namespaced app. The test
        # invokes `SCE::Mesh::Someip::invokeReceiveSafely` directly with
        # throwing/non-throwing callbacks — no vsomeip runtime needed,
        # so it gates only on the vsomeip3 headers (already established
        # by the surrounding `if(vsomeip3_FOUND)` block).
        add_executable(mesh_someip_invoke_receive_safely_test
            mesh/test_mesh_someip_invoke_receive_safely.cpp
        )
        target_include_directories(mesh_someip_invoke_receive_safely_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
        )
        target_link_libraries(mesh_someip_invoke_receive_safely_test
            PRIVATE
                sce_runtime
                sce_mesh_common
                vsomeip3
        )
        target_compile_features(mesh_someip_invoke_receive_safely_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_invoke_receive_safely_test)
        add_test(NAME mesh_someip_invoke_receive_safely
                 COMMAND mesh_someip_invoke_receive_safely_test)
        set_tests_properties(mesh_someip_invoke_receive_safely PROPERTIES TIMEOUT 10)

        # ── Session 5b: two-host SOME/IP scxml-invoke crossdev ───────
        # Parent and worker run in distinct Linux netns wired by veth,
        # each with its own vsomeip routing manager + unicast IP. They
        # discover each other through SOME/IP-SD multicast, exercising
        # the wire-14/15/18 lifecycle across a real network stack —
        # what the 1-process Session 4b roundtrip cannot cover because
        # loopback alone does not route multicast or expose distinct
        # routing-manager identities.
        #
        # Registered under SCE_ENABLE_NETNS_TESTS, with the other
        # two-host fixtures: the orchestrator (run_two_host_fixture.sh)
        # makes the two sides for each run in a user namespace.
        if(SCE_ENABLE_NETNS_TESTS)
            include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/two_host_test.cmake)

            set(MESH_SOMEIP_CROSSDEV_OUTPUT_DIR
                "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_scxml_invoke_crossdev_generated")

            foreach(_role parent worker)
                sce_mesh_fixture_generations(MESH_SOMEIP_CROSSDEV_${_role}_HEADERS
                    OUTPUT_DIR "${MESH_SOMEIP_CROSSDEV_OUTPUT_DIR}"
                    MACHINES scxml_invoke_someip_crossdev_${_role}
                    DEPLOY "${MESH_TEST_DIR}/deploy_scxml_invoke_someip_crossdev.yaml"
                    LABEL "Mesh §9.6 Session 5b")
            endforeach()

            add_executable(mesh_someip_scxml_invoke_crossdev_parent
                mesh/test_mesh_someip_scxml_invoke_crossdev_parent.cpp
                ${MESH_SOMEIP_CROSSDEV_parent_HEADERS}
            )
            target_include_directories(mesh_someip_scxml_invoke_crossdev_parent
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_SOMEIP_CROSSDEV_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh
            )
            target_link_libraries(mesh_someip_scxml_invoke_crossdev_parent
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            # VSOMEIP_CONFIG_PATH baked into the binary because ctest's
            # ENVIRONMENT property cannot vary by side and the two halves
            # need distinct vsomeip.json (parent on 172.16.10.1, worker
            # on 172.16.10.2).
            target_compile_definitions(mesh_someip_scxml_invoke_crossdev_parent
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_scxml_invoke_crossdev_parent.json")
            target_compile_features(mesh_someip_scxml_invoke_crossdev_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_scxml_invoke_crossdev_parent)

            add_executable(mesh_someip_scxml_invoke_crossdev_worker
                mesh/test_mesh_someip_scxml_invoke_crossdev_worker.cpp
                ${MESH_SOMEIP_CROSSDEV_worker_HEADERS}
            )
            target_include_directories(mesh_someip_scxml_invoke_crossdev_worker
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_SOMEIP_CROSSDEV_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh
            )
            target_link_libraries(mesh_someip_scxml_invoke_crossdev_worker
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_scxml_invoke_crossdev_worker
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_scxml_invoke_crossdev_worker.json")
            target_compile_features(mesh_someip_scxml_invoke_crossdev_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_scxml_invoke_crossdev_worker)

            sce_register_two_host_mesh_test(
                NAME    mesh_someip_scxml_invoke_crossdev
                WORKER  mesh_someip_scxml_invoke_crossdev_worker
                PARENT  mesh_someip_scxml_invoke_crossdev_parent
                TIMEOUT 60)
            # No RESOURCE_LOCK. Each run has a link and a multicast domain
            # of its own, so SD traffic cannot cross between the two-host
            # fixtures, and vsomeip's routing-manager sockets under /tmp,
            # the one thing the runs share, are named by each side's
            # `network` field, which differs in every vsomeip_*.json the
            # two-host fixtures read.
            set_tests_properties(mesh_someip_scxml_invoke_crossdev PROPERTIES
                ENVIRONMENT "LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

            # ── Session 5c: two-host SOME/IP donedata crossdev ───────
            # Sister to mesh_zenoh_session_f_crossdev_donedata (Session
            # 5c Zenoh) and mesh_someip_scxml_invoke_crossdev (5b
            # lifecycle). Reuses parent_session_f_donedata.scxml + the
            # three worker SCXMLs verbatim — same §9.6 transport-axis
            # abstraction proof as the Zenoh donedata fixture, but over
            # SOMEIP-SD multicast + vsomeip routing-manager instead of
            # Zenoh's TCP gossip.
            #
            # Worker process hosts THREE vsomeip applications (one per
            # worker machine, codegen-derived `<machine>_scxml_invoke`
            # names). Worker-side `routing` field selects
            # `worker_session_f_donedata_content_scxml_invoke` as the
            # routing-manager owner; the other two run as RM-clients.
            # First fixture in SCE that exercises this multi-app shape
            # live across netns — if vsomeip mishandles RM-client
            # multiplexing the regression surfaces here.
            #
            # Service IDs are FNV-1a hashes per machine | 0x8100:
            #   parent: 0x81f4 / port 30599
            #   worker param: 0x8128 / port 30586
            #   worker content: 0x81ec / port 30587
            #   worker nested: 0x8120 / port 30588
            # Distinct from 5b lifecycle (worker port 30556, parent
            # 30568) so /tmp socket churn between the two fixtures
            # under parallel ctest doesn't cross-contaminate.
            set(MESH_SOMEIP_CROSSDEV_DONEDATA_OUTPUT_DIR
                "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_session_f_crossdev_donedata_generated")

            sce_mesh_fixture_generations(MESH_SOMEIP_CROSSDEV_DONEDATA_PARENT_HEADERS
                OUTPUT_DIR "${MESH_SOMEIP_CROSSDEV_DONEDATA_OUTPUT_DIR}"
                MACHINES parent_session_f_donedata
                DEPLOY "${MESH_TEST_DIR}/deploy_session_f_donedata_someip_crossdev.yaml"
                LABEL "Mesh §9.6 Session 5c SOME/IP donedata")
            sce_mesh_fixture_generations(MESH_SOMEIP_CROSSDEV_DONEDATA_WORKER_HEADERS
                OUTPUT_DIR "${MESH_SOMEIP_CROSSDEV_DONEDATA_OUTPUT_DIR}"
                MACHINES worker_session_f_donedata_param worker_session_f_donedata_content
                         worker_session_f_donedata_nested
                DEPLOY "${MESH_TEST_DIR}/deploy_session_f_donedata_someip_crossdev.yaml"
                LABEL "Mesh §9.6 Session 5c SOME/IP donedata")

            add_executable(mesh_someip_session_f_crossdev_donedata_worker
                mesh/test_mesh_someip_session_f_crossdev_donedata_worker.cpp
                ${MESH_SOMEIP_CROSSDEV_DONEDATA_WORKER_HEADERS})
            target_include_directories(mesh_someip_session_f_crossdev_donedata_worker
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_SOMEIP_CROSSDEV_DONEDATA_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_session_f_crossdev_donedata_worker
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_session_f_crossdev_donedata_worker
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_session_f_donedata_crossdev_worker.json")
            target_compile_features(mesh_someip_session_f_crossdev_donedata_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_session_f_crossdev_donedata_worker)

            add_executable(mesh_someip_session_f_crossdev_donedata_parent
                mesh/test_mesh_someip_session_f_crossdev_donedata_parent.cpp
                ${MESH_SOMEIP_CROSSDEV_DONEDATA_PARENT_HEADERS})
            target_include_directories(mesh_someip_session_f_crossdev_donedata_parent
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_SOMEIP_CROSSDEV_DONEDATA_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_session_f_crossdev_donedata_parent
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_session_f_crossdev_donedata_parent
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_session_f_donedata_crossdev_parent.json")
            target_compile_features(mesh_someip_session_f_crossdev_donedata_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_session_f_crossdev_donedata_parent)

            sce_register_two_host_mesh_test(
                NAME    mesh_someip_session_f_crossdev_donedata
                WORKER  mesh_someip_session_f_crossdev_donedata_worker
                PARENT  mesh_someip_session_f_crossdev_donedata_parent
                TIMEOUT 60)
            # No RESOURCE_LOCK with the 5b lifecycle fixture any more. Both
            # use the SD multicast group 224.244.224.245:30490, and while
            # every two-host fixture ran in the same two named namespaces,
            # running them in parallel crossed their SD offer/find traffic
            # and one parent never converged within its 20 s deadline; a
            # shared lock serialised them. Each run now makes namespaces of
            # its own, so each has its own multicast domain.
            set_tests_properties(mesh_someip_session_f_crossdev_donedata PROPERTIES
                ENVIRONMENT "LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")
        endif()

        # ── §16.4 region-partition liveness (RFC F.X-3 SOMEIP) ───────
        # Sibling to mesh_zenoh_region_liveness_verification (Zenoh row
        # 13). Stage A-C of RFC F.X-3 wired the codegen path
        # (assigner → DeployError variants → DiagnosticCode variants →
        # template SOMEIP-side liveness emit on the F.X-2 consolidated
        # SCE app); Stage D lands the live netns fixture proving the
        # row-13 raise survives the cross-host SOMEIP-SD multicast +
        # vsomeip routing-manager STOP_OFFER round-trip. Reuses
        # brake_region_liveness.scxml + peer_region_liveness.scxml
        # verbatim (per RFC §4) — the SCXML layer is transport-agnostic;
        # only deploy.yaml swaps the wire and the partition split is
        # identical to the Zenoh fixture.
        #
        # The codegen + compile-verification pair is always-on (inside
        # the vsomeip3 gate) so a regression in the §16.4 SOMEIP
        # template branch surfaces in fresh checkouts too. The runtime
        # two-host fixture below is netns-gated.
        set(MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_region_liveness_generated")

        foreach(part brake_left_part brake_right_part)
            sce_mesh_fixture_generations(MESH_SOMEIP_REGION_LIVENESS_${part}_HEADERS
                OUTPUT_DIR "${MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR}/${part}"
                MACHINES brake_region_liveness
                DEPLOY "${MESH_TEST_DIR}/deploy_someip_region_liveness.yaml"
                ARGS --partition ${part}
                LABEL "Mesh §16.4 SOMEIP region liveness (${part})")
        endforeach()

        # Per-partition compile-verification binaries. Two binaries are
        # required because both --partition outputs share the
        # `SCE::Generated::brake_region_liveness::` namespace — including
        # both `_transport.h` files in one TU would ODR-violate every
        # inline definition. SCE_LIVENESS_PARTITION_{LEFT,RIGHT} drives
        # the per-partition `static_assert` block in the test source so
        # the lex-sorted counter assignments (left → 0x8180, right →
        # 0x8181) are byte-pinned at compile time.
        add_executable(mesh_someip_region_liveness_left_compile_test
            mesh/test_mesh_someip_region_liveness_compile.cpp
            ${MESH_SOMEIP_REGION_LIVENESS_brake_left_part_HEADERS})
        target_include_directories(mesh_someip_region_liveness_left_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR}/brake_left_part"
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
        target_link_libraries(mesh_someip_region_liveness_left_compile_test
            PRIVATE sce_runtime sce_mesh_common vsomeip3)
        target_compile_definitions(mesh_someip_region_liveness_left_compile_test
            PRIVATE SCE_LIVENESS_PARTITION_LEFT)
        target_compile_features(mesh_someip_region_liveness_left_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_region_liveness_left_compile_test)
        apply_sce_test_policies(mesh_someip_region_liveness_left_compile_test)
        add_test(NAME mesh_someip_region_liveness_left_compile
                 COMMAND mesh_someip_region_liveness_left_compile_test)
        set_tests_properties(mesh_someip_region_liveness_left_compile PROPERTIES TIMEOUT 5)

        add_executable(mesh_someip_region_liveness_right_compile_test
            mesh/test_mesh_someip_region_liveness_compile.cpp
            ${MESH_SOMEIP_REGION_LIVENESS_brake_right_part_HEADERS})
        target_include_directories(mesh_someip_region_liveness_right_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR}/brake_right_part"
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
        target_link_libraries(mesh_someip_region_liveness_right_compile_test
            PRIVATE sce_runtime sce_mesh_common vsomeip3)
        target_compile_definitions(mesh_someip_region_liveness_right_compile_test
            PRIVATE SCE_LIVENESS_PARTITION_RIGHT)
        target_compile_features(mesh_someip_region_liveness_right_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_region_liveness_right_compile_test)
        apply_sce_test_policies(mesh_someip_region_liveness_right_compile_test)
        add_test(NAME mesh_someip_region_liveness_right_compile
                 COMMAND mesh_someip_region_liveness_right_compile_test)
        set_tests_properties(mesh_someip_region_liveness_right_compile PROPERTIES TIMEOUT 5)

        # ── §16.7 row 8 machine-level liveness (RFC F.X-4 SOMEIP) ────
        # Sister to mesh_someip_region_liveness above (RFC F.X-3 row 13).
        # F.X-4 D1 carves a third disjoint SCE-internal sub-range
        # [0x8280, 0x82FF] for machine-level liveness; the
        # `register_availability_handler` shape mirrors F.X-3 but on
        # per-machine service IDs (vs F.X-3's per-partition keys), so
        # single-partition SOMEIP machines that opt into `liveliness:`
        # are now valid under D4-shape-1 implicit machine-level emit.
        # Stage C lands the compile-verification gate; Stage D adds the
        # netns-runtime fixture (kill peer SCE app → SCXML observes
        # `error.communication / PEER_PARTITIONED`).
        set(MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_machine_liveness_generated")

        foreach(machine_id alpha beta)
            sce_mesh_fixture_generations(MESH_SOMEIP_MACHINE_LIVENESS_${machine_id}_HEADERS
                OUTPUT_DIR "${MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR}/${machine_id}"
                MACHINES ${machine_id}_machine_liveness
                DEPLOY "${MESH_TEST_DIR}/deploy_someip_machine_liveness.yaml"
                LABEL "Mesh §16.7 SOMEIP machine liveness (${machine_id})")
        endforeach()

        # Per-machine compile-verification binaries. Two binaries are
        # required because each machine's generated files live under its
        # own `SCE::Generated::<machine>::` namespace; SCE_F4_MACHINE_*
        # macros drive the per-machine `static_assert` block in the test
        # source so the lex-sorted counter assignments (alpha → 0x8280,
        # beta → 0x8281) are byte-pinned at compile time.
        add_executable(mesh_someip_machine_liveness_alpha_compile_test
            mesh/test_mesh_someip_machine_liveness_compile.cpp
            ${MESH_SOMEIP_MACHINE_LIVENESS_alpha_HEADERS})
        target_include_directories(mesh_someip_machine_liveness_alpha_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR}/alpha"
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
        target_link_libraries(mesh_someip_machine_liveness_alpha_compile_test
            PRIVATE sce_runtime sce_mesh_common vsomeip3)
        target_compile_definitions(mesh_someip_machine_liveness_alpha_compile_test
            PRIVATE SCE_F4_MACHINE_ALPHA)
        target_compile_features(mesh_someip_machine_liveness_alpha_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_machine_liveness_alpha_compile_test)
        apply_sce_test_policies(mesh_someip_machine_liveness_alpha_compile_test)
        add_test(NAME mesh_someip_machine_liveness_alpha_compile
                 COMMAND mesh_someip_machine_liveness_alpha_compile_test)
        set_tests_properties(mesh_someip_machine_liveness_alpha_compile PROPERTIES TIMEOUT 5)

        add_executable(mesh_someip_machine_liveness_beta_compile_test
            mesh/test_mesh_someip_machine_liveness_compile.cpp
            ${MESH_SOMEIP_MACHINE_LIVENESS_beta_HEADERS})
        target_include_directories(mesh_someip_machine_liveness_beta_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR}/beta"
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
        target_link_libraries(mesh_someip_machine_liveness_beta_compile_test
            PRIVATE sce_runtime sce_mesh_common vsomeip3)
        target_compile_definitions(mesh_someip_machine_liveness_beta_compile_test
            PRIVATE SCE_F4_MACHINE_BETA)
        target_compile_features(mesh_someip_machine_liveness_beta_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_machine_liveness_beta_compile_test)
        apply_sce_test_policies(mesh_someip_machine_liveness_beta_compile_test)
        add_test(NAME mesh_someip_machine_liveness_beta_compile
                 COMMAND mesh_someip_machine_liveness_beta_compile_test)
        set_tests_properties(mesh_someip_machine_liveness_beta_compile PROPERTIES TIMEOUT 5)

        if(SCE_ENABLE_NETNS_TESTS)
            include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/two_host_test.cmake)

            add_executable(mesh_someip_region_liveness_parent
                mesh/test_mesh_someip_region_liveness_parent.cpp
                ${MESH_SOMEIP_REGION_LIVENESS_brake_left_part_HEADERS})
            target_include_directories(mesh_someip_region_liveness_parent
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    "${MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR}/brake_left_part"
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_region_liveness_parent
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_region_liveness_parent
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_someip_region_liveness_left.json")
            target_compile_features(mesh_someip_region_liveness_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_region_liveness_parent)

            add_executable(mesh_someip_region_liveness_worker
                mesh/test_mesh_someip_region_liveness_worker.cpp
                ${MESH_SOMEIP_REGION_LIVENESS_brake_right_part_HEADERS})
            target_include_directories(mesh_someip_region_liveness_worker
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    "${MESH_SOMEIP_REGION_LIVENESS_OUTPUT_DIR}/brake_right_part"
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_region_liveness_worker
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_region_liveness_worker
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_someip_region_liveness_right.json")
            target_compile_features(mesh_someip_region_liveness_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_region_liveness_worker)

            sce_register_two_host_mesh_test(
                NAME    mesh_someip_region_liveness_verification
                WORKER  mesh_someip_region_liveness_worker
                PARENT  mesh_someip_region_liveness_parent
                TIMEOUT 30)
            # No RESOURCE_LOCK: each run makes its own two network
            # namespaces, so the SD multicast group it shares with the
            # other SOME/IP two-host fixtures is a group of its own run's
            # link (see mesh_someip_session_f_crossdev_donedata).
            set_tests_properties(mesh_someip_region_liveness_verification PROPERTIES
                ENVIRONMENT "LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

            # ── §16.7 row 8 machine-level liveness (RFC F.X-4) ───────
            # Sister to mesh_someip_region_liveness_verification above.
            # Single-partition shape — alpha + beta have NO `partitions:`
            # block, so the F.X-3 region-liveness axis is silent (zero
            # row-13 participants under the assigner's narrowed projection)
            # and ONLY the F.X-4 machine-level axis emits handlers. The
            # parent driver pins this orthogonality at runtime: a stray
            # row-13 raise on this trace would be a codegen axis-confusion
            # regression. Its run makes its own namespaces, like every
            # two-host fixture, and so takes no RESOURCE_LOCK.
            add_executable(mesh_someip_machine_liveness_parent
                mesh/test_mesh_someip_machine_liveness_parent.cpp
                ${MESH_SOMEIP_MACHINE_LIVENESS_alpha_HEADERS})
            target_include_directories(mesh_someip_machine_liveness_parent
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    "${MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR}/alpha"
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_machine_liveness_parent
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_machine_liveness_parent
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_someip_machine_liveness_alpha.json")
            target_compile_features(mesh_someip_machine_liveness_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_machine_liveness_parent)

            add_executable(mesh_someip_machine_liveness_worker
                mesh/test_mesh_someip_machine_liveness_worker.cpp
                ${MESH_SOMEIP_MACHINE_LIVENESS_beta_HEADERS})
            target_include_directories(mesh_someip_machine_liveness_worker
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    "${MESH_SOMEIP_MACHINE_LIVENESS_OUTPUT_DIR}/beta"
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh)
            target_link_libraries(mesh_someip_machine_liveness_worker
                PRIVATE sce_runtime sce_mesh_common vsomeip3)
            target_compile_definitions(mesh_someip_machine_liveness_worker
                PRIVATE VSOMEIP_CONFIG_PATH="${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_someip_machine_liveness_beta.json")
            target_compile_features(mesh_someip_machine_liveness_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_someip_machine_liveness_worker)

            sce_register_two_host_mesh_test(
                NAME    mesh_someip_machine_liveness_verification
                WORKER  mesh_someip_machine_liveness_worker
                PARENT  mesh_someip_machine_liveness_parent
                TIMEOUT 30)
            set_tests_properties(mesh_someip_machine_liveness_verification PROPERTIES
                ENVIRONMENT "LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")
        endif()

        # ── Session I: engine-driven RPC/FieldRead over SOME/IP ──────
        # Sibling to mesh_someip_runtime — binds the real motor_someip_multi
        # SM to TransportRouter and drives it with a step() pump so the
        # reply is produced by the engine's onentry <raise> and codegen-
        # injected <send>. Brake stays on TestSenderEngine (test harness
        # observing the reply, not system under test).
        add_executable(mesh_someip_rpc_engine_driven_test
            mesh/test_mesh_someip_rpc_engine_driven.cpp
            ${MESH_SOMEIP_MULTI_HEADERS}
        )

        target_include_directories(mesh_someip_rpc_engine_driven_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_rpc_engine_driven_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_rpc_engine_driven_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_rpc_engine_driven_test)
        add_test(NAME mesh_someip_rpc_engine_driven
                 COMMAND mesh_someip_rpc_engine_driven_test)
        set_tests_properties(mesh_someip_rpc_engine_driven PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_rpc_engine.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── §9.5 server response deadline over live SOME/IP ──────────
        # Motor declares `server.response_deadline_ms: 500` and binds a
        # recorder engine that never answers, so the deadline is the only
        # thing that can retire the stashed request. Unlike the zenoh arm
        # — where expiry drops the stored query and the client can only
        # infer Unavailable — SOME/IP answers MT_ERROR / E_TIMEOUT, so
        # brake is present to observe that the notice actually arrives.
        set(MESH_SOMEIP_SERVER_DEADLINE_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_server_deadline_generated")

        sce_mesh_fixture_generations(MESH_SOMEIP_SERVER_DEADLINE_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_SERVER_DEADLINE_OUTPUT_DIR}"
            MACHINES brake_someip_server_deadline motor_someip_server_deadline
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_server_deadline.yaml"
            LABEL "Mesh someip server deadline")

        add_executable(mesh_someip_server_deadline_test
            mesh/test_mesh_someip_server_deadline.cpp
            ${MESH_SOMEIP_SERVER_DEADLINE_HEADERS}
        )

        target_include_directories(mesh_someip_server_deadline_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_SERVER_DEADLINE_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_server_deadline_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        # SCE_THREAD_SAFE: the scheduler thread fires
        # onServerRequestTimedOut concurrently with the main thread
        # reading pending_server_size().
        target_compile_definitions(mesh_someip_server_deadline_test PRIVATE SCE_THREAD_SAFE)
        target_compile_features(mesh_someip_server_deadline_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_server_deadline_test)
        add_test(NAME mesh_someip_server_deadline_verification
                 COMMAND mesh_someip_server_deadline_test)
        set_tests_properties(mesh_someip_server_deadline_verification PROPERTIES
            TIMEOUT 60
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_server_deadline.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── §14.6 same-target constraint adjudication over live SOME/IP ──
        # A client with two SOME/IP RPC targets, so codegen installs a
        # response handler on each service and both consult the same
        # router-scoped pending_rpcs_ table. Both servers are raw vsomeip
        # applications owned by the test: the adjudication needs a server
        # that replies with a correlation_id it did not receive, which a
        # generated server never does.
        set(MESH_CROSS_TARGET_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_cross_target_generated")

        sce_mesh_fixture_generations(MESH_CROSS_TARGET_HEADERS
            OUTPUT_DIR "${MESH_CROSS_TARGET_OUTPUT_DIR}" MACHINES cross_target_client
            DEPLOY "${MESH_TEST_DIR}/deploy_cross_target.yaml"
            LABEL "Mesh cross-target (§14.6)")

        add_executable(mesh_someip_cross_target_reply_test
            mesh/test_mesh_someip_cross_target_reply.cpp
            ${MESH_CROSS_TARGET_HEADERS}
        )

        target_include_directories(mesh_someip_cross_target_reply_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_CROSS_TARGET_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_cross_target_reply_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_cross_target_reply_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_cross_target_reply_test)
        add_test(NAME mesh_someip_cross_target_reply
                 COMMAND mesh_someip_cross_target_reply_test)
        set_tests_properties(mesh_someip_cross_target_reply PROPERTIES
            TIMEOUT 60
            RUN_SERIAL TRUE
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_cross_target.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── §14.6 declared responder set: the positive half ──────────
        # Same SCXML as the cross-target fixture above, different
        # deploy.yaml (`reply_from:` declared), so the pair proves the
        # gate keys on the declared set and nothing else.
        set(MESH_XT_DECLARED_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_cross_target_declared_generated")

        sce_mesh_fixture_generations(MESH_XT_DECLARED_HEADERS
            OUTPUT_DIR "${MESH_XT_DECLARED_OUTPUT_DIR}" MACHINES cross_target_client
            DEPLOY "${MESH_TEST_DIR}/deploy_cross_target_declared.yaml"
            LABEL "Mesh cross-target declared (§14.6)")

        add_executable(mesh_someip_declared_responder_test
            mesh/test_mesh_someip_declared_responder.cpp
            ${MESH_XT_DECLARED_HEADERS}
        )

        target_include_directories(mesh_someip_declared_responder_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_XT_DECLARED_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_declared_responder_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_declared_responder_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_declared_responder_test)
        add_test(NAME mesh_someip_declared_responder
                 COMMAND mesh_someip_declared_responder_test)
        set_tests_properties(mesh_someip_declared_responder PROPERTIES
            TIMEOUT 60
            RUN_SERIAL TRUE
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_cross_target.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── SCE Mesh §10.10 Gap 5 (i): SOME/IP late-boot OutboundBuffer ──
        # Re-runs sce-codegen on the same brake_someip_multi /
        # motor_someip_multi SCXML files but with a different deploy.yaml
        # (`deploy_someip_late_boot.yaml`) so the generated TransportRouter
        # picks up `outbound_buffer: max_pending_per_target: 8` on brake.
        # Outputs land in a separate directory so the same _transport.h
        # name does not collide with the `MESH_SOMEIP_MULTI_OUTPUT_DIR`
        # variant that the happy-path fixtures consume.
        set(MESH_SOMEIP_LATE_BOOT_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_late_boot_generated")

        sce_mesh_fixture_generations(MESH_SOMEIP_LATE_BOOT_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_LATE_BOOT_OUTPUT_DIR}"
            MACHINES brake_someip_multi motor_someip_multi
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_late_boot.yaml"
            LABEL "Mesh someip late-boot (§10.10)")

        add_executable(mesh_someip_late_boot_test
            mesh/test_mesh_someip_late_boot.cpp
            ${MESH_SOMEIP_LATE_BOOT_HEADERS}
        )

        target_include_directories(mesh_someip_late_boot_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_LATE_BOOT_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_late_boot_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_late_boot_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_late_boot_test)
        add_test(NAME mesh_someip_late_boot
                 COMMAND mesh_someip_late_boot_test)
        set_tests_properties(mesh_someip_late_boot PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_someip_late_boot.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # Session J: SOME/IP eventgroup notification (server-initiated push).
        # Motor raises field.notify.vehicle_speed spontaneously (no preceding
        # getter/setter) → offer_event + notify path.
        add_executable(mesh_someip_eventgroup_engine_driven_test
            mesh/test_mesh_someip_eventgroup_engine_driven.cpp
            ${MESH_SOMEIP_MULTI_HEADERS}
        )

        target_include_directories(mesh_someip_eventgroup_engine_driven_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_eventgroup_engine_driven_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_eventgroup_engine_driven_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_eventgroup_engine_driven_test)
        add_test(NAME mesh_someip_eventgroup_engine_driven
                 COMMAND mesh_someip_eventgroup_engine_driven_test)
        set_tests_properties(mesh_someip_eventgroup_engine_driven PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_eventgroup.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")

        # ── Gap S6: SOME/IP EventUnsubscribe E2E ──────────────────────
        # Closes next_session_someip_s6_event_unsubscribe.md: verifies
        # that app.unsubscribe() on PatternKind::EventUnsubscribe
        # retracts the subscription end-to-end. Dedicated fixture pair
        # so Session C's multi-pattern assertions stay undisturbed.
        set(MESH_SOMEIP_UNSUB_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_unsub_generated")

        sce_mesh_fixture_generations(MESH_SOMEIP_UNSUB_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_UNSUB_OUTPUT_DIR}"
            MACHINES brake_someip_unsub motor_someip_unsub
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_unsub.yaml"
            LABEL "Mesh someip unsub")

        add_executable(mesh_someip_unsubscribe_test
            mesh/test_mesh_someip_unsubscribe.cpp
            ${MESH_SOMEIP_UNSUB_HEADERS}
        )

        target_include_directories(mesh_someip_unsubscribe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SOMEIP_UNSUB_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_unsubscribe_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_unsubscribe_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_unsubscribe_test)
        add_test(NAME mesh_someip_unsubscribe
                 COMMAND mesh_someip_unsubscribe_test)
        set_tests_properties(mesh_someip_unsubscribe PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_unsub.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")
    else()
        message(STATUS "vsomeip3 not found — skipping mesh_someip_compile_test")
    endif()

    # ── zenoh_transport compile verification ──────────────────
    # Validates that generated Zenoh transport code compiles against
    # real zenoh-cpp headers. Gated on find_package(zenohcxx).
    #
    # zenoh-cpp's CMake config imports `zenohc::lib` to define the
    # `zenohcxx::zenohc` target — so zenohc must be discovered first.
    find_package(zenohc QUIET)
    find_package(zenohcxx QUIET)
    if(zenohc_FOUND AND zenohcxx_FOUND)
        set(MESH_ZENOH_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_generated")

        # brake with the zenoh deploy, motor without one.
        sce_mesh_fixture_generations(_MESH_ZENOH_BRAKE_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_OUTPUT_DIR}" MACHINES brake
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh.yaml" LABEL "Mesh zenoh")
        sce_mesh_fixture_generations(_MESH_ZENOH_MOTOR_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_OUTPUT_DIR}" MACHINES motor LABEL "Mesh zenoh")
        set(MESH_ZENOH_HEADERS ${_MESH_ZENOH_BRAKE_HEADERS} ${_MESH_ZENOH_MOTOR_HEADERS})

        add_executable(mesh_zenoh_compile_test
            mesh/test_mesh_zenoh.cpp
            ${MESH_ZENOH_HEADERS}
        )

        target_include_directories(mesh_zenoh_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_OUTPUT_DIR}
        )

        target_link_libraries(mesh_zenoh_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_zenoh_compile_test)

        apply_sce_test_policies(mesh_zenoh_compile_test)

        add_test(NAME mesh_zenoh_compile_verification COMMAND mesh_zenoh_compile_test)

        # ── Session G: base zenoh single-pattern runtime E2E ──────────
        # Counterpart to the multi-pattern tests — exercises the simple
        # brake.scxml + deploy_zenoh.yaml fixture end-to-end (FireForget
        # only). Shares RESOURCE_LOCK with the multi-pattern runtime tests
        # because both fixtures listen on tcp/127.0.0.1:17447.
        add_executable(mesh_zenoh_runtime_test
            mesh/test_mesh_zenoh_runtime.cpp
            ${_MESH_ZENOH_BRAKE_HEADERS}
        )

        target_include_directories(mesh_zenoh_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_runtime_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_runtime_test)
        add_test(NAME mesh_zenoh_runtime COMMAND mesh_zenoh_runtime_test)
        set_tests_properties(mesh_zenoh_runtime PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # ── §9.6 Session 5: Zenoh scxml-invoke roundtrip ─────────────
        # Single-process proof that the §9.6 wire-14/20 lifecycle
        # travels over Zenoh. Parent + worker each open their own
        # zenoh::Session sharing it with no `<send>` zenoh target
        # (the codegen inserts "zenoh_keyexpr" into transport_types when a
        # §9.6 zenoh peer exists, which fires the existing zenoh.hxx
        # include block + zenoh::Session::open init() block). The
        # fixture trivial-final child reaches `<final>` during
        # initialize(), so the worker emits wire-15 + wire-18 in
        # the same pump tick and the parent reaches State::Pass via
        # done.invoke.remote_inv. The shared port 17448 is
        # serialised through ctest RESOURCE_LOCK
        # zenoh_invoke_port_17448 (distinct from
        # zenoh_multi_port_17447 used by the `<send>` zenoh tests).
        set(MESH_ZENOH_SCXML_INVOKE_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_scxml_invoke_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_SCXML_INVOKE_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_SCXML_INVOKE_OUTPUT_DIR}"
            MACHINES scxml_invoke_zenoh_parent scxml_invoke_zenoh_worker
            DEPLOY "${MESH_TEST_DIR}/deploy_scxml_invoke_zenoh.yaml"
            LABEL "Mesh §9.6 Session 5")

        add_executable(mesh_zenoh_scxml_invoke_roundtrip_test
            mesh/test_mesh_zenoh_scxml_invoke_roundtrip.cpp
            ${MESH_ZENOH_SCXML_INVOKE_HEADERS}
        )

        target_include_directories(mesh_zenoh_scxml_invoke_roundtrip_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_SCXML_INVOKE_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_scxml_invoke_roundtrip_test
            PRIVATE
                sce_runtime
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_scxml_invoke_roundtrip_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_scxml_invoke_roundtrip_test)
        add_test(NAME mesh_zenoh_scxml_invoke_roundtrip
                 COMMAND mesh_zenoh_scxml_invoke_roundtrip_test)
        set_tests_properties(mesh_zenoh_scxml_invoke_roundtrip PROPERTIES
            TIMEOUT 30
            # Port 17448 is shared with mesh_zenoh_liveliness_verification;
            # ctest only serialises tests that name the same RESOURCE_LOCK,
            # so both fixtures use the port-keyed identity to avoid the
            # under -j flake observed pre-2026-05-18 (different LOCK names
            # let ctest run them in parallel and bind() collided). Mirrors
            # the SOMEIP socket-namespace fix recorded in
            # `[[feedback-someip-netns-lock-sharing]]`.
            RESOURCE_LOCK zenoh_port_17448
        )

        # ── Session 5b: two-host Zenoh scxml-invoke crossdev ─────────
        # Parent and worker run in distinct Linux netns wired by veth,
        # each opening its own Zenoh peer session. Parent ECU listens
        # at tcp/172.16.10.1:17449; worker ECU connects to that
        # address. The §9.6 wire-14/15/18 lifecycle is exercised
        # across a real network stack — what the 1-process Session 5
        # roundtrip cannot cover because loopback collapses the
        # peer-mesh routing fabric Zenoh's TCP transport relies on.
        #
        # The parent listens on its own side's address, in a network
        # namespace its run made, so the port cannot meet a listener of
        # another test and takes no RESOURCE_LOCK. Registered under
        # SCE_ENABLE_NETNS_TESTS with the other two-host fixtures.
        if(SCE_ENABLE_NETNS_TESTS)
            include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/two_host_test.cmake)

            set(MESH_ZENOH_CROSSDEV_OUTPUT_DIR
                "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_scxml_invoke_crossdev_generated")

            foreach(_role parent worker)
                sce_mesh_fixture_generations(MESH_ZENOH_CROSSDEV_${_role}_HEADERS
                    OUTPUT_DIR "${MESH_ZENOH_CROSSDEV_OUTPUT_DIR}"
                    MACHINES scxml_invoke_zenoh_crossdev_${_role}
                    DEPLOY "${MESH_TEST_DIR}/deploy_scxml_invoke_zenoh_crossdev.yaml"
                    LABEL "Mesh §9.6 Session 5b")
            endforeach()

            add_executable(mesh_zenoh_scxml_invoke_crossdev_parent
                mesh/test_mesh_zenoh_scxml_invoke_crossdev_parent.cpp
                ${MESH_ZENOH_CROSSDEV_parent_HEADERS}
            )
            target_include_directories(mesh_zenoh_scxml_invoke_crossdev_parent
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_ZENOH_CROSSDEV_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh
            )
            target_link_libraries(mesh_zenoh_scxml_invoke_crossdev_parent
                PRIVATE sce_runtime sce_mesh_common zenohcxx::zenohc)
            target_compile_features(mesh_zenoh_scxml_invoke_crossdev_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_zenoh_scxml_invoke_crossdev_parent)

            add_executable(mesh_zenoh_scxml_invoke_crossdev_worker
                mesh/test_mesh_zenoh_scxml_invoke_crossdev_worker.cpp
                ${MESH_ZENOH_CROSSDEV_worker_HEADERS}
            )
            target_include_directories(mesh_zenoh_scxml_invoke_crossdev_worker
                PRIVATE
                    ${CMAKE_SOURCE_DIR}/sce/include
                    ${MESH_ZENOH_CROSSDEV_OUTPUT_DIR}
                    ${CMAKE_CURRENT_SOURCE_DIR}/mesh
            )
            target_link_libraries(mesh_zenoh_scxml_invoke_crossdev_worker
                PRIVATE sce_runtime sce_mesh_common zenohcxx::zenohc)
            target_compile_features(mesh_zenoh_scxml_invoke_crossdev_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_zenoh_scxml_invoke_crossdev_worker)

            sce_register_two_host_mesh_test(
                NAME    mesh_zenoh_scxml_invoke_crossdev
                WORKER  mesh_zenoh_scxml_invoke_crossdev_worker
                PARENT  mesh_zenoh_scxml_invoke_crossdev_parent
                TIMEOUT 60)

            # ── Session 5c: two-host Zenoh donedata crossdev ─────────
            # Sister to mesh_session_f_crossdev_donedata (custom_tcp
            # 2-process) and mesh_zenoh_scxml_invoke_crossdev (5b
            # lifecycle). Reuses parent_session_f_donedata.scxml +
            # worker_session_f_donedata_{param,content,nested}.scxml
            # verbatim — the ONLY axis that changes is the deploy.yaml
            # rebinding peers onto Zenoh, which is the textbook §9.6
            # transport-axis abstraction proof. Reaching State::Pass
            # implies all three donedata shapes (param object, primitive
            # content, nested object/array/integer) survived a real
            # netns + veth + Zenoh TCP round-trip with semantically
            # equivalent decoded `_event.data` to the shm baseline.
            #
            # Its own port (17450), on its own run's namespaces like the 5b
            # lifecycle's (17449): no RESOURCE_LOCK.
            set(MESH_ZENOH_CROSSDEV_DONEDATA_OUTPUT_DIR
                "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_session_f_crossdev_donedata_generated")

            sce_mesh_fixture_generations(MESH_ZENOH_CROSSDEV_DONEDATA_PARENT_HEADERS
                OUTPUT_DIR "${MESH_ZENOH_CROSSDEV_DONEDATA_OUTPUT_DIR}"
                MACHINES parent_session_f_donedata
                DEPLOY "${MESH_TEST_DIR}/deploy_session_f_donedata_zenoh_crossdev.yaml"
                LABEL "Mesh §9.6 Session 5c Zenoh donedata")
            sce_mesh_fixture_generations(MESH_ZENOH_CROSSDEV_DONEDATA_WORKER_HEADERS
                OUTPUT_DIR "${MESH_ZENOH_CROSSDEV_DONEDATA_OUTPUT_DIR}"
                MACHINES worker_session_f_donedata_param worker_session_f_donedata_content
                         worker_session_f_donedata_nested
                DEPLOY "${MESH_TEST_DIR}/deploy_session_f_donedata_zenoh_crossdev.yaml"
                LABEL "Mesh §9.6 Session 5c Zenoh donedata")

            add_executable(mesh_zenoh_session_f_crossdev_donedata_worker
                mesh/test_mesh_zenoh_session_f_crossdev_donedata_worker.cpp
                ${MESH_ZENOH_CROSSDEV_DONEDATA_WORKER_HEADERS})
            target_include_directories(mesh_zenoh_session_f_crossdev_donedata_worker
                PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                        ${MESH_ZENOH_CROSSDEV_DONEDATA_OUTPUT_DIR})
            target_link_libraries(mesh_zenoh_session_f_crossdev_donedata_worker
                PRIVATE sce_runtime sce_mesh_common zenohcxx::zenohc)
            target_compile_features(mesh_zenoh_session_f_crossdev_donedata_worker PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_zenoh_session_f_crossdev_donedata_worker)

            add_executable(mesh_zenoh_session_f_crossdev_donedata_parent
                mesh/test_mesh_zenoh_session_f_crossdev_donedata_parent.cpp
                ${MESH_ZENOH_CROSSDEV_DONEDATA_PARENT_HEADERS})
            target_include_directories(mesh_zenoh_session_f_crossdev_donedata_parent
                PRIVATE ${CMAKE_SOURCE_DIR}/sce/include
                        ${MESH_ZENOH_CROSSDEV_DONEDATA_OUTPUT_DIR})
            target_link_libraries(mesh_zenoh_session_f_crossdev_donedata_parent
                PRIVATE sce_runtime sce_mesh_common zenohcxx::zenohc)
            target_compile_features(mesh_zenoh_session_f_crossdev_donedata_parent PRIVATE cxx_std_17)
            apply_sce_test_policies(mesh_zenoh_session_f_crossdev_donedata_parent)

            sce_register_two_host_mesh_test(
                NAME    mesh_zenoh_session_f_crossdev_donedata
                WORKER  mesh_zenoh_session_f_crossdev_donedata_worker
                PARENT  mesh_zenoh_session_f_crossdev_donedata_parent
                TIMEOUT 60)
        endif()

        # ── Base zenoh EventSubscribe runtime E2E ─────────────────────
        # Closes the gap flagged by next_session_cleanup_small.md Item 2:
        # the base zenoh codegen path had no EventSubscribe runtime
        # coverage (mesh_zenoh_runtime only exercised FireForget). New
        # fixture pair (brake_zenoh_base_subscribe.scxml +
        # motor_zenoh_base_subscribe.scxml) keeps the shared brake.scxml
        # untouched. Shares RESOURCE_LOCK zenoh_multi_port_17447 with
        # the other zenoh runtime tests.
        set(MESH_ZENOH_BASE_SUB_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_base_subscribe_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_BASE_SUB_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_BASE_SUB_OUTPUT_DIR}" MACHINES brake_zenoh_base_subscribe
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_base_subscribe.yaml"
            LABEL "Mesh zenoh base subscribe")

        add_executable(mesh_zenoh_base_subscribe_test
            mesh/test_mesh_zenoh_base_subscribe.cpp
            ${MESH_ZENOH_BASE_SUB_HEADERS}
        )

        target_include_directories(mesh_zenoh_base_subscribe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_BASE_SUB_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_base_subscribe_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_base_subscribe_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_base_subscribe_test)
        add_test(NAME mesh_zenoh_base_subscribe_verification
                 COMMAND mesh_zenoh_base_subscribe_test)
        set_tests_properties(mesh_zenoh_base_subscribe_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # ── Z5a: Zenoh machine-lifetime subscription runtime E2E (§13) ─
        # Pins the Z5a fix from mesh_zenoh_gaps_roadmap.md: deploy.yaml
        # `machines.<name>.subscriptions:` on a subscriptions-only
        # machine now reaches the wire through topology-synthesised
        # implicit targets. Before the synthesis landed, the generated
        # `route_send` had no arm for the subscription source (targets
        # came from SCXML <send> only), so the init()-time subscribe
        # envelope dropped silently. This fixture fails closed if
        # Z5a regresses — the subscriber is never declared and the
        # five published envelopes are all lost.
        #
        # Port 17453 is distinct from the 17447–17452 ports used by
        # the other zenoh runtime tests; isolating the RESOURCE_LOCK
        # keeps subscription state from bleeding into / from them.
        set(MESH_ZENOH_MACHINE_LIFETIME_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_machine_lifetime_subscribe_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_MACHINE_LIFETIME_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_MACHINE_LIFETIME_OUTPUT_DIR}"
            MACHINES brake_zenoh_machine_lifetime_subscribe
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_machine_lifetime_subscribe.yaml"
            LABEL "Mesh zenoh machine-lifetime subscribe")

        add_executable(mesh_zenoh_machine_lifetime_subscribe_test
            mesh/test_mesh_zenoh_machine_lifetime_subscribe.cpp
            ${MESH_ZENOH_MACHINE_LIFETIME_HEADERS}
        )

        target_include_directories(mesh_zenoh_machine_lifetime_subscribe_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MACHINE_LIFETIME_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_machine_lifetime_subscribe_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_machine_lifetime_subscribe_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_machine_lifetime_subscribe_test)
        add_test(NAME mesh_zenoh_machine_lifetime_subscribe_verification
                 COMMAND mesh_zenoh_machine_lifetime_subscribe_test)
        set_tests_properties(mesh_zenoh_machine_lifetime_subscribe_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_machine_lifetime_port_17453
        )

        # ── Gap 2a: zenoh_subscribers_ clobber reproduction (§10.9) ───
        # Pins the Gap 2a fix from docs/SCE_MESH_KEYING_AUDIT.md: under
        # the pre-fix codegen, subscription_refcount_ keyed on
        # (target, event) is paired with zenoh_subscribers_ keyed on
        # target alone, so an unsubscribe for any one (target, event)
        # that drives the refcount to zero erases the target-keyed
        # transport subscriber that siblings still need. This fixture
        # drives subscribe.alpha + subscribe.beta on #motor_clobber,
        # confirms both notifications reach the sender while live, then
        # unsubscribes alpha and asserts that notification.beta still
        # arrives. Under the pre-fix codegen the final wait times out.
        #
        # Port 17454 is distinct from the 17447–17453 ports used by the
        # other zenoh runtime tests; isolating the RESOURCE_LOCK keeps
        # subscription state from bleeding into / from them.
        set(MESH_ZENOH_SUB_CLOBBER_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_subscription_clobber_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_SUB_CLOBBER_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_SUB_CLOBBER_OUTPUT_DIR}"
            MACHINES brake_zenoh_subscription_clobber
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_subscription_clobber.yaml"
            LABEL "Mesh zenoh subscription clobber")

        add_executable(mesh_zenoh_subscription_clobber_test
            mesh/test_mesh_zenoh_subscription_clobber.cpp
            ${MESH_ZENOH_SUB_CLOBBER_HEADERS}
        )

        target_include_directories(mesh_zenoh_subscription_clobber_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_SUB_CLOBBER_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_subscription_clobber_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_subscription_clobber_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_subscription_clobber_test)
        add_test(NAME mesh_zenoh_subscription_clobber_verification
                 COMMAND mesh_zenoh_subscription_clobber_test)
        set_tests_properties(mesh_zenoh_subscription_clobber_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_subscription_clobber_port_17454
        )

        # ── SCE Mesh §10.10 Gap 5 (iii): Zenoh publisher-first OutboundBuffer ─
        # Closes the silent-drop on PUT-style patterns (FireForget,
        # FieldWrite) when the publisher declares before any subscriber.
        # Pre-§10.10 the `session.put` reached zenoh but was dropped (no
        # retention on a publisher-first sample). Post-§10.10 the
        # generated router declares a `zenoh::Publisher` + a
        # `MatchingListener` at init(), seeds readiness from
        # `get_matching_status`, and routes FireForget / FieldWrite
        # sends through `OutboundBuffer::admit`. When a subscriber
        # finally appears, `declare_matching_listener` fires →
        # `markReady` drains the buffer via publisher.put → subscriber
        # observes the previously-buffered envelope.
        #
        # The fixture selects its own loopback port and writes a private
        # session config, so unrelated host processes cannot occupy its port.
        set(MESH_ZENOH_PUBLISHER_FIRST_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_publisher_first_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_PUBLISHER_FIRST_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_PUBLISHER_FIRST_OUTPUT_DIR}"
            MACHINES brake_zenoh_publisher_first
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_publisher_first.yaml"
            LABEL "Mesh zenoh publisher-first (§10.10)")

        add_executable(mesh_zenoh_publisher_first_test
            mesh/test_mesh_zenoh_publisher_first.cpp
            ${MESH_ZENOH_PUBLISHER_FIRST_HEADERS}
        )

        target_include_directories(mesh_zenoh_publisher_first_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_PUBLISHER_FIRST_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_publisher_first_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_publisher_first_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_publisher_first_test)
        add_test(NAME mesh_zenoh_publisher_first_verification
                 COMMAND mesh_zenoh_publisher_first_test)
        set_tests_properties(mesh_zenoh_publisher_first_verification PROPERTIES
            TIMEOUT 30
        )

        # ── Session Z1: Zenoh liveliness PEER_PARTITIONED E2E (§16.7) ─
        # Verifies the generated router's liveliness token + subscriber
        # pair surfaces `error.communication` with reason
        # PEER_PARTITIONED when a peer's liveliness token is
        # undeclared. Port 17448 is distinct from the 17447 pool the
        # other mesh_zenoh_* tests share; isolating the lock keeps
        # liveliness state from bleeding between tests.
        set(MESH_ZENOH_LIVELINESS_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_liveliness_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_LIVELINESS_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_LIVELINESS_OUTPUT_DIR}" MACHINES brake_zenoh_liveliness
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_liveliness.yaml"
            LABEL "Mesh zenoh liveliness")

        add_executable(mesh_zenoh_liveliness_test
            mesh/test_mesh_zenoh_liveliness.cpp
            ${MESH_ZENOH_LIVELINESS_HEADERS}
        )

        target_include_directories(mesh_zenoh_liveliness_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_LIVELINESS_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_liveliness_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_liveliness_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_liveliness_test)
        add_test(NAME mesh_zenoh_liveliness_verification
                 COMMAND mesh_zenoh_liveliness_test)
        set_tests_properties(mesh_zenoh_liveliness_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_port_17448  # shared with mesh_zenoh_scxml_invoke_roundtrip
        )

        # ── §16.4 / §16.7 row 13 region-partition liveness E2E ───────
        # Session json5 that disables zenoh's UDP-multicast scouting.
        # Without it, the generated brake session discovers every other
        # zenoh peer running on the host regardless of TCP port choice
        # (zenoh's scouting is out-of-band and port-agnostic) — a
        # DELETE sample from e.g. mesh_zenoh_liveliness_verification
        # (port 17448) would leak into this observer and surface as a
        # stray PEER_PARTITIONED raise before the test's own drop.
        # Mirrors the isolation strategy used by the Z3 on_drop fixture.
        configure_file(
            "${CMAKE_CURRENT_SOURCE_DIR}/mesh/zenoh_region_liveness_session.json5"
            "${CMAKE_CURRENT_BINARY_DIR}/zenoh_region_liveness_session.json5"
            COPYONLY
        )

        # Orthogonal counterpart to mesh_zenoh_liveliness_verification.
        # brake_region_liveness is a two-region <parallel> machine
        # split across `brake_left_part` / `brake_right_part`; this
        # target compiles brake with `--partition brake_left_part`
        # so the generated router emits both the machine-level token
        # `sce/live/brake_region_liveness` and the partition-level
        # token `sce/live/brake_region_liveness/brake_left_part`.
        # A raw zenoh peer in the test declares the sibling partition
        # token (`.../brake_right_part`) and drops it, exercising the
        # row-13 REGION_PARTITIONED raise path. Port 17456 is
        # distinct from 17447-17455 used by the other zenoh runtime
        # fixtures; RESOURCE_LOCK isolates.
        set(MESH_ZENOH_REGION_LIVENESS_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_region_liveness_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_REGION_LIVENESS_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_REGION_LIVENESS_OUTPUT_DIR}" MACHINES brake_region_liveness
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_region_liveness.yaml"
            ARGS --partition brake_left_part
            LABEL "Mesh zenoh region liveness")

        add_executable(mesh_zenoh_region_liveness_test
            mesh/test_mesh_region_liveness_zenoh.cpp
            ${MESH_ZENOH_REGION_LIVENESS_HEADERS}
        )

        target_include_directories(mesh_zenoh_region_liveness_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_REGION_LIVENESS_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_region_liveness_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_region_liveness_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_region_liveness_test)
        add_test(NAME mesh_zenoh_region_liveness_verification
                 COMMAND mesh_zenoh_region_liveness_test)
        set_tests_properties(mesh_zenoh_region_liveness_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_region_liveness_port_17456
        )

        # ── Gap Z3: Zenoh session.get on_drop early-cancel E2E ────────
        # Verifies the generated router translates zenoh's query-drop
        # signal into `error.invoke.<id>` on a mesh-rpc invoke whose
        # queryable never answers. `zenoh_on_drop_session.json5` shortens
        # queries_default_timeout from 10 s to 300 ms so the test
        # completes in seconds; without the Z3 wiring brake would sit
        # out the 10 s `_mesh_deadline_ms` budget before error.invoke
        # surfaced. Port 17449 is distinct from the 17447 pool (multi-
        # pattern) and 17448 (liveliness); RESOURCE_LOCK isolates.
        configure_file(
            "${CMAKE_CURRENT_SOURCE_DIR}/mesh/zenoh_on_drop_session.json5"
            "${CMAKE_CURRENT_BINARY_DIR}/zenoh_on_drop_session.json5"
            COPYONLY
        )

        set(MESH_ZENOH_ON_DROP_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_on_drop_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_ON_DROP_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_ON_DROP_OUTPUT_DIR}" MACHINES brake_zenoh_on_drop
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_on_drop.yaml"
            LABEL "Mesh zenoh on_drop")

        add_executable(mesh_zenoh_on_drop_test
            mesh/test_mesh_zenoh_on_drop.cpp
            ${MESH_ZENOH_ON_DROP_HEADERS}
        )

        target_include_directories(mesh_zenoh_on_drop_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_ON_DROP_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_on_drop_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        # SCE_THREAD_SAFE: zenoh runtime thread raises error.invoke on
        # brake's external queue while the main thread drives step().
        # Without the define, std::sleep_for alone does not establish
        # happens-before per the C++ memory model — same rationale as
        # mesh_invoke_deadline_expiry.
        target_compile_definitions(mesh_zenoh_on_drop_test PRIVATE SCE_THREAD_SAFE)
        target_compile_features(mesh_zenoh_on_drop_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_on_drop_test)
        add_test(NAME mesh_zenoh_on_drop_verification
                 COMMAND mesh_zenoh_on_drop_test
                 WORKING_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}")
        set_tests_properties(mesh_zenoh_on_drop_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_port_17449
        )

        # ── Session Z2: server-side queryable deadline verification ───
        # Motor declares a zenoh server binding with query_timeout_ms=500
        # in deploy_zenoh_server_timeout.yaml. The test dispatches inbound
        # requests via a raw zenoh peer and verifies pending_server_queries_
        # entries are erased within timeout + slack when the engine never
        # responds. Port 17451 is distinct from the 17447/17448/17449/17450
        # pool; RESOURCE_LOCK isolates the listener.
        set(MESH_ZENOH_SERVER_TIMEOUT_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_server_timeout_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_SERVER_TIMEOUT_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_SERVER_TIMEOUT_OUTPUT_DIR}"
            MACHINES motor_zenoh_server_timeout
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_server_timeout.yaml"
            LABEL "Mesh zenoh server_timeout")

        add_executable(mesh_zenoh_server_timeout_test
            mesh/test_mesh_zenoh_server_timeout.cpp
            ${MESH_ZENOH_SERVER_TIMEOUT_HEADERS}
        )

        target_include_directories(mesh_zenoh_server_timeout_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_SERVER_TIMEOUT_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_server_timeout_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        # SCE_THREAD_SAFE: scheduler thread fires onServerQueryTimedOut
        # concurrently with the main thread reading pending_server_size().
        target_compile_definitions(mesh_zenoh_server_timeout_test PRIVATE SCE_THREAD_SAFE)
        target_compile_features(mesh_zenoh_server_timeout_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_server_timeout_test)
        add_test(NAME mesh_zenoh_server_timeout_verification
                 COMMAND mesh_zenoh_server_timeout_test
                 WORKING_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}")
        set_tests_properties(mesh_zenoh_server_timeout_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_server_timeout_port_17451
        )

        # ── Session E2-2: dedup injection regression (§10.5) ──────────
        # Hermetic (no live zenoh session, no network) integration test
        # that injects the same envelope twice into a generated Zenoh
        # router and asserts admitInbound drops the duplicate. Links
        # zenohcxx because the brake transport header includes <zenoh.hxx>
        # at the top-level, but no session is ever opened so the test is
        # both fast and lock-free.
        add_executable(mesh_dedup_injection_test
            mesh/test_mesh_dedup_injection.cpp
            ${_MESH_ZENOH_BRAKE_HEADERS}
        )

        target_include_directories(mesh_dedup_injection_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_dedup_injection_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_dedup_injection_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_dedup_injection_test)
        add_test(NAME mesh_dedup_injection_verification
                 COMMAND mesh_dedup_injection_test)
        set_tests_properties(mesh_dedup_injection_verification PROPERTIES
            TIMEOUT 10
        )

        # ── Session E2-ordering: ordering injection regression (§10.6) ─
        # Hermetic integration test for the generated admitOrdered on a
        # Zenoh binding with `ordering: required`. The fixture is a
        # dedicated deploy.yaml (deploy_ordered.yaml) so the existing
        # zenoh tests keep their baseline behavior. No session is
        # opened — envelopes are stamped by hand and injected directly
        # into admitOrdered. Verifies out-of-order → sorted release,
        # gap-timeout → error.communication.gap callback via
        # tickOrdering, and RpcReply bypass.
        set(MESH_ORDERED_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_ordered_generated")

        sce_mesh_fixture_generations(MESH_ORDERED_HEADERS
            OUTPUT_DIR "${MESH_ORDERED_OUTPUT_DIR}" MACHINES brake
            DEPLOY "${MESH_TEST_DIR}/deploy_ordered.yaml"
            LABEL "Mesh ordered (zenoh + ordering:required)")

        add_executable(mesh_order_injection_test
            mesh/test_mesh_order_injection.cpp
            ${MESH_ORDERED_HEADERS}
        )

        target_include_directories(mesh_order_injection_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ORDERED_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_order_injection_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_order_injection_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_order_injection_test)
        add_test(NAME mesh_order_injection_verification
                 COMMAND mesh_order_injection_test)
        set_tests_properties(mesh_order_injection_verification PROPERTIES
            TIMEOUT 10
        )

        # docs/adr/0085, section 3.2: the causal route over zenoh_keyexpr,
        # hermetic (no session is opened).
        sce_mesh_causal_injection_test(zenoh KIND zenoh_keyexpr LIBS zenohcxx::zenohc)

        # ── Session D: zenoh multi-pattern compile verification ──────
        # brake_zenoh_multi.scxml exercises all four zenoh capability
        # categories (FireForget/RpcRequest/EventSubscribe/FieldRead/
        # FieldWrite). Validates that the generated send_zenoh dispatcher
        # compiles against zenoh-cpp with every switch branch realized.
        set(MESH_ZENOH_MULTI_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_multi_generated")

        # The client (multi-pattern) and the server (Session E), each with
        # its transport.
        foreach(_side brake motor)
            sce_mesh_fixture_generations(MESH_ZENOH_MULTI_${_side}_HEADERS
                OUTPUT_DIR "${MESH_ZENOH_MULTI_OUTPUT_DIR}"
                MACHINES ${_side}_zenoh_multi
                DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_multi.yaml"
                LABEL "Mesh zenoh multi")
        endforeach()
        set(MESH_ZENOH_MULTI_HEADERS
            ${MESH_ZENOH_MULTI_brake_HEADERS} ${MESH_ZENOH_MULTI_motor_HEADERS})

        add_executable(mesh_zenoh_multipattern_compile_test
            mesh/test_mesh_zenoh_multipattern.cpp
            ${MESH_ZENOH_MULTI_HEADERS}
        )

        target_include_directories(mesh_zenoh_multipattern_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
        )

        target_link_libraries(mesh_zenoh_multipattern_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_multipattern_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_zenoh_multipattern_compile_test)
        apply_sce_test_policies(mesh_zenoh_multipattern_compile_test)
        add_test(NAME mesh_zenoh_multipattern_compile_verification
                 COMMAND mesh_zenoh_multipattern_compile_test)

        # ── Session D: zenoh multi-pattern peer-mode runtime E2E ─────
        # Exercises the generated send_zenoh dispatcher end-to-end in peer
        # mode (no daemon). Two zenoh::Session instances in the same
        # process with explicit locators for deterministic discovery.
        # Proves: (a) zenoh peer-mode discovery works without routerd;
        # (b) envelope round-trip across FireForget/RpcRequest/EventSubscribe
        # preserves PatternKind + payload via CBOR encode/decode;
        # (c) RPC reply correlation is native (session.get on_reply closure).
        add_executable(mesh_zenoh_multipattern_runtime_test
            mesh/test_mesh_zenoh_multipattern_runtime.cpp
            ${MESH_ZENOH_MULTI_HEADERS}
        )

        target_include_directories(mesh_zenoh_multipattern_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_multipattern_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_multipattern_runtime_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_multipattern_runtime_test)
        add_test(NAME mesh_zenoh_multipattern_runtime
                 COMMAND mesh_zenoh_multipattern_runtime_test)
        # Give peer discovery room even on busy CI nodes. RESOURCE_LOCK
        # serializes tests that bind the shared loopback port declared in
        # deploy_zenoh_multi.yaml so parallel runs don't fight for it.
        set_tests_properties(mesh_zenoh_multipattern_runtime PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # ── Session F: zenoh server-side runtime E2E ──────────────────
        # Exercises the generated server-side TransportRouter (declare_queryable,
        # pending_server_queries_, handleServerResponse) end-to-end in peer
        # mode. Proves: (a) queryable callback receives and stores Query;
        # (b) handleServerResponse correlates by UUID and calls Query::reply;
        # (c) CBOR payload round-trips through server encode/decode.
        add_executable(mesh_zenoh_server_runtime_test
            mesh/test_mesh_zenoh_server_runtime.cpp
            ${MESH_ZENOH_MULTI_motor_HEADERS}
        )

        target_include_directories(mesh_zenoh_server_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_server_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_server_runtime_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_server_runtime_test)
        add_test(NAME mesh_zenoh_server_runtime
                 COMMAND mesh_zenoh_server_runtime_test)
        set_tests_properties(mesh_zenoh_server_runtime PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # ── Session F: mesh-rpc over Zenoh end-to-end ─────────────────
        # Full client↔server round-trip: brake send_zenoh RpcRequest →
        # motor queryable → handleServerResponse → Query::reply → brake
        # on_reply → type rewrite → brake dispatchToSender. Both routers
        # use generated transport headers with peer-mode sessions.
        add_executable(mesh_zenoh_rpc_e2e_test
            mesh/test_mesh_zenoh_rpc_e2e.cpp
            ${MESH_ZENOH_MULTI_HEADERS}
        )

        target_include_directories(mesh_zenoh_rpc_e2e_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_rpc_e2e_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_rpc_e2e_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_rpc_e2e_test)
        add_test(NAME mesh_zenoh_rpc_e2e
                 COMMAND mesh_zenoh_rpc_e2e_test)
        set_tests_properties(mesh_zenoh_rpc_e2e PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # ── Session I: engine-driven RPC/FieldRead over Zenoh ─────────
        # Unlike mesh_zenoh_server_runtime (TestSenderEngine recorder +
        # manual handleServerResponse), this test binds the real
        # motor_zenoh_multi SM to TransportRouter and drives it with a
        # step() pump thread. The engine's onentry <raise> and codegen-
        # injected <send> are what produce the reply — any regression in
        # that chain (raise suppression, invoke_id propagation,
        # resolvePattern → RpcReply mis-routing, handleServerResponse
        # correlation key mismatch) surfaces here.
        add_executable(mesh_zenoh_rpc_engine_driven_test
            mesh/test_mesh_zenoh_rpc_engine_driven.cpp
            ${MESH_ZENOH_MULTI_motor_HEADERS}
        )

        target_include_directories(mesh_zenoh_rpc_engine_driven_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_rpc_engine_driven_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_rpc_engine_driven_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_rpc_engine_driven_test)
        add_test(NAME mesh_zenoh_rpc_engine_driven
                 COMMAND mesh_zenoh_rpc_engine_driven_test)
        set_tests_properties(mesh_zenoh_rpc_engine_driven PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )

        # Session J: Zenoh eventgroup notification (server-initiated push).
        # Motor raises field.notify.position spontaneously (no preceding
        # getter/setter) → session.put on the server key.
        add_executable(mesh_zenoh_eventgroup_engine_driven_test
            mesh/test_mesh_zenoh_eventgroup_engine_driven.cpp
            ${MESH_ZENOH_MULTI_motor_HEADERS}
        )

        target_include_directories(mesh_zenoh_eventgroup_engine_driven_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_ZENOH_MULTI_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_zenoh_eventgroup_engine_driven_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
        )

        target_compile_features(mesh_zenoh_eventgroup_engine_driven_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_eventgroup_engine_driven_test)
        add_test(NAME mesh_zenoh_eventgroup_engine_driven
                 COMMAND mesh_zenoh_eventgroup_engine_driven_test)
        set_tests_properties(mesh_zenoh_eventgroup_engine_driven PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_multi_port_17447
        )
    else()
        message(STATUS "zenohcxx not found — skipping mesh_zenoh_compile_test")
    endif()

    # DDS discovery is hoisted here from the §8.2 multi-pattern block
    # below: the §14.4 pool fixture binds a DDS target too, and a gate
    # that reads `CycloneDDS_FOUND` before `find_package` has run would
    # silently take the else-branch on a machine that HAS Cyclone
    # installed — skipping the very fixture that proves the DDS pool
    # arm. `find_package(... QUIET)` is idempotent, so the later block
    # is unaffected.
    find_package(CycloneDDS QUIET)
    find_package(CycloneDDS-CXX QUIET)

    # ── SCE_MESH.md §14.4 pool compile verification ──────────────
    # pool_client exercises every cell of the (pool shape x member
    # carrier) registry matrix in a single generated header:
    #   * Zenoh, Open + StringSegment — runtime KeyExpr assembled from
    #     the `id` <param> and the binding's `sce/player/{id}` key.
    #   * SOME/IP, Bounded + TypedInstanceId — runtime instance id
    #     selected from `inst`, validated against `instances: [1, 2, 3]`.
    #   * DDS, Bounded + StringSegment — one `Dds::Client` per `members:`
    #     entry built at init() on a build-time-substituted topic, with
    #     the runtime `corner` <param> selecting among them.
    # The DDS binding is what makes this a matrix rather than a list: it
    # shares a shape with SOME/IP and a carrier with Zenoh, so a template
    # that keyed emission off the transport name instead of the two axes
    # would fail here.
    # Gated on all three stacks being discovered because the fixture's
    # deploy.yaml binds each transport for at least one target.
    if(vsomeip3_FOUND AND zenohc_FOUND AND zenohcxx_FOUND
       AND CycloneDDS_FOUND AND CycloneDDS-CXX_FOUND)
        set(MESH_POOL_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_pool_generated")

        sce_mesh_fixture_generations(MESH_POOL_HEADERS
            OUTPUT_DIR "${MESH_POOL_OUTPUT_DIR}" MACHINES pool_client
            DEPLOY "${MESH_TEST_DIR}/deploy_pool.yaml"
            LABEL "Mesh pool (§14.4 pool dispatch)")

        add_executable(mesh_pool_compile_test
            mesh/test_mesh_pool_compile.cpp
            ${MESH_POOL_HEADERS}
        )

        target_include_directories(mesh_pool_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_POOL_OUTPUT_DIR}
        )

        target_link_libraries(mesh_pool_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                sce_mesh_dds_types
                vsomeip3
                zenohcxx::zenohc
                CycloneDDS-CXX::ddscxx
        )

        target_compile_features(mesh_pool_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_pool_compile_test)

        apply_sce_test_policies(mesh_pool_compile_test)

        add_test(NAME mesh_pool_compile_verification COMMAND mesh_pool_compile_test)
    else()
        message(STATUS "vsomeip3 / zenohcxx / CycloneDDS not all found — skipping mesh_pool_compile_test")
    endif()

    # ── SCE_MESH.md §14.4 server-pool compile verification ──
    # motor_pool exercises the SERVER-side multi-instance branch of
    # mesh_transport.h.jinja2 (Gap 7):
    #   * deploy.yaml `server.instances: [1, 2]` accepted at parse
    #     (transport registry flag supports_multi_instance_server=true)
    #   * ServerBinding.instance_pool carries the list through topology
    #   * template emits SOMEIP_SERVER_INSTANCES std::array and init()
    #     iterates it (one offer_service + one register_message_handler
    #     per (instance, method))
    # Compilation + static_assert are the test; runtime per-instance
    # dispatch (msg->get_instance() → per-session SCXMLSession) is
    # tracked separately under the Gap 7 roadmap. SOME/IP-only —
    # Zenoh's registry flag stays false (KeyExpr is not a peer
    # identity), so no Zenoh counterpart exists.
    if(vsomeip3_FOUND)
        set(MESH_SERVER_POOL_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_server_pool_generated")

        sce_mesh_fixture_generations(MESH_SERVER_POOL_HEADERS
            OUTPUT_DIR "${MESH_SERVER_POOL_OUTPUT_DIR}" MACHINES motor_pool
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_pool_server.yaml"
            LABEL "Mesh server pool (§14.4)")

        add_executable(mesh_someip_server_pool_compile_test
            mesh/test_mesh_someip_server_pool_compile.cpp
            ${MESH_SERVER_POOL_HEADERS}
        )

        target_include_directories(mesh_someip_server_pool_compile_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SERVER_POOL_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_server_pool_compile_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_server_pool_compile_test PRIVATE cxx_std_17)
        sce_pin_cxx17(mesh_someip_server_pool_compile_test)

        apply_sce_test_policies(mesh_someip_server_pool_compile_test)

        add_test(NAME mesh_someip_server_pool_compile
                 COMMAND mesh_someip_server_pool_compile_test)

        # ── SCE_MESH.md §14.4 server-pool runtime dispatch proof ──
        # Companion to mesh_someip_server_pool_compile. The compile test
        # only proves SOMEIP_SERVER_INSTANCES + N_SESSIONS +
        # session_index_for_instance render correctly; this test proves
        # the per-instance handler lambdas actually dispatch inbound
        # vsomeip messages to the matching sessions_[idx] slot.
        # Without it the whole §14.4 runtime dispatch contract
        # (msg->get_instance() → session_idx → sessions_[idx]) is
        # unobservable and a regression that mis-captured server_instance
        # or short-circuited dispatch to sessions_[0] would compile clean.
        add_executable(mesh_someip_server_pool_runtime_test
            mesh/test_mesh_someip_server_pool_runtime.cpp
            ${MESH_SERVER_POOL_HEADERS}
        )

        target_include_directories(mesh_someip_server_pool_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${MESH_SERVER_POOL_OUTPUT_DIR}
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
        )

        target_link_libraries(mesh_someip_server_pool_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_server_pool_runtime_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_server_pool_runtime_test)
        add_test(NAME mesh_someip_server_pool_runtime
                 COMMAND mesh_someip_server_pool_runtime_test)
        set_tests_properties(mesh_someip_server_pool_runtime PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_motor_pool.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")
    else()
        message(STATUS "vsomeip3 not found — skipping mesh_someip_server_pool_compile_test")
    endif()

    # ── SCE_MESH.md §14.4 SOME/IP pool `<send>` runtime verification ──
    # The server-pool tests above cover the receiving end (one router
    # hosting N instances). This covers the CLIENT end on the `<send>`
    # path: which declared member a send addressed to a pool binding
    # actually lands on.
    #
    #   engine onentry → <param inst> evaluated against the Lua datamodel
    #     → buildEventDataJson → mesh send callback → route_send
    #     → SOME/IP pool arm → set_instance(runtime id) → app.send
    #     → raw harness offering BOTH instances counts per member
    #
    # It is the pool leg with the worst failure mode: an unresolved
    # instance id is not absent, it is the binding default, so the
    # request is delivered to the wrong member with no error on either
    # end. A generated router cannot be the observer — it binds one
    # instance, and the claim is about telling two apart.
    #
    # The harness owns routing (`routing: pool_send_harness` in
    # vsomeip_e2e_pool_send.json) and the fixture declares its own
    # `network:` so /tmp/sce_someip_pool_send-* never collides with a
    # sibling SOME/IP fixture under ctest -j.
    if(vsomeip3_FOUND)
        set(MESH_SOMEIP_POOL_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_someip_pool_generated")

        # The sender's machine and transport from one run with its deploy,
        # as every Mesh sender here: the machine was generated without the
        # deploy while its transport was generated with it, so the two
        # headers the test compiles described two different models.
        sce_mesh_fixture_generations(MESH_SOMEIP_POOL_HEADERS
            OUTPUT_DIR "${MESH_SOMEIP_POOL_OUTPUT_DIR}" MACHINES pool_sender_someip
            DEPLOY "${MESH_TEST_DIR}/deploy_someip_pool.yaml"
            LABEL "Mesh someip pool send (§14.4)")

        add_executable(mesh_someip_pool_test
            mesh/test_mesh_someip_pool.cpp
            ${MESH_SOMEIP_POOL_HEADERS}
        )

        target_include_directories(mesh_someip_pool_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
                ${MESH_SOMEIP_POOL_OUTPUT_DIR}
        )

        target_link_libraries(mesh_someip_pool_test
            PRIVATE
                sce_base
                sce_runtime
                sce_mesh_common
                vsomeip3
        )

        target_compile_features(mesh_someip_pool_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_someip_pool_test)

        add_test(NAME mesh_someip_pool_send_runtime COMMAND mesh_someip_pool_test)
        set_tests_properties(mesh_someip_pool_send_runtime PROPERTIES
            TIMEOUT 30
            ENVIRONMENT "VSOMEIP_CONFIGURATION=${CMAKE_CURRENT_SOURCE_DIR}/mesh/vsomeip_e2e_pool_send.json;LD_LIBRARY_PATH=${vsomeip3_DIR}:$ENV{LD_LIBRARY_PATH}")
    else()
        message(STATUS "vsomeip3 not found — skipping mesh_someip_pool_test")
    endif()

    # ── SCE_MESH.md §14.4 Zenoh pool runtime verification ──────────
    # Compile-only pool_client verifies the generated pool branches
    # instantiate; this test drives the Zenoh pool path end-to-end:
    #
    #   engine onentry → performMeshInvoke → Zenoh pool branch
    #     → substitute `{id}` token ("42") into `sce/player/{id}`
    #     → zenoh_session_.get("sce/player/42", ...)
    #     → harness queryable replies with invoke_id preserved
    #     → on_reply → admitInbound → dispatchToSender → handleReply
    #     → done.invoke raises → calling_gamer → ok
    #
    # Without this test a regression in the JSON decode / placeholder
    # scan / pool_key.replace flow would emit a well-formed binary
    # whose queries never reach any peer — the deadline path would
    # silently mask it as error.invoke.
    #
    # Zenoh-only fixture (pool_zenoh_client.scxml) so the test does
    # not need the vsomeip routing-manager daemon. Port 17452 is
    # reserved via RESOURCE_LOCK to stay clear of the 17447/17448/
    # 17449/17450 ports used by other Zenoh runtime tests.
    if(zenohc_FOUND AND zenohcxx_FOUND)
        set(MESH_POOL_ZENOH_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_pool_zenoh_generated")

        sce_mesh_fixture_generations(MESH_POOL_ZENOH_HEADERS
            OUTPUT_DIR "${MESH_POOL_ZENOH_OUTPUT_DIR}" MACHINES pool_zenoh_client
            DEPLOY "${MESH_TEST_DIR}/deploy_pool_zenoh.yaml"
            LABEL "Mesh pool Zenoh (§14.4 runtime)")

        add_executable(mesh_pool_zenoh_runtime_test
            mesh/test_mesh_pool_zenoh_runtime.cpp
            ${MESH_POOL_ZENOH_HEADERS}
        )

        target_include_directories(mesh_pool_zenoh_runtime_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${CMAKE_SOURCE_DIR}/tests/mesh
                ${MESH_POOL_ZENOH_OUTPUT_DIR}
        )

        target_link_libraries(mesh_pool_zenoh_runtime_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
                pthread
        )

        target_compile_features(mesh_pool_zenoh_runtime_test PRIVATE cxx_std_17)
        target_compile_definitions(mesh_pool_zenoh_runtime_test PRIVATE SCE_THREAD_SAFE)

        apply_sce_test_policies(mesh_pool_zenoh_runtime_test)

        add_test(NAME mesh_pool_zenoh_runtime_verification
                 COMMAND mesh_pool_zenoh_runtime_test)
        set_tests_properties(mesh_pool_zenoh_runtime_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_pool_port_17452
        )
    else()
        message(STATUS "zenohcxx not found — skipping mesh_pool_zenoh_runtime_test")
    endif()

    # ── SCE_MESH.md §14.4 Zenoh pool `<send>` runtime verification ──
    # The sibling test above drives the open pool through `<invoke>`;
    # this one drives it through `<send>`, the other dispatch path
    # §14.4 names. The two fail differently: a misaddressed `<invoke>`
    # eventually surfaces as error.invoke, while a misaddressed `<send>`
    # is a Zenoh put nobody subscribes to — lost with no error anywhere.
    #
    #   engine onentry → <param id> evaluated against the Lua datamodel
    #     → buildEventDataJson → mesh send callback → route_send
    #     → Zenoh pool arm → put on the substituted KeyExpr
    #     → raw WILDCARD subscriber records which address it took
    #
    # The subscriber is a wildcard rather than one bound to the expected
    # key so a regression names the address it actually used instead of
    # only reporting an absence. Port 17457 is this fixture's own
    # (17447-17456 are taken by the sibling Zenoh runtime fixtures).
    if(zenohc_FOUND AND zenohcxx_FOUND)
        set(MESH_ZENOH_POOL_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_pool_generated")

        # The sender's machine and transport from one run with its deploy,
        # as for the SOME/IP pool sender above.
        sce_mesh_fixture_generations(MESH_ZENOH_POOL_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_POOL_OUTPUT_DIR}" MACHINES pool_sender_zenoh
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_pool.yaml"
            LABEL "Mesh zenoh pool send (§14.4)")

        add_executable(mesh_zenoh_pool_test
            mesh/test_mesh_zenoh_pool.cpp
            ${MESH_ZENOH_POOL_HEADERS}
        )

        target_include_directories(mesh_zenoh_pool_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${CMAKE_CURRENT_SOURCE_DIR}/mesh
                ${MESH_ZENOH_POOL_OUTPUT_DIR}
        )

        target_link_libraries(mesh_zenoh_pool_test
            PRIVATE
                sce_base
                sce_runtime
                sce_mesh_common
                zenohcxx::zenohc
                pthread
        )

        target_compile_features(mesh_zenoh_pool_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_zenoh_pool_test)

        add_test(NAME mesh_zenoh_pool_send_runtime COMMAND mesh_zenoh_pool_test)
        set_tests_properties(mesh_zenoh_pool_send_runtime PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_pool_send_port_17457
        )
    else()
        message(STATUS "zenohcxx not found — skipping mesh_zenoh_pool_test")
    endif()

    # ── SCE_MESH.md §10.6.3 ordered-binding mesh-rpc stamp ──────────
    # A Zenoh binding with `ordering: required` carries a `<send>` and a
    # `<invoke type="sce:mesh-rpc">` request. A raw harness queryable on
    # the binding's key records the `sequence_no` of both and answers the
    # invoke's request:
    #
    #   engine onentry <send> → mesh send callback → stampSequence
    #   engine invoke → invokeMeshRpc → stampSequence
    #     → session.get on the ordered key → harness reads both stamps
    #     → reply → admitZenohInbound → admitOrdered → done.invoke
    #
    # The two must draw 1 and 2 from the binding's one counter; a request
    # that leaves unstamped is what an ordered receiver drops as
    # missingSequence (§16.7 row 11). Port 17458 is this fixture's own
    # (17447-17457 are taken by the sibling Zenoh runtime fixtures).
    if(zenohc_FOUND AND zenohcxx_FOUND)
        set(MESH_ZENOH_ORDERED_RPC_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_zenoh_ordered_rpc_generated")

        sce_mesh_fixture_generations(MESH_ZENOH_ORDERED_RPC_HEADERS
            OUTPUT_DIR "${MESH_ZENOH_ORDERED_RPC_OUTPUT_DIR}" MACHINES brake_zenoh_ordered_rpc
            DEPLOY "${MESH_TEST_DIR}/deploy_zenoh_ordered_rpc.yaml"
            LABEL "Mesh zenoh ordered mesh-rpc (§10.6.3)")

        add_executable(mesh_zenoh_ordered_rpc_test
            mesh/test_mesh_zenoh_ordered_rpc.cpp
            ${MESH_ZENOH_ORDERED_RPC_HEADERS}
        )

        target_include_directories(mesh_zenoh_ordered_rpc_test
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                ${CMAKE_SOURCE_DIR}/tests/mesh
                ${MESH_ZENOH_ORDERED_RPC_OUTPUT_DIR}
        )

        target_link_libraries(mesh_zenoh_ordered_rpc_test
            PRIVATE
                sce_base
                sce_mesh_common
                zenohcxx::zenohc
                pthread
        )

        target_compile_features(mesh_zenoh_ordered_rpc_test PRIVATE cxx_std_17)
        target_compile_definitions(mesh_zenoh_ordered_rpc_test PRIVATE SCE_THREAD_SAFE)

        apply_sce_test_policies(mesh_zenoh_ordered_rpc_test)

        add_test(NAME mesh_zenoh_ordered_rpc_verification
                 COMMAND mesh_zenoh_ordered_rpc_test)
        set_tests_properties(mesh_zenoh_ordered_rpc_verification PROPERTIES
            TIMEOUT 30
            RESOURCE_LOCK zenoh_ordered_rpc_port_17458
        )
    else()
        message(STATUS "zenohcxx not found — skipping mesh_zenoh_ordered_rpc_test")
    endif()

    # ── SCE_TEMPLATE_DIR injection for mesh rejection ctests ───────────
    # sce-codegen's `find_template_base` refuses the compile-time
    # CARGO_MANIFEST_DIR fallback in release builds (the only profile
    # cmake/SCECodegen.cmake accepts), so each ctest that fork+execs
    # sce-codegen must supply SCE_TEMPLATE_DIR via set_tests_properties
    # ENVIRONMENT — inheriting the developer's shell export is not a
    # contract ctest can rely on. Tests append their name to
    # SCE_REJECTION_TESTS; a single foreach at the end of the rejection
    # family applies the env so an 18th entry needs only the list append.
    set(SCE_REJECTION_TEST_ENV
        "SCE_TEMPLATE_DIR=${CMAKE_SOURCE_DIR}/tools/codegen/templates")
    set(SCE_REJECTION_TESTS)

    # ── Negative: event coverage violation must fail codegen ────
    # brake_bad.scxml sends "brake.activte" (typo) to #motor. The event
    # has no matching <transition> in motor.scxml, so TopologyError::
    # UncoveredEvents should fire before any code is written.
    #
    # We use a wrapper script rather than WILL_FAIL so the test asserts
    # the *specific* error path fires — a future regression where codegen
    # exits non-zero for an unrelated reason would otherwise masquerade
    # as a passing negative test.
    set(MESH_NEG_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_neg_generated")
    add_test(
        NAME mesh_event_coverage_rejection
        COMMAND "${MESH_TEST_DIR}/expect_coverage_failure.sh"
                "${SCE_CODEGEN}"
                "${MESH_TEST_DIR}/brake_bad.scxml"
                "${MESH_TEST_DIR}/deploy_bad.yaml"
                "${MESH_NEG_OUTPUT_DIR}"
    )
    list(APPEND SCE_REJECTION_TESTS mesh_event_coverage_rejection)

    # ── Negative: pattern capability violation must fail codegen ──
    # SHM advertises {FireForget, FieldAccess} only — it is a one-way
    # transport with no return channel. brake_shm_request.scxml sends
    # service.request.motor_status to #motor over SHM, which requires
    # RequestReply. Codegen MUST reject with
    # TopologyError::PatternCapabilityViolation BEFORE emitting any code.
    #
    # This test replaced the earlier zenoh rejection case (Session D made
    # zenoh a full RequestReply provider via queryable/query). Keeping the
    # positive coverage live ensures the capability-validation code path
    # doesn't silently die on future refactors.
    set(MESH_PATTERN_NEG_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_pattern_neg_generated")
    add_test(
        NAME mesh_pattern_capability_rejection
        COMMAND "${MESH_TEST_DIR}/expect_pattern_failure.sh"
                "${SCE_CODEGEN}"
                "${MESH_TEST_DIR}/brake_shm_request.scxml"
                "${MESH_TEST_DIR}/deploy_shm_request.yaml"
                "${MESH_PATTERN_NEG_OUTPUT_DIR}"
    )
    list(APPEND SCE_REJECTION_TESTS mesh_pattern_capability_rejection)

    # ── SCE_MESH §14 partition rule mutation matrix ─────────────────────
    # The deploy.rs (rules 6-10) and partitions.rs (rules 1, 2, 11) unit
    # suites in sce-build cover each rule's Rust-level semantics. These
    # ctests lift that coverage to the CLI + filesystem + JSON-diagnostic
    # layer: each fixture triggers one specific partition rule, and the
    # wrapper asserts a non-zero exit AND an NDJSON record whose `code`
    # field matches the expected slash path. A future regression that
    # silently disables a validator, or that re-routes the diagnostic
    # through a different code, falls out at ctest time.
    #
    # Entries: rule_id | diagnostic slash path | SCXML fixture.
    # The diagnostic codes mirror sce-build/src/forge/diagnostic.rs
    # `as_str` (authoritative) — drift is caught by the wrapper's grep
    # on the exact code string. Rule 11 shares a code with rule 2 by
    # design (same author-facing mistake via a different enumeration
    # path); its regression value comes from the nested-parallel SCXML
    # fixture, which fails back to an exit-zero run if enumerate_units
    # ever stopped recursing past the first `<parallel>`.
    set(MESH_PARTITION_NEG_MATRIX
        "1|mesh/deploy-partition-uncovered-unit|motor_partition_nested.scxml"
        "2|mesh/deploy-partition-partial-coverage-requires-default|motor_partition.scxml"
        # SCE_MESH.md §14 rule 5 — author-declared id carries the reserved
        # `__sce_synth_invoke__` infix with no matching parent stem in
        # `topology.*.machines`. The §9.6.6 rule 3 override carve-out
        # is not triggered because the parent would have to be declared
        # as its own machine for the infix-bearing entry to be admitted.
        "5|mesh/deploy-partition-synth-infix-collision|motor_partition.scxml"
        "6|mesh/deploy-partition-duplicate-name|motor_partition.scxml"
        "7|mesh/deploy-partition-multi-device|motor_partition.scxml"
        "8|mesh/deploy-partition-unit-duplicate|motor_partition.scxml"
        "9|mesh/deploy-partition-machine-not-listed|motor_partition.scxml"
        "10|mesh/deploy-partition-empty|motor_partition.scxml"
        "11|mesh/deploy-partition-partial-coverage-requires-default|motor_partition_nested.scxml"
        # SCE_MESH.md §14 rule 12 — five rejection shapes. 12a/b/c/e use
        # motor_partition.scxml (two regions, distributable). 12d uses
        # the same fixture plus a second `other_machine` entry so the
        # non-host claimant partition can carry a non-empty `contains:`
        # without hosting any region of the claimed parallel.
        "12a|mesh/partition-parallel-root-undesignated|motor_partition.scxml"
        "12b|mesh/partition-parallel-root-ambiguous|motor_partition.scxml"
        "12c|mesh/partition-parallel-root-not-in-machines|motor_partition.scxml"
        "12d|mesh/partition-parallel-root-non-host|motor_partition.scxml"
        "12e|mesh/partition-barrier-timeout-without-root|motor_partition.scxml"
        # §16.5 wire-21 transport implementation gap — custom_tcp
        # transport_binding on a partition that participates in a
        # distributed `<parallel>` route is rejected at deploy time
        # because the wire-21 channel emitter is shm-only.
        "12f|mesh/partition-wire21-custom-tcp-unimplemented|motor_partition.scxml"
    )
    foreach(_entry IN LISTS MESH_PARTITION_NEG_MATRIX)
        string(REPLACE "|" ";" _parts "${_entry}")
        list(GET _parts 0 _rule_id)
        list(GET _parts 1 _expected_code)
        list(GET _parts 2 _scxml)
        file(GLOB _yaml_glob
            "${MESH_TEST_DIR}/partition_rule${_rule_id}_*.yaml"
        )
        list(LENGTH _yaml_glob _yaml_count)
        if(NOT _yaml_count EQUAL 1)
            message(FATAL_ERROR
                "Mesh §14 partition matrix: expected exactly one "
                "partition_rule${_rule_id}_*.yaml fixture, found ${_yaml_count} "
                "(${_yaml_glob}). The wrapper invocation below pairs a rule ID "
                "with a single fixture; rename stale files so the glob resolves."
            )
        endif()
        list(GET _yaml_glob 0 _yaml)
        add_test(
            NAME mesh_partition_rule${_rule_id}_rejection
            COMMAND "${MESH_TEST_DIR}/expect_partition_failure.sh"
                    "${SCE_CODEGEN}"
                    "${MESH_TEST_DIR}/${_scxml}"
                    "${_yaml}"
                    "${CMAKE_CURRENT_BINARY_DIR}/mesh_partition_rule${_rule_id}_generated"
                    "${_expected_code}"
        )
        list(APPEND SCE_REJECTION_TESTS mesh_partition_rule${_rule_id}_rejection)
    endforeach()

    # ── SCE_MESH.md §9.6 L1393 cross-device scxml-remote transport ─────
    # Parent issues `<invoke type="scxml" src="#worker">` where worker
    # is declared on a different device. Without a
    # `machines.parent.bindings["#worker"].transport` entry the Session F
    # wire-14/20 dispatch has no target device, so
    # `validate_scxml_invoke_transport` rejects at deploy time. The
    # Rust-level unit suite in sce-build/crates/emit/src/lib.rs covers all three
    # failure variants (MissingBinding / TransportIncapable /
    # TransportUnwired); this ctest lifts the simplest variant to the
    # CLI + NDJSON layer so a future regression that silently disables
    # the validator or re-routes its diagnostic through a different code
    # fails at ctest time.
    add_test(
        NAME mesh_scxml_invoke_cross_device_missing_rejection
        COMMAND "${MESH_TEST_DIR}/expect_partition_failure.sh"
                "${SCE_CODEGEN}"
                "${MESH_TEST_DIR}/parent_crossdev_missing.scxml"
                "${MESH_TEST_DIR}/scxml_invoke_cross_device_missing_binding.yaml"
                "${CMAKE_CURRENT_BINARY_DIR}/mesh_scxml_invoke_cross_device_missing_generated"
                "mesh/deploy-scxml-invoke-cross-device-transport"
    )
    list(APPEND SCE_REJECTION_TESTS mesh_scxml_invoke_cross_device_missing_rejection)

    # ── deploy.yaml-only middleware switch demo ────────────────────────
    # Proves that the SAME brake.scxml compiles against four different
    # transports with zero source changes — only the deploy.yaml differs.
    # Each variant is verified to produce a transport header containing
    # a transport-specific marker (ensures dispatch actually happened).
    set(MESH_SWITCH_OUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_middleware_switch")
    add_test(
        NAME mesh_middleware_switch_demo
        COMMAND "${MESH_TEST_DIR}/mesh_middleware_switch_demo.sh"
                "${SCE_CODEGEN}"
                "${MESH_TEST_DIR}/brake.scxml"
                "${MESH_SWITCH_OUT_DIR}"
                "local:${MESH_TEST_DIR}/deploy.yaml:motor_.getPolicy()"
                "shm:${MESH_TEST_DIR}/deploy_shm.yaml:SCE::Mesh::ShmChannel"
                "someip:${MESH_TEST_DIR}/deploy_someip.yaml:vsomeip::application"
                "zenoh:${MESH_TEST_DIR}/deploy_zenoh.yaml:zenoh::Session"
    )
    list(APPEND SCE_REJECTION_TESTS mesh_middleware_switch_demo)

    # Apply SCE_TEMPLATE_DIR to every rejection-family ctest in one pass.
    foreach(_rejection_test IN LISTS SCE_REJECTION_TESTS)
        set_tests_properties(${_rejection_test} PROPERTIES
            ENVIRONMENT "${SCE_REJECTION_TEST_ENV}")
    endforeach()

    # ── SCE Mesh §16.8 distributed conformance harness — seed ──────────
    # §16.8.1 target shape: each W3C IRP test declared `yes` in
    # `tests/w3c_distributed_manifest.yaml` spawns its partitions as OS
    # processes and cross-compares the distributed verdict against the
    # §16.2 weak-equivalence properties. The seed below covers exactly
    # one test (test417 — `done.state.<parallel>` convergence on two
    # orthogonal regions); S5+ sessions extend the macro call list.
    #
    # The macro is scoped to this mesh guard so it never fires in
    # non-mesh builds and so the included CRTP headers can pull in the
    # wire-21 transport + tracker types without adding a conditional
    # compile path to sce_base.
    set(W3C_DIST_SRC_DIR "${CMAKE_CURRENT_SOURCE_DIR}/w3c/dist")
    set(W3C_DIST_OUT_ROOT "${CMAKE_CURRENT_BINARY_DIR}/w3c_dist_generated")

    # sce_generate_distributed_w3c_test(TEST_NUM)
    #
    # Wires one §16.8 seed into the build + ctest graph:
    #   1. Stage the committed `test${TEST_NUM}.scxml` from the fixture's
    #      directory (`sce_w3c_fixture_dir`, cmake/SCEW3CRegistry.cmake)
    #      into the build tree as `.../test${TEST_NUM}/test${TEST_NUM}.scxml`
    #      and copy the seed's deploy.yaml alongside when the tree is
    #      configured, so sce-codegen's `source: test${TEST_NUM}.scxml`
    #      reference resolves without an absolute path in the yaml.
    #   2. Declare one generation per partition from its plan
    #      (`--partition test${TEST_NUM}_main` and
    #      `--partition test${TEST_NUM}_worker`), each writing that
    #      partition's machine and transport into disjoint subdirs
    #      (main/, worker/). Per-partition namespaces are
    #      now baked as inner segments (`SCE::Generated::testXXX::
    #      P_<partition>`), so both headers can be ODR-co-included in
    #      a future single-runner binary. The shm fork+exec shape
    #      below is retained for symmetry with the rule-12 precedent.
    #   3. Build one partition binary per partition from the shared
    #      `w3c_dist_partition_runner.cpp` source with a per-target
    #      `SCE_W3C_DIST_PARTITION_HEADER=` define that selects which
    #      `Test${TEST_NUM}_{Main,Worker}.h` registers into the CRTP
    #      `PartitionRegistry`. Each binary ends up with exactly one
    #      entry in its registry.
    #   4. Build one driver binary from `run_distributed.cpp` with
    #      CMake-baked absolute paths to each partition binary +
    #      deploy_dir + partition names. The driver fork+execs both,
    #      waits, and turns per-partition verdicts into a ctest PASS/FAIL.
    #   5. Register the driver as ctest `w3c_distributed_conformance_testN`
    #      under the `w3c_distributed_conformance` label for S5+'s
    #      `ctest -L w3c_distributed_conformance -j` acid-test sweep.
    # A fixture's directory is named as every W3C route names it
    # (`sce_w3c_fixture_dir`, cmake/SCEW3CRegistry.cmake), included here as
    # well as by the W3C programs, whose family a tree can leave out.
    include(${CMAKE_SOURCE_DIR}/cmake/SCEW3CRegistry.cmake)
    function(sce_generate_distributed_w3c_test TEST_NUM)
        set(test_id "${TEST_NUM}")
        set(test_src_dir "${W3C_DIST_SRC_DIR}/test${TEST_NUM}")
        set(test_out_dir "${W3C_DIST_OUT_ROOT}/test${TEST_NUM}")
        set(main_out "${test_out_dir}/main")
        set(worker_out "${test_out_dir}/worker")
        set(staged_scxml "${test_out_dir}/test${TEST_NUM}.scxml")
        set(staged_deploy "${test_out_dir}/deploy.yaml")

        # Stage the fixture's committed SCXML and the seed's deploy.yaml into
        # the build tree when the tree is configured: each partition's
        # generation is planned from the staged document, so it has to be
        # on disk before the build starts, and `configure_file` makes an
        # edit to either reconfigure the tree, which is when the plan is
        # asked again. The committed SCXML is what every other W3C
        # pipeline generates from (cmake/SCEStaticW3CTest.cmake); this
        # seed converted the TXML at build time instead, which no
        # generation could be planned from.
        file(MAKE_DIRECTORY "${test_out_dir}")
        sce_w3c_fixture_dir(fixture_dir ${TEST_NUM})
        configure_file("${fixture_dir}/test${TEST_NUM}.scxml" "${staged_scxml}" COPYONLY)
        configure_file("${test_src_dir}/deploy.yaml" "${staged_deploy}" COPYONLY)

        # Per-partition codegen. One generation per partition produces the
        # Root and NonRoot shapes, each with its transport, from the same
        # SCXML + deploy.yaml; the `--partition` flag switches
        # `parallel_final.jinja2` between tracker-owning (Root) and
        # remote-send-callback (NonRoot).
        foreach(_role main worker)
            sce_codegen_generation(_W3C_DIST_${_role}
                DOCUMENT "${staged_scxml}"
                OUTPUT_DIR "${test_out_dir}/${_role}" LANGUAGE cpp
                DEPLOY "${staged_deploy}"
                ARGS --partition "test${TEST_NUM}_${_role}"
                COMMENT "§16.8 seed: codegen test${TEST_NUM} ${_role} partition")
        endforeach()

        # Partition binaries. Each shares `w3c_dist_partition_runner.cpp`
        # but selects its CRTP header via preprocessor define so exactly
        # one partition is registered per binary.
        set(main_bin "w3c_dist_test${TEST_NUM}_main")
        add_executable(${main_bin}
            "${W3C_DIST_SRC_DIR}/w3c_dist_partition_runner.cpp"
            ${_W3C_DIST_main_HEADERS}
        )
        target_include_directories(${main_bin}
            PRIVATE
                "${CMAKE_SOURCE_DIR}/sce/include"
                "${W3C_DIST_SRC_DIR}"
                "${main_out}"
        )
        target_compile_definitions(${main_bin}
            PRIVATE
                "SCE_W3C_DIST_PARTITION_HEADER=\"test${TEST_NUM}/Test${TEST_NUM}_Main.h\""
        )
        target_link_libraries(${main_bin} PRIVATE sce_base sce_mesh_common)
        target_compile_features(${main_bin} PRIVATE cxx_std_17)
        apply_sce_test_policies(${main_bin})

        set(worker_bin "w3c_dist_test${TEST_NUM}_worker")
        add_executable(${worker_bin}
            "${W3C_DIST_SRC_DIR}/w3c_dist_partition_runner.cpp"
            ${_W3C_DIST_worker_HEADERS}
        )
        target_include_directories(${worker_bin}
            PRIVATE
                "${CMAKE_SOURCE_DIR}/sce/include"
                "${W3C_DIST_SRC_DIR}"
                "${worker_out}"
        )
        target_compile_definitions(${worker_bin}
            PRIVATE
                "SCE_W3C_DIST_PARTITION_HEADER=\"test${TEST_NUM}/Test${TEST_NUM}_Worker.h\""
        )
        target_link_libraries(${worker_bin} PRIVATE sce_base sce_mesh_common)
        target_compile_features(${worker_bin} PRIVATE cxx_std_17)
        apply_sce_test_policies(${worker_bin})

        # Driver: per-test binary that fork+execs the partitions. Paths
        # come from `$<TARGET_FILE:>` generator expressions so the
        # driver is location-agnostic and survives `ctest
        # --output-on-failure` from any cwd (matches rule-12 pattern).
        set(driver_bin "w3c_dist_test${TEST_NUM}_driver")
        add_executable(${driver_bin} "${W3C_DIST_SRC_DIR}/run_distributed.cpp")
        target_compile_definitions(${driver_bin}
            PRIVATE
                "SCE_W3C_DIST_TEST_ID=\"${TEST_NUM}\""
                "SCE_W3C_DIST_MAIN_BIN=\"$<TARGET_FILE:${main_bin}>\""
                "SCE_W3C_DIST_MAIN_PARTITION=\"test${TEST_NUM}_main\""
                "SCE_W3C_DIST_WORKER_BIN=\"$<TARGET_FILE:${worker_bin}>\""
                "SCE_W3C_DIST_WORKER_PARTITION=\"test${TEST_NUM}_worker\""
                "SCE_W3C_DIST_DEPLOY_DIR=\"${test_out_dir}\""
        )
        add_dependencies(${driver_bin} ${main_bin} ${worker_bin})
        target_compile_features(${driver_bin} PRIVATE cxx_std_17)
        apply_sce_test_policies(${driver_bin})

        add_test(NAME w3c_distributed_conformance_test${TEST_NUM}
                 COMMAND ${driver_bin})
        set_tests_properties(w3c_distributed_conformance_test${TEST_NUM}
            PROPERTIES LABELS "w3c_distributed_conformance")
    endfunction()

    # §16.8 S4 seed. Per-test-unique partition names (`test${TEST_NUM}_*`)
    # baked into the codegen wire-21 shm channel keep the channel names
    # disjoint across tests, so S5+ additions can run truly in parallel
    # under `ctest -j` without a RESOURCE_LOCK family.
    sce_generate_distributed_w3c_test(417)

    # ── DDS multi-pattern verification ───────────────────────────────
    # Gated on Cyclone DDS being installed, the same way the zenoh and SOME/IP
    # fixtures gate on theirs: a developer without the transport gets a tree
    # that configures rather than a hard failure.
    #
    # Inside the mesh guard, not after it. These fixtures read MESH_TEST_DIR,
    # call sce_mesh_fixture_generations and link sce_mesh_common, none of which exist
    # when SCE_ENABLE_MESH is OFF — which is the default. Registered outside
    # the guard they still configured cleanly on a machine with Cyclone
    # installed, and emitted rules whose input path was the empty variable
    # expanded to `/`, so the failure surfaced only at build time as
    # `ninja: error: '/brake_dds_multi.scxml' ... missing`.
    find_package(CycloneDDS QUIET)
    find_package(CycloneDDS-CXX QUIET)
    if(CycloneDDS_FOUND AND CycloneDDS-CXX_FOUND)
        # One IDL type for the whole mesh (sce/idl/sce_mesh.idl): an opaque
        # octet sequence carrying the CBOR MeshEnvelope. Adding an event or a
        # machine changes no IDL, so this target never goes stale against a
        # topology — the divergence from OMG DDS-RPC's interface-per-service.
        idlcxx_generate(TARGET sce_mesh_dds_types
            FILES "${CMAKE_SOURCE_DIR}/sce/idl/sce_mesh.idl"
            WARNINGS no-implicit-extensibility)

        set(MESH_DDS_MULTI_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_dds_multi_generated")

        sce_mesh_fixture_generations(MESH_DDS_MULTI_HEADERS
            OUTPUT_DIR "${MESH_DDS_MULTI_OUTPUT_DIR}"
            MACHINES brake_dds_multi motor_dds_multi
            DEPLOY "${MESH_TEST_DIR}/deploy_dds_multi.yaml"
            LABEL "Mesh dds multi")

        add_executable(mesh_dds_multipattern_test
            mesh/test_mesh_dds_multipattern.cpp
            ${MESH_DDS_MULTI_HEADERS}
        )
        target_include_directories(mesh_dds_multipattern_test
            PRIVATE "${MESH_DDS_MULTI_OUTPUT_DIR}" "${MESH_TEST_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}"
        )
        target_link_libraries(mesh_dds_multipattern_test
            PRIVATE sce_mesh_common sce_base sce_mesh_dds_types CycloneDDS-CXX::ddscxx
        )
        target_compile_features(mesh_dds_multipattern_test PRIVATE cxx_std_17)
        # DDS is the one transport with no compile-only target of its own, so
        # its emitted shape reaches C++17 through this runtime target.
        sce_pin_cxx17(mesh_dds_multipattern_test)
        apply_sce_test_policies(mesh_dds_multipattern_test)
        add_test(NAME mesh_dds_multipattern COMMAND mesh_dds_multipattern_test)
        set_tests_properties(mesh_dds_multipattern PROPERTIES
            TIMEOUT 90
        )

        # docs/adr/0085, section 3.2: the causal route over dds, hermetic
        # (init() is not called, so no participant joins the domain).
        sce_mesh_causal_injection_test(dds KIND dds
            LIBS sce_mesh_dds_types CycloneDDS-CXX::ddscxx)

        # ── DDS server response deadline (SCE Mesh §9.5) ──
        # The DDS arm of the deadline matrix. Sibling of the SOME/IP and
        # custom_tcp arms; what it adds is the transport that parks the least
        # state — only the admitted correlation, because the reply rides the
        # paired topic rather than the request — so erase-before-publish IS
        # the one-shot guarantee here and has to be proven, not inferred.
        set(MESH_DDS_SERVER_DEADLINE_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_dds_server_deadline_generated")

        sce_mesh_fixture_generations(MESH_DDS_SERVER_DEADLINE_HEADERS
            OUTPUT_DIR "${MESH_DDS_SERVER_DEADLINE_OUTPUT_DIR}"
            MACHINES brake_dds_server_deadline motor_dds_server_deadline
            DEPLOY "${MESH_TEST_DIR}/deploy_dds_server_deadline.yaml"
            LABEL "Mesh dds server deadline")

        add_executable(mesh_dds_server_deadline_test
            mesh/test_mesh_dds_server_deadline.cpp
            ${MESH_DDS_SERVER_DEADLINE_HEADERS}
        )
        target_include_directories(mesh_dds_server_deadline_test
            PRIVATE "${MESH_DDS_SERVER_DEADLINE_OUTPUT_DIR}" "${MESH_TEST_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}"
        )
        target_link_libraries(mesh_dds_server_deadline_test
            PRIVATE sce_mesh_common sce_base sce_mesh_dds_types CycloneDDS-CXX::ddscxx
        )
        target_compile_features(mesh_dds_server_deadline_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_dds_server_deadline_test)
        add_test(NAME mesh_dds_server_deadline_verification COMMAND mesh_dds_server_deadline_test)
        set_tests_properties(mesh_dds_server_deadline_verification PROPERTIES
            TIMEOUT 90
        )

        # ── DDS machine-lifetime subscription (SCE Mesh §13) ──
        # The DDS arm of the machine-lifetime axis, sibling of
        # mesh_tcp_machine_lifetime_subscribe_runtime. What it adds over the
        # custom_tcp arm is the teardown half: on DDS a subscription is a
        # notification reader the router destroys while the participant stays
        # up, so a publish issued after `shutdown()` is still a real publish
        # and whether it arrives is a fact about the reader. A control
        # subscriber that is never shut down keeps the negative attributable.
        set(MESH_DDS_MACHINE_LIFETIME_OUTPUT_DIR
            "${CMAKE_CURRENT_BINARY_DIR}/mesh_dds_machine_lifetime_generated")

        sce_mesh_fixture_generations(MESH_DDS_MACHINE_LIFETIME_HEADERS
            OUTPUT_DIR "${MESH_DDS_MACHINE_LIFETIME_OUTPUT_DIR}"
            MACHINES brake_dds_machine_lifetime_subscribe motor_dds_machine_lifetime_subscribe
            DEPLOY "${MESH_TEST_DIR}/deploy_dds_machine_lifetime_subscribe.yaml"
            LABEL "Mesh dds machine-lifetime")

        add_executable(mesh_dds_machine_lifetime_subscribe_test
            mesh/test_mesh_dds_machine_lifetime_subscribe.cpp
            ${MESH_DDS_MACHINE_LIFETIME_HEADERS}
        )
        target_include_directories(mesh_dds_machine_lifetime_subscribe_test
            PRIVATE "${MESH_DDS_MACHINE_LIFETIME_OUTPUT_DIR}" "${MESH_TEST_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}"
        )
        target_link_libraries(mesh_dds_machine_lifetime_subscribe_test
            PRIVATE sce_mesh_common sce_base sce_mesh_dds_types CycloneDDS-CXX::ddscxx
        )
        target_compile_features(mesh_dds_machine_lifetime_subscribe_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_dds_machine_lifetime_subscribe_test)
        add_test(NAME mesh_dds_machine_lifetime_subscribe_runtime
                 COMMAND mesh_dds_machine_lifetime_subscribe_test)
        set_tests_properties(mesh_dds_machine_lifetime_subscribe_runtime PROPERTIES
            TIMEOUT 90
        )

        # ── DDS bounded pool dispatch (SCE Mesh §14.4) ──
        # The runtime half of the DDS pool arm. The §14.4 compile fixture
        # (deploy_pool.yaml) proves the three carriers render together; this
        # one proves the runtime `<param>` value selects WHICH declared
        # member endpoint a send lands on, and that a value outside the
        # declared set is refused rather than dispatched through an endpoint
        # that was never built.
        #
        # The observers are raw `Dds::Server`s rather than generated routers
        # because a generated router binds one topic and the claim is about
        # telling two apart.
        set(MESH_DDS_POOL_OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/mesh_dds_pool_generated")

        sce_mesh_fixture_generations(MESH_DDS_POOL_HEADERS
            OUTPUT_DIR "${MESH_DDS_POOL_OUTPUT_DIR}" MACHINES pool_sender_dds
            DEPLOY "${MESH_TEST_DIR}/deploy_dds_pool.yaml"
            LABEL "Mesh dds pool")

        add_executable(mesh_dds_pool_test
            mesh/test_mesh_dds_pool.cpp
            ${MESH_DDS_POOL_HEADERS}
        )
        target_include_directories(mesh_dds_pool_test
            PRIVATE "${MESH_DDS_POOL_OUTPUT_DIR}" "${MESH_TEST_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}"
        )
        target_link_libraries(mesh_dds_pool_test
            PRIVATE sce_mesh_common sce_base sce_mesh_dds_types CycloneDDS-CXX::ddscxx
        )
        target_compile_features(mesh_dds_pool_test PRIVATE cxx_std_17)
        apply_sce_test_policies(mesh_dds_pool_test)
        add_test(NAME mesh_dds_pool_runtime COMMAND mesh_dds_pool_test)
        set_tests_properties(mesh_dds_pool_runtime PROPERTIES
            TIMEOUT 90
        )
    endif()
endif()

# ============================================================================
# Note: Code generation handled by sce-codegen (Rust binary from sce-build crate)
# ============================================================================

# ============================================================================
# CTest execution order optimization (fast feedback → comprehensive validation → performance measurement)
# ============================================================================

# The engine's own suites (test family `engine`).
if(SCE_TEST_FAMILY_ENGINE)
# Priority Level 1: Fast unit tests (quick feedback during development, <1s)
add_test(NAME CoreParserTests COMMAND core_parser_tests)
add_test(NAME StatesTests COMMAND states_tests)
add_test(NAME HistoryTests COMMAND history_tests)
add_test(NAME SessionTargetRoutingTests COMMAND session_target_routing_tests)
add_test(NAME SchedulerManualModeTests COMMAND scheduler_manual_mode_tests)
add_test(NAME SchedulerSessionOrderTests COMMAND scheduler_session_order_tests)

# Priority Level 2: Core component tests (basic functionality validation, ~1-5s)
add_test(NAME StateMachineTests COMMAND state_machine_tests)
add_test(NAME JSEngineTests COMMAND js_engine_tests)
add_test(NAME ActionTests COMMAND action_tests)
add_test(NAME SCESCXMLTests COMMAND sce_scxml_tests)
add_test(NAME ReadySCXMLEngineTests COMMAND ready_scxml_engine_tests)
add_test(NAME TimerManagerTests COMMAND timer_manager_tests)
add_test(NAME GameLoopTimerTests COMMAND game_loop_timer_tests)
# ComprehensiveInteractiveTests is registered beside its program, in
# w3c/W3CPrograms.cmake, so the tree without threads registers it too.

# Priority Level 3: Integration and concurrency tests (system-level validation, ~5-15s)
add_test(NAME TXMLConverterTests COMMAND txml_converter_tests)
add_test(NAME ConcurrencyTests COMMAND concurrency_tests)
endif() # SCE_TEST_FAMILY_ENGINE
if(SCE_TEST_FAMILY_INTEGRATION)
add_test(NAME IntegrationTests COMMAND integration_tests)
# WhatAnotherThreadPostsEntersThroughTheInboxTest runs `static_invoke_ending_order`
# on the Interpreter as `sce-codegen lower` writes it (docs/adr/0084, D2 as amended
# at step 10), spawned as static_datamodel_lowered_test spawns it; a WASM build
# skips that case.
set_tests_properties(IntegrationTests PROPERTIES ENVIRONMENT "SCE_CODEGEN_BIN=${SCE_CODEGEN}")
endif() # SCE_TEST_FAMILY_INTEGRATION

# Test family `w3c` (cmake/SCETestFamilies.cmake).
if(SCE_TEST_FAMILY_W3C)
# Priority Level 4: W3C SCXML compliance validation. Each test number's
# program is its own ctest, `w3c_cpp_<number>`, registered in
# w3c/W3CPrograms.cmake under the label `w3c_cpp`, natively and in both
# emscripten trees alike. The tests below hold the runner's own reporting,
# each through the program of the fixture it runs (the AOT machines a program
# holds are its own number's; its Interpreter runs any fixture).

# A run whose BasicHTTP listener cannot bind must say so: the test is an ERROR
# on both engines and the run exits 1. One run reported 380 of 404 tests, all
# passing, and exited 0 while another account held the port, because the
# runner logged the listener's exception and made no report. The wrapper holds
# a kernel-assigned port and points SCE_W3C_HTTP_PORT at it, so it collides
# with nothing else on the host. The fixture it runs is the first the registry
# runs under its `http` harness (W3C_HTTP_TEST_IDS), in the program of its
# test number.
if(Python3_FOUND AND NOT EMSCRIPTEN AND W3C_HTTP_TEST_IDS)
    list(GET W3C_HTTP_TEST_IDS 0 _W3C_UNBINDABLE_LISTENER_FIXTURE)
    string(REGEX MATCH "^[0-9]+" _W3C_UNBINDABLE_LISTENER_NUMBER "${_W3C_UNBINDABLE_LISTENER_FIXTURE}")
    add_test(NAME W3CUnbindableListenerReportsErrors
        COMMAND "${Python3_EXECUTABLE}"
                "${CMAKE_CURRENT_SOURCE_DIR}/w3c/expect_unbindable_listener_errors.py"
                "$<TARGET_FILE:w3c_cpp_test_${_W3C_UNBINDABLE_LISTENER_NUMBER}>"
                "${_W3C_UNBINDABLE_LISTENER_FIXTURE}"
    )
    set_tests_properties(W3CUnbindableListenerReportsErrors PROPERTIES TIMEOUT 300)
endif()

# Both engines report through the one reporter, under each fixture's full ID:
# a run of a test number on both engines, on AOT alone, on the Interpreter
# alone, and of one variant on AOT alone, each lists in its XML report exactly
# the runs it made. The AOT reports once reached the XML reporter only where
# the CLI handed them over in the run of every test. The fixtures are the
# first test number the registry runs as variants (403 as 403a, 403b, 403c),
# read from W3C_AOT_TESTS, so the variant suffix is in every name checked, and
# the program run is that number's, which holds the AOT machine of each.
set(_W3C_VARIANT_NUMBER "")
foreach(_w3c_id IN LISTS W3C_AOT_TESTS)
    if(_w3c_id MATCHES "^([0-9]+)[a-z]$")
        set(_W3C_VARIANT_NUMBER "${CMAKE_MATCH_1}")
        break()
    endif()
endforeach()
set(_W3C_VARIANT_IDS "")
foreach(_w3c_id IN LISTS W3C_AOT_TESTS)
    if(_W3C_VARIANT_NUMBER AND _w3c_id MATCHES "^${_W3C_VARIANT_NUMBER}[a-z]$")
        list(APPEND _W3C_VARIANT_IDS "${_w3c_id}")
    endif()
endforeach()
if(Python3_FOUND AND NOT EMSCRIPTEN AND _W3C_VARIANT_IDS)
    add_test(NAME W3COneReporterForBothEngines
        COMMAND "${Python3_EXECUTABLE}"
                "${CMAKE_CURRENT_SOURCE_DIR}/w3c/expect_one_reporter_for_both_engines.py"
                "$<TARGET_FILE:w3c_cpp_test_${_W3C_VARIANT_NUMBER}>" "${_W3C_VARIANT_NUMBER}" ${_W3C_VARIANT_IDS}
    )
    set_tests_properties(W3COneReporterForBothEngines PROPERTIES TIMEOUT 300)
endif()

# A manual fixture is judged, a test that was not run is reported as a skip,
# and a repeated run keeps every iteration. Every registered manual fixture,
# run on the Interpreter, must be a PASS its verifier gave (type="manual",
# W3CTestRunner::runManualFixture). A manual fixture with no verifier, which
# the script writes into a resources directory of its own, must be SKIPPED in
# the XML report (<skipped/>, the header's `skipped`), in the console's Total
# row, and not fail the exit status; both were once a PASS. `--repeat 2` must
# list each test once per iteration, named "Test_<id>@<iteration>": the run
# of every fixture once began a new test run per iteration and dropped the
# ones before it. The fixtures are every one the registry runs
# (W3C_AOT_TESTS), the variant number the one found above, and the program the
# variant number's: the repeated run of the variants needs their AOT machines,
# and every other run here is on the Interpreter, which runs any fixture.
if(Python3_FOUND AND NOT EMSCRIPTEN AND _W3C_VARIANT_NUMBER)
    add_test(NAME W3CSkipsAndRepeatsReported
        COMMAND "${Python3_EXECUTABLE}"
                "${CMAKE_CURRENT_SOURCE_DIR}/w3c/expect_skips_and_repeats_reported.py"
                "$<TARGET_FILE:w3c_cpp_test_${_W3C_VARIANT_NUMBER}>" "${CMAKE_SOURCE_DIR}/resources"
                "${_W3C_VARIANT_NUMBER}"
                ${W3C_AOT_TESTS}
    )
    set_tests_properties(W3CSkipsAndRepeatsReported PROPERTIES TIMEOUT 900)
endif()
endif() # SCE_TEST_FAMILY_W3C

# ============================================================================
# CTest execution order control: Set priority using COST property
# CTest executes tests with higher COST values first,
# so assign higher values to main tests than benchmarks (COST=1000) to ensure proper order
# ============================================================================

# Each set on the tests of the family that registers them.
if(SCE_TEST_FAMILY_ENGINE)
# Priority Level 1: COST 5000 (execute first)
set_tests_properties(CoreParserTests PROPERTIES COST 5000)
set_tests_properties(StatesTests PROPERTIES COST 5000)
set_tests_properties(HistoryTests PROPERTIES COST 5000)

# Priority Level 2: COST 4000
set_tests_properties(StateMachineTests PROPERTIES COST 4000)
set_tests_properties(JSEngineTests PROPERTIES COST 4000)
set_tests_properties(ActionTests PROPERTIES COST 4000)
set_tests_properties(SCESCXMLTests PROPERTIES COST 4000)
endif() # SCE_TEST_FAMILY_ENGINE
if(SCE_TEST_FAMILY_W3C)
    set_tests_properties(ComprehensiveInteractiveTests PROPERTIES COST 4000)
endif()

# Priority Level 3: COST 3000
if(SCE_TEST_FAMILY_ENGINE)
    set_tests_properties(TXMLConverterTests PROPERTIES COST 3000)
    set_tests_properties(ConcurrencyTests PROPERTIES COST 3000)
endif()
if(SCE_TEST_FAMILY_INTEGRATION)
    set_tests_properties(IntegrationTests PROPERTIES COST 3000)
endif()

# SSOT byte-equivalence harness — Rust vs C++ `sce:template`
# expansion parity. Skipped on WASM because the harness spawns
# `sce-codegen expand` as a subprocess via popen, which is not
# available in the Emscripten runtime.
if(NOT EMSCRIPTEN AND SCE_TEST_FAMILY_ENGINE)
    add_subdirectory(w3c_template_parity)
endif()

# Parsing unit-test family (PositionMap, expanders, the diagnostic
# wire surface). Runs everywhere except the cross-producer parity
# suite, which spawns `sce-codegen` and guards itself on EMSCRIPTEN.
if(SCE_TEST_FAMILY_ENGINE)
    add_subdirectory(parsing)
endif()

# Priority Level 5: Performance benchmarks (measure performance after functional validation, execute last)
# Benchmark subdirectory must be included AFTER all main tests to ensure proper execution order
# WASM builds: Benchmarks excluded (Native-only performance measurement)
option(BUILD_BENCHMARKS "Build performance benchmarks" ON)
if(BUILD_BENCHMARKS AND NOT EMSCRIPTEN AND SCE_TEST_FAMILY_ENGINE)
    message(STATUS "Building performance benchmarks")
    add_subdirectory(benchmarks)
endif()

# ============================================================================
# Test dependency and priority configuration
# ============================================================================

# Each set on the tests of the family that registers them.
if(SCE_TEST_FAMILY_ENGINE)
# Advanced tests run only after core tests pass
set_tests_properties(ActionTests PROPERTIES DEPENDS "JSEngineTests;StateMachineTests")
set_tests_properties(HistoryTests PROPERTIES DEPENDS "StateMachineTests")
set_tests_properties(StatesTests PROPERTIES DEPENDS "StateMachineTests")
endif() # SCE_TEST_FAMILY_ENGINE

# Integration tests run after core components pass
if(SCE_TEST_FAMILY_INTEGRATION)
    set_tests_properties(IntegrationTests PROPERTIES DEPENDS "JSEngineTests;StateMachineTests;ActionTests")
    set_tests_properties(IntegrationTests PROPERTIES TIMEOUT 180)
endif()

if(SCE_TEST_FAMILY_ENGINE)
set_tests_properties(ConcurrencyTests PROPERTIES DEPENDS "StateMachineTests;StatesTests")

set_tests_properties(TXMLConverterTests PROPERTIES DEPENDS "CoreParserTests")

# Test timeout configuration (in seconds)
set_tests_properties(SCESCXMLTests PROPERTIES TIMEOUT 30)
set_tests_properties(ReadySCXMLEngineTests PROPERTIES TIMEOUT 30)
set_tests_properties(TimerManagerTests PROPERTIES TIMEOUT 60)
set_tests_properties(GameLoopTimerTests PROPERTIES TIMEOUT 30)
set_tests_properties(JSEngineTests CoreParserTests StateMachineTests PROPERTIES TIMEOUT 60)
set_tests_properties(ActionTests HistoryTests StatesTests PROPERTIES TIMEOUT 90)
set_tests_properties(ConcurrencyTests PROPERTIES TIMEOUT 180)
set_tests_properties(TXMLConverterTests PROPERTIES TIMEOUT 120)

# Limit parallel execution (resource-intensive tests)
set_tests_properties(ConcurrencyTests PROPERTIES RUN_SERIAL TRUE)

# Apply SCE policy to all test targets
foreach(test_target ${SCE_TEST_TARGETS})
    if(TARGET ${test_target})
        apply_sce_test_policies(${test_target})
        message(STATUS "✅ Applied SCE policies (cout prohibition) to ${test_target}")
    endif()
endforeach()

message(STATUS "✅ SCE SCXML tests enabled")
message(STATUS "✅ JavaScript Engine tests enabled")
message(STATUS "✅ Core Parser tests enabled")
message(STATUS "✅ Integration tests enabled")
message(STATUS "🚫 std::cout usage prohibited in all test targets")
endif() # SCE_TEST_FAMILY_ENGINE

# integration_tests takes the same policy, after everything its family declared
# on it, as it did when SCE_TEST_TARGETS named it.
if(SCE_TEST_FAMILY_INTEGRATION)
    apply_sce_test_policies(integration_tests)
endif()

# ----------------------------------------------------------------------------
# Install-tree consumer smoke test (opt-in).
#
# Not part of the regular ctest run — it performs an `install` to a scratch
# prefix and then configures/builds four standalone probe projects against
# that prefix via find_package(SCE COMPONENTS base|scripting|runtime), the
# fourth generating a statechart with the installed generator and running
# it. Opt in with `-DSCE_BUILD_INSTALL_CONSUMER_TEST=ON`, then
# `ctest -L install-consumer` runs the end-to-end flow. Keeping it gated
# avoids running the heavy install pipeline on every developer ctest. The
# lane that runs it is `scripts/gate install-consumer` (install-consumer.yml),
# which builds a tree of its own and calls run.sh without ctest.
# ----------------------------------------------------------------------------
option(SCE_BUILD_INSTALL_CONSUMER_TEST
    "Add tests/install_tree_consumer smoke test (ctest label install-consumer)"
    OFF)

if(SCE_BUILD_INSTALL_CONSUMER_TEST)
    add_test(
        NAME install_tree_consumer
        COMMAND
            "${CMAKE_CURRENT_SOURCE_DIR}/install_tree_consumer/run.sh"
            "${CMAKE_SOURCE_DIR}"
            "${CMAKE_BINARY_DIR}"
    )
    set_tests_properties(install_tree_consumer PROPERTIES
        LABELS "install-consumer"
        # Install produces a scratch prefix under $TMPDIR; run.sh cleans up
        # via `trap`, but avoid interleaving with other tests writing to /tmp.
        RUN_SERIAL TRUE
    )
endif()

# ----------------------------------------------------------------------------
# Staleness guard: no test may run against a binary older than its sources.
#
# CTest has no build dependency — `ctest` (and `ninja test`) run whatever
# executables already exist. A tree edited after the last build therefore
# reports the PREVIOUS build's verdict, which reads as a pass. That failure
# mode is silent and directional: it only ever turns red into green.
#
# The fix is a setup fixture that rebuilds, plus a blanket
# FIXTURES_REQUIRED applied to every test registered in this directory.
# Two properties make it hard to bypass:
#
#   * `-R` / `-L` filters do not exclude a required fixture — a fixture is
#     pulled in by dependency, not by name match, so `ctest -R one_test`
#     builds first as well.
#   * when the build fails the dependent tests are reported NOT RUN rather
#     than passed, so a broken tree cannot produce a green summary.
#
# The blanket application is deliberate: enumerating targets by hand would
# make coverage depend on remembering to opt each new test in, which is the
# same class of mistake this guard exists to remove. A no-op rebuild costs
# about a second.
#
# Not covered: running a test executable directly (`./tests/foo_test`)
# bypasses CTest entirely. That is a deliberate scope limit — pinning a
# source digest into every binary is disproportionate, and the direct-run
# case is normally "the target I just built", not the stale-sibling case
# this guard addresses.
add_test(NAME sce_build_is_current
    COMMAND "${CMAKE_COMMAND}" --build "${CMAKE_BINARY_DIR}" --parallel
)
set_tests_properties(sce_build_is_current PROPERTIES
    FIXTURES_SETUP sce_built
    # A cold or heavily-invalidated tree can take a while; the steady state
    # is a no-op ninja.
    TIMEOUT 3000
    # Serial so parallel ctest does not start N concurrent builds.
    RUN_SERIAL TRUE
)

get_property(_sce_registered_tests DIRECTORY PROPERTY TESTS)
list(REMOVE_ITEM _sce_registered_tests sce_build_is_current)
if(_sce_registered_tests)
    # Appended rather than set: a test that requires a fixture of its own, as a
    # check requires the record it reads (cpp_inbox_history_check), keeps it.
    set_property(TEST ${_sce_registered_tests} APPEND PROPERTY
        FIXTURES_REQUIRED sce_built
    )
endif()

# ============================================================================
# C++17 ceiling coverage gate
# ============================================================================
# A compile-only mesh target exists to prove generated code builds at the
# standard the runtime advertises. Adding one without `sce_pin_cxx17` leaves
# it compiling at the global `CMAKE_CXX_STANDARD`, where it proves nothing —
# and does so silently, because the target still builds and its declared
# `cxx_std_17` still reads as a promise. That is how a C++20-only
# `std::string_view::starts_with` reached generated output and stayed there.
#
# Configuration is the right place to fail: the answer is known before a
# compiler runs, and a missing ceiling is a gap in verification rather than
# a broken build.
get_directory_property(_sce_dir_targets BUILDSYSTEM_TARGETS)
foreach(_sce_t IN LISTS _sce_dir_targets)
    if(_sce_t MATCHES "^mesh_.*compile_test$")
        get_target_property(_sce_std ${_sce_t} CXX_STANDARD)
        if(NOT _sce_std STREQUAL "17")
            message(FATAL_ERROR
                "${_sce_t} is a compile-only mesh target but does not pin the "
                "standard (CXX_STANDARD='${_sce_std}'). Call "
                "sce_pin_cxx17(${_sce_t}) after its target_compile_features(); "
                "without it the target compiles at the global standard and "
                "verifies nothing about the C++17 contract it declares.")
        endif()
    endif()
endforeach()

# Every program declared here is a test program and has had
# apply_sce_test_policies, which is where a test program's shape lives: the
# cout prohibition, the warning classes, and under emscripten how it is linked
# to run under Node (NODERAWFS, the thread pool, the heap). Four programs once missed
# it and were linked with none of that; under Node they could not have opened
# one file the configure step names. The browser module, the one program
# here that is not a test, is declared only in the tree without threads, which
# returns at the top of this file.
foreach(_sce_t IN LISTS _sce_dir_targets)
    get_target_property(_sce_type ${_sce_t} TYPE)
    if(NOT _sce_type STREQUAL "EXECUTABLE")
        continue()
    endif()
    get_target_property(_sce_policed ${_sce_t} SCE_TEST_POLICIES_APPLIED)
    if(NOT _sce_policed)
        message(FATAL_ERROR
            "${_sce_t} is a program tests/CMakeLists.txt declares without "
            "apply_sce_test_policies. Add it to SCE_TEST_TARGETS (or call the "
            "function on it).")
    endif()
endforeach()
