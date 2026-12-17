#!/bin/bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# DOOM WASM with SCE State Machines - Build Script
#
# This script builds DOOM with SCE state machine integration
# using CMake and Emscripten.
#
# Prerequisites:
#   - Emscripten SDK (emsdk) installed and activated
#   - CMake 3.16+
#   - sce-codegen, which the configure generates the state machines with:
#       cargo build --bin sce-codegen --features cli -p sce-build
#
# Arguments are passed to the configure, as `-DSCE_CODEGEN=<path>` names the
# generator to use.
#

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
BUILD_DIR="$SCRIPT_DIR/build"
PROJECT_ROOT="$SCRIPT_DIR/../.."

# How many compile jobs this machine is asked for: the repository's one rule, never every core.
# shellcheck source=../../scripts/lib/sce_build_jobs.sh
source "$PROJECT_ROOT/scripts/lib/sce_build_jobs.sh"

echo "============================================"
echo "  DOOM WASM + SCE State Machines Builder"
echo "============================================"
echo ""

# Check for Emscripten
if ! command -v emcc &> /dev/null; then
    echo "Error: Emscripten (emcc) not found in PATH"
    echo "Please install and activate emsdk first:"
    echo "  source /path/to/emsdk/emsdk_env.sh"
    exit 1
fi

echo "Using Emscripten: $(emcc --version | sed -n 1p)"
echo ""

# Create build directory
mkdir -p "$BUILD_DIR"
cd "$BUILD_DIR"

# Configure with CMake
echo "Configuring with CMake..."
emcmake cmake "$SCRIPT_DIR" \
    -DCMAKE_BUILD_TYPE=Release \
    -DSCE_ROOT="$PROJECT_ROOT" \
    "$@"

# Build
echo "Building..."
emmake make -j"$(sce_build_jobs_value)"

echo ""
echo "============================================"
echo "  Build Complete!"
echo "============================================"
echo ""
echo "Output files:"
echo "  $BUILD_DIR/doom_sce.html"
echo "  $BUILD_DIR/doom_sce.js"
echo "  $BUILD_DIR/doom_sce.wasm"
echo "  $BUILD_DIR/doom_sce.data"
echo "  $BUILD_DIR/index.html"
echo ""
echo "To run locally:"
echo "  cd $PROJECT_ROOT && ./start-server.sh"
echo "  Open http://localhost:8000/visualizer/doom/"
