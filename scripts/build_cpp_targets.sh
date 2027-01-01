#!/usr/bin/env bash
# Build named C++ targets from a tree that holds nothing yet, and run the tests
# a pattern selects. A build host keeps no build directory from one run to the
# next, so the generator, the configure and the build have to be one command.
#
# usage: scripts/build_cpp_targets.sh [-R <ctest-pattern>] <target>...
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

pattern=""
if [[ "${1:-}" == "-R" ]]; then
    pattern="${2:?-R needs a ctest pattern}"
    shift 2
fi
if [[ $# -eq 0 ]]; then
    echo "usage: $0 [-R <ctest-pattern>] <target>..." >&2
    exit 2
fi

cargo build --bin sce-codegen --features cli -p sce-build
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=RelWithDebInfo
cmake --build build --target "$@" -- -k 0
if [[ -n "$pattern" ]]; then
    ctest --test-dir build --output-on-failure -R "$pattern" --fixture-exclude-setup '^sce_built$'
fi
