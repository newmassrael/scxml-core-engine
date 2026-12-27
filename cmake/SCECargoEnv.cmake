# SCECargoEnv.cmake
# The environment every cargo this tree runs is run in: the rustc of the
# release the cargo is of, named by its path, and that release named to a
# rustup proxy. Read by SCEBuildLoweringRun.cmake, which builds the lowering
# staticlib, and by the scripts of the tests that build and run a Rust program
# (tests/mesh/open_instances/run.cmake, tests/test_manager/run.cmake). It
# defines a function and runs nothing, so it is read at a configure and in
# script mode alike.
#
#   sce_cargo_env(<out> <cargo> <release>)
#
# Sets <out> to the `NAME=value` entries `cmake -E env` takes before
# <cargo>. <release> is the release rust-toolchain.toml pins, or empty for a
# cargo that is no rustup proxy's (the pinned nightly's own).
#
# The rustc is named by its path, never the `rustc` a search finds. A wrapper
# (sccache, which a build machine's run sets as RUSTC_WRAPPER) runs the
# compiler from its own server, outside this directory: a rustup proxy run
# there does not read rust-toolchain.toml and takes the account's default
# release, which built into this target/ beside the pinned one until each
# refused the other's crates (E0514, 2026-11-27). The release is named to a
# rustup proxy as well, for a cargo that is one.
function(sce_cargo_env out cargo release)
    set(_env "")
    get_filename_component(_bin "${cargo}" DIRECTORY)
    if(EXISTS "${_bin}/rustc")
        list(APPEND _env "RUSTC=${_bin}/rustc")
    endif()
    if(NOT release STREQUAL "")
        list(APPEND _env "RUSTUP_TOOLCHAIN=${release}")
    endif()
    set(${out} "${_env}" PARENT_SCOPE)
endfunction()
