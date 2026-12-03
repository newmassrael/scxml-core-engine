# The ctest mesh_https_open_instance_cross_language, in script mode
# (docs/adr/0181, step 7; registered by tests/cmake/mesh_https.cmake).
#
# Builds the two programs of sce-rust-mesh the test runs, the server
# https_open_instances and the comparison https_open_instances_cross_language,
# with the cargo the build found, in the environment cmake/SCECargoEnv.cmake
# gives every cargo of this tree, and runs the second, naming it each C++
# instance the build made:
#
#   -DSCE_SOURCE_ROOT=<checkout>     where the workspace's Cargo.toml is
#   -DSCE_CARGO=<cargo>              cmake/SCEBuildLowering.cmake's
#   -DSCE_RUST_RELEASE=<release>     the release rust-toolchain.toml pins
#   -DSCE_OPEN_INSTANCE_BEARER=<program>, _INSTALL=<program>, _KEY=<program>
#                                    each C++ instance (OpenInstance.cpp); one
#                                    the build did not make is not passed
#
# The programs are built into the workspace's own target/, as the lowering
# staticlib is, so a checkout that built them before builds nothing again.

foreach(_required SCE_SOURCE_ROOT SCE_CARGO)
    if(NOT DEFINED ${_required} OR "${${_required}}" STREQUAL "")
        message(FATAL_ERROR "run.cmake: ${_required} was not passed")
    endif()
endforeach()
include("${SCE_SOURCE_ROOT}/cmake/SCECargoEnv.cmake")
sce_cargo_env(_env "${SCE_CARGO}" "${SCE_RUST_RELEASE}")
set(_package -p sce-rust-mesh --features https)

execute_process(
    COMMAND "${CMAKE_COMMAND}" -E env ${_env} "${SCE_CARGO}" build ${_package}
            --example https_open_instances --example https_open_instances_cross_language
    WORKING_DIRECTORY "${SCE_SOURCE_ROOT}"
    RESULT_VARIABLE _rc
)
if(NOT _rc EQUAL 0)
    message(FATAL_ERROR "cargo did not build the programs of the test (${_rc}); its diagnostics are above")
endif()

set(_named "")
foreach(_authenticator bearer install key)
    string(TOUPPER "${_authenticator}" _upper)
    if(DEFINED SCE_OPEN_INSTANCE_${_upper})
        list(APPEND _named --cpp "${_authenticator}=${SCE_OPEN_INSTANCE_${_upper}}")
    endif()
endforeach()
execute_process(
    COMMAND "${CMAKE_COMMAND}" -E env ${_env} "${SCE_CARGO}" run --quiet ${_package}
            --example https_open_instances_cross_language -- ${_named}
    WORKING_DIRECTORY "${SCE_SOURCE_ROOT}"
    RESULT_VARIABLE _rc
)
if(NOT _rc EQUAL 0)
    message(FATAL_ERROR
        "an instance of the open machine, or the server, did not see or was not told what the "
        "test's lists say (${_rc}); the report of each run is above")
endif()
