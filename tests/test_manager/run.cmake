# The ctest the_example_of_a_manager_runs_the_programs_of_the_suites, in script mode
# (docs/adr/0247, order step 5; registered by tests/CMakeLists.txt).
#
# Builds the program of sce-test-manager-suite, which has the example of a test manager
# (examples/test_manager) run the programs of a backend's suites, with the cargo the
# build found, in the environment cmake/SCECargoEnv.cmake gives every cargo of this tree,
# and runs it over the programs this build made:
#
#   -DSCE_SOURCE_ROOT=<checkout>     where the workspace's Cargo.toml is
#   -DSCE_CARGO=<cargo>              cmake/SCEBuildLowering.cmake's
#   -DSCE_RUST_RELEASE=<release>     the release rust-toolchain.toml pins; empty for a
#                                    cargo that is no rustup proxy's
#   -DSCE_RUNTIME_SUITE=<program>, -DSCE_BENCH_SUITE=<program>
#                                    the programs of the suites
#   -DSCE_SCRIPTED=<program>         the one with scripted adapters
#
# The program is built into the workspace's own target/, as the lowering staticlib is, so
# a checkout that built it before builds nothing again.

foreach(_required SCE_SOURCE_ROOT SCE_CARGO SCE_RUNTIME_SUITE SCE_BENCH_SUITE SCE_SCRIPTED)
    if(NOT DEFINED ${_required} OR "${${_required}}" STREQUAL "")
        message(FATAL_ERROR "run.cmake: ${_required} was not passed")
    endif()
endforeach()
include("${SCE_SOURCE_ROOT}/cmake/SCECargoEnv.cmake")
sce_cargo_env(_env "${SCE_CARGO}" "${SCE_RUST_RELEASE}")

execute_process(
    COMMAND "${CMAKE_COMMAND}" -E env ${_env} "${SCE_CARGO}" run --quiet -p sce-test-manager-suite --
            "${SCE_RUNTIME_SUITE}" "${SCE_BENCH_SUITE}" "${SCE_SCRIPTED}"
    WORKING_DIRECTORY "${SCE_SOURCE_ROOT}"
    RESULT_VARIABLE _rc
)
if(NOT _rc EQUAL 0)
    message(FATAL_ERROR
        "the example of a test manager was not built, or a program does not do what it asks of one "
        "(${_rc}); cargo's diagnostics or the names of what is not held are above")
endif()
