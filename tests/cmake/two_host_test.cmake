# SCE Mesh two-host test registration helper.
#
# Sister to two_process_test.cmake — wraps tests/mesh/run_two_host_fixture.sh
# so §9.6 cross-device fixtures whose transport requires a real network
# stack (SOME/IP-SD multicast, Zenoh peer-mesh discovery) can register
# without each test reimplementing the namespace / handshake orchestration.
#
# Nothing is set up before ctest and nothing needs root: the orchestrator
# makes, for each run, a user namespace and in it the two network namespaces
# and the veth pair the parent and the worker run on, and every one of them
# ends with the run. A machine that does not let an unprivileged process make
# a user namespace cannot run the fixture; the orchestrator then exits 77,
# which ctest reports as `Skipped` via the SKIP_RETURN_CODE property below.
# `bash tests/mesh/run_two_host_fixture.sh --probe` says whether this
# machine can, and why not.
#
# Usage:
#   include(${PROJECT_SOURCE_DIR}/tests/cmake/two_host_test.cmake)
#   sce_register_two_host_mesh_test(
#       NAME    my_cross_device_fixture
#       WORKER  my_worker_test_binary
#       PARENT  my_parent_test_binary
#       [TIMEOUT 30])
#
# Parameters:
#   NAME           Test name as registered with ctest.
#   WORKER         Existing CMake target. Worker binary must `init()` its
#                  transport, write "LISTEN_READY\n" to stderr, then loop
#                  pumpScxmlInvokeRequests() until SIGTERM. It runs on the
#                  worker's side, 172.16.10.2.
#   PARENT         Existing CMake target. Parent binary runs to natural
#                  completion (Pass / Fail) — its exit code is the test
#                  result. It runs on the parent's side, 172.16.10.1.
#   TIMEOUT        ctest TIMEOUT override in seconds (default: 60).
function(sce_register_two_host_mesh_test)
    set(options)
    set(oneValueArgs NAME WORKER PARENT TIMEOUT)
    set(multiValueArgs)
    cmake_parse_arguments(THT "${options}" "${oneValueArgs}" "${multiValueArgs}" ${ARGN})

    if(NOT THT_NAME)
        message(FATAL_ERROR "sce_register_two_host_mesh_test: NAME is required")
    endif()
    if(NOT THT_WORKER)
        message(FATAL_ERROR "sce_register_two_host_mesh_test: WORKER target is required")
    endif()
    if(NOT THT_PARENT)
        message(FATAL_ERROR "sce_register_two_host_mesh_test: PARENT target is required")
    endif()

    add_test(
        NAME ${THT_NAME}
        COMMAND bash
                "${CMAKE_CURRENT_SOURCE_DIR}/mesh/run_two_host_fixture.sh"
                $<TARGET_FILE:${THT_WORKER}>
                $<TARGET_FILE:${THT_PARENT}>)

    if(THT_TIMEOUT)
        set_tests_properties(${THT_NAME} PROPERTIES TIMEOUT ${THT_TIMEOUT})
    else()
        set_tests_properties(${THT_NAME} PROPERTIES TIMEOUT 60)
    endif()

    # 77 maps to Skipped in ctest. The orchestrator exits 77 only when this
    # machine cannot make the namespaces, and says why on stderr. A Skipped
    # run is not a pass, and the C++ suite's gate does not read it as one
    # (scripts/gates/cpp-suite.sh).
    set_tests_properties(${THT_NAME} PROPERTIES SKIP_RETURN_CODE 77)
endfunction()
