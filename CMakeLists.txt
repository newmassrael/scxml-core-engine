# 3.20 is the oldest CMake whose add_custom_command(DEPFILE) every generator
# accepts and whose CMP0116 hands Ninja a depfile in the build directory's terms.
# A custom command's DEPFILE names its targets as sce-codegen wrote them,
# absolute, and Ninja compares them with the command's outputs, which it holds
# relative to the build directory; with CMP0116 unset the two never match
# ("expected depfile ... to mention 'x_sm.h', got '/abs/x_sm.h'" under
# `ninja -d explain`) and every build re-runs the command. The generated
# headers' freshness contract (spec 6.2.6) rides on that depfile.
#
# Measured 2026-09-30 with Kitware's release tarballs and this tree: 3.19.8 and
# 3.16.9 stop the configure under Unix Makefiles ("Option DEPFILE not supported
# by Unix Makefiles"), and under Ninja every depfile edge re-runs on every build.
# 3.20.6 and 3.28.3 configure, build, and then have nothing left to do. Below
# 3.18 the zenoh-cpp package cannot load either: its config file defines an
# ALIAS of a non-GLOBAL imported target.
#
# The version below also sets CMP0116 NEW here and in every directory that says
# the same. A function keeps the policy of the scope it was DEFINED in, so the
# modules in cmake/ that a consumer includes under a lower minimum still set it
# for themselves.
cmake_minimum_required(VERSION 3.20)

# Set policy for Boost before project()
if(POLICY CMP0167)
    cmake_policy(SET CMP0167 NEW)
endif()

project(SCXMLCoreEngine VERSION 1.0.0 LANGUAGES C CXX)

# =============================================================================
# SCE's own tree, and whether SCE is the project being built
# =============================================================================
# A project may build SCE as one of its own directories (README.md, "Method 2:
# add_subdirectory"; FetchContent does the same). CMAKE_SOURCE_DIR and
# CMAKE_BINARY_DIR then name THAT project's root, so this file and the
# directories it adds name SCE's tree by SCE_SOURCE_DIR and SCE_BINARY_DIR. A
# module in cmake/ that another project also includes names the tree by its
# own location instead.
#
# SCE_IS_TOP_LEVEL holds whether SCE is the project being built, which is what
# PROJECT_IS_TOP_LEVEL says from CMake 3.21, asked here without it under the
# 3.20 above. What belongs to SCE's own development is done only then: the
# rules for its build directory, the default build type, the compiler cache and
# the linker, the layout of debug information, the build-path maps, the
# sanitizers, warnings as errors, the tests, the examples, the TXML converter
# and the visualizer's deployment. A project that builds SCE as a subproject
# makes those choices for itself, and its own options of those names
# (BUILD_TESTS, BUILD_EXAMPLES, ENABLE_TSAN) are left to it. SCE then declares
# its libraries and sce_add_state_machine(), and compiles its own directories
# with its warnings and at the standard it is written in.
set(SCE_SOURCE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
set(SCE_BINARY_DIR "${CMAKE_CURRENT_BINARY_DIR}")
if(CMAKE_CURRENT_SOURCE_DIR STREQUAL CMAKE_SOURCE_DIR)
    set(SCE_IS_TOP_LEVEL TRUE)
else()
    set(SCE_IS_TOP_LEVEL FALSE)
    message(STATUS "SCE: built as a subproject of ${CMAKE_PROJECT_NAME}; its tests, examples "
                   "and development tools are not declared")
endif()

# =============================================================================
# Build Directory Validation
# =============================================================================

# Prevent in-source builds. These rules are SCE's own build's (SCE_IS_TOP_LEVEL):
# a project that builds SCE as a subproject names and places its build
# directory by its own.
if(SCE_IS_TOP_LEVEL AND SCE_SOURCE_DIR STREQUAL SCE_BINARY_DIR)
    message(FATAL_ERROR 
        "
❌ ERROR: In-source builds are not allowed!
"
        "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
"
        "Please create a separate build directory:
"
        "  mkdir build
"
        "  cd build
"
        "  cmake ..
"
        "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
")
endif()

# Validate build directory name
get_filename_component(BUILD_DIR_NAME "${SCE_BINARY_DIR}" NAME)
if(SCE_IS_TOP_LEVEL AND NOT BUILD_DIR_NAME MATCHES "^(build|build_.*)$")
    message(FATAL_ERROR
        "
❌ ERROR: Please use standard build directory name!
"
        "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
"
        "Current directory: '${BUILD_DIR_NAME}'
"
        "Allowed names: build, build_* (e.g., build_release, build_wasm, build_tsan)
"
        "
"
        "Correct usage:
"
        "  mkdir build              (standard build)
"
        "  mkdir build_release      (release build)
"
        "  mkdir build_wasm         (WASM build)
"
        "  cd build
"
        "  cmake ..
"
        "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
")
endif()

if(SCE_IS_TOP_LEVEL)
    message(STATUS "Building in correct directory: ${BUILD_DIR_NAME}")
endif()

# Set default build type to Debug if not specified. The build type is a cache
# entry of the whole build, so only SCE's own build sets its default.
if(SCE_IS_TOP_LEVEL AND NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE "Debug" CACHE STRING "Choose the type of build (Debug or Release)" FORCE)
endif()

# C++20 standard
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# =============================================================================
# Compiler cache - Cache compilation results
# =============================================================================
# ccache dramatically speeds up rebuilds by caching compilation results
# Benchmark results (full rebuild after clean):
#   - Without ccache: ~120 seconds (clean build)
#   - With ccache:    ~15 seconds (90% faster)
#
# A launcher the configure is handed is kept: CMAKE_<LANG>_COMPILER_LAUNCHER on
# the command line, or the environment variable of that name, which CMake reads
# into the cache when project() enables the language. The CI lanes compile
# through sccache that way (.github/actions/compile-cache), and a variable set
# here would hide it behind a ccache the image happens to carry. A language
# handed none compiles through ccache when it is installed.
#
# SCE's own build only (SCE_IS_TOP_LEVEL): a project that builds SCE as a
# subproject compiles SCE's directories through the launcher it chose.

if(SCE_IS_TOP_LEVEL)
    find_program(CCACHE_PROGRAM ccache)
    foreach(lang C CXX)
        if(CMAKE_${lang}_COMPILER_LAUNCHER)
            message(STATUS "${lang} compiles through ${CMAKE_${lang}_COMPILER_LAUNCHER}")
        elseif(CCACHE_PROGRAM)
            set(CMAKE_${lang}_COMPILER_LAUNCHER "${CCACHE_PROGRAM}")
            message(STATUS "${lang} compiles through ccache for faster rebuilds")
        else()
            message(STATUS "ccache not found for ${lang}, consider installing: sudo apt install ccache")
        endif()
    endforeach()
endif()

# =============================================================================
# Linker Configuration - Use lld for faster linking
# =============================================================================
# lld (LLVM linker) provides 30-50% faster linking compared to GNU ld
# Benchmark results (621MB binary):
#   - GNU ld:  45.89 seconds
#   - lld:     29.58 seconds (35.5% improvement)
#
# This is especially important for the W3C programs: one per test number, each
# linking the engine (tests/w3c/W3CPrograms.cmake)

# Check if lld is available. `-fuse-ld` is the GCC and Clang driver's option, so
# the search is theirs: MSVC links with its own link.exe, which reads the option
# as one it does not know, and the LLVM a Windows machine carries would be found
# here and handed to it.
#
# SCE's own build only (SCE_IS_TOP_LEVEL): a project that builds SCE as a
# subproject links with the linker it chose.
if(SCE_IS_TOP_LEVEL AND NOT MSVC)
    find_program(LLD_LINKER NAMES ld.lld lld)
endif()

if(NOT SCE_IS_TOP_LEVEL)
    # The linker of the project that builds SCE as a subproject.
elseif(MSVC)
    message(STATUS "Linking with the MSVC linker")
elseif(LLD_LINKER)
    # Use lld for all linking
    set(CMAKE_EXE_LINKER_FLAGS "${CMAKE_EXE_LINKER_FLAGS} -fuse-ld=lld")
    set(CMAKE_SHARED_LINKER_FLAGS "${CMAKE_SHARED_LINKER_FLAGS} -fuse-ld=lld")
    set(CMAKE_MODULE_LINKER_FLAGS "${CMAKE_MODULE_LINKER_FLAGS} -fuse-ld=lld")
    message(STATUS "✅ Using lld linker (35% faster than GNU ld)")
else()
    message(STATUS "⚠️  lld not found, using default linker (consider: sudo apt install lld)")
endif()

# =============================================================================
# Debug information layout - split DWARF
# =============================================================================
# Debug info is what this build directory is made of, and the linker copies it
# into every executable that links a translation unit. Measured 2026-08-12 over
# the 134 test executables: 4.20 GB of .debug* sections against 0.16 GB of
# .text. One binary, state_machine_tests, is 106.9 MB of which 100.4 MB is
# debug info that also sits in every other binary linking the same headers.
#
# -gsplit-dwarf leaves .debug_info, .debug_loclists and .debug_str in a .dwo
# file beside the object instead. The .dwo exists once per translation unit,
# so the per-binary duplication is what disappears. Measured on three
# representative targets, same tree, same targets, on a 32-core / 125 GB Linux
# build machine with gcc 13.3 and lld 18:
#
#   executable   106.9 MB -> 72.4 MB   (-32%)
#   build tree      1.2 GB -> 800 MB   (-33%, .dwo files included)
#   relink            98 ms -> 74 ms
#
# The remaining 66 MB per binary is .debug_gnu_pubnames (26.0) +
# .debug_gnu_pubtypes (20.3) + .debug_addr (11.1) + .debug_line (8.5). gcc
# turns those pubname tables on WITH -gsplit-dwarf and -gno-pubnames does not
# decline them (measured: byte-identical output), so no *compile* flag declines
# them. -Wl,--gdb-index consumes them instead, at link time — see the block
# below, which is where the -32% figure stops being the ceiling.
#
# Applied through add_compile_options rather than CMAKE_CXX_FLAGS on purpose:
# flags set before project() are also given to CMake's own compiler test, and
# that is exactly where an earlier --gdb-index attempt died. Here the flag
# reaches real targets only.
#
# Debugging is unaffected as long as the .dwo files stay beside their objects
# in the build tree, which is where the compiler writes them. gdb reads them
# through the skeleton unit; a build tree moved without its .dwo files loses
# variable and type detail, so this is a build-tree setting, not a shipping one.
#
# The layout of SCE's own build tree (SCE_IS_TOP_LEVEL): a project that builds
# SCE as a subproject lays out the debug information of its build itself.
option(SCE_SPLIT_DWARF "Keep DWARF in .dwo files instead of copying it into every binary (SCE's own build)" ON)

if(SCE_IS_TOP_LEVEL AND SCE_SPLIT_DWARF AND CMAKE_BUILD_TYPE MATCHES "Debug|RelWithDebInfo")
    include(CheckCXXCompilerFlag)
    check_cxx_compiler_flag("-gsplit-dwarf" SCE_HAS_SPLIT_DWARF)
    if(SCE_HAS_SPLIT_DWARF)
        add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:-gsplit-dwarf>)
        message(STATUS "✅ Split DWARF enabled (debug info stays in .dwo, ~32% smaller binaries)")
    else()
        message(STATUS "⚠️  -gsplit-dwarf not supported by this compiler; debug info stays in the binaries")
    endif()
endif()

# =============================================================================
# Debug symbol lookup - .gdb_index instead of pubname tables
# =============================================================================
# What split DWARF leaves behind is dominated by two lookup tables gcc emits
# for the debugger's benefit: .debug_gnu_pubnames and .debug_gnu_pubtypes,
# 47.2 MB of the 67.6 MB of debug sections on a representative test binary.
# They are an index, not information — every fact they point at also lives in
# the .dwo files.
#
# --gdb-index has the linker consume both and emit .gdb_index in their place,
# which is the format gdb actually prefers. Measured 2026-08-13 by relinking
# tests/action_tests three times each, same objects, gcc 13.3 + lld 18.1.3:
#
#   executable      74.6 MB -> 38.7 MB   (-48%)
#   link              149 ms -> 122 ms   (-18%: 47 MB of tables cost more to
#                                         write than an 11 MB index)
#   .debug_gnu_pub*  47.2 MB -> 0, replaced by .gdb_index 11.3 MB
#
# Debugging improves rather than degrades: `info line` and `info functions`
# both resolve through the index, and `addr2sce --pc` is unaffected either way
# because it reads .symtab rather than DWARF (its own --help says so).
#
# Guarded on lld because bfd ld rejects the option; the guard is the reason
# this sits inside the LLD_LINKER branch's reach rather than beside the
# compile flags. add_link_options, not CMAKE_EXE_LINKER_FLAGS, for the same
# reason the split-DWARF block gives: CMake's compiler test never sees it.
#
# `scripts/gates/cpp-suite.sh` asserts the emitted binaries actually carry
# .gdb_index and no pubnames. A flag that stops reaching the link is exactly
# the kind of change that leaves every test green.
#
# SCE's own build only (SCE_IS_TOP_LEVEL), as the linker it is an option of.
if(SCE_IS_TOP_LEVEL AND LLD_LINKER AND CMAKE_BUILD_TYPE MATCHES "Debug|RelWithDebInfo")
    add_link_options(-Wl,--gdb-index)
    message(STATUS "✅ .gdb_index enabled (pubname tables consumed at link, ~48% smaller binaries)")
endif()

# =============================================================================
# Build paths kept out of what the build writes
# =============================================================================
# The compiler is given every source by its absolute path, so __FILE__ (which
# SCE::source_location records for every log call,
# sce/include/common/SourceLocation.h), an assert's message and the debug info
# carried the directory this tree was checked out and configured in: two
# builds of one source in two checkouts differed in their bytes, and no cache
# could hand one's objects to the other (reproducible-builds.org, "build
# path"). Each source is named by its path under the source tree instead.
#
# The flags name no path of the checkout where the compiler allows it, for the
# reason bx gives its remote compiles the same ones (bx RFC 0012,
# `reexec::path_flags`, measured by its tools/measure/canonical-paths.sh): the
# flags are part of the compile command, and a command that names the checkout
# makes a compiler cache that keys on it one per checkout path.
#   - GCC resolves a relative prefix where it compiles (`-fcanon-prefix-map`,
#     GCC 13), so the way up from the build tree to the source tree (`..` for
#     `build/`) maps the source tree to `.`: a source is `./sce/src/...`, a file
#     the build generates `./build/...`, the compilation directory `./build`.
#     A Ninja build compiles in the build tree, which is what makes the way up
#     the same for every compile; a build tree outside the source tree has no
#     way up that names no path, and keeps its paths.
#   - Clang maps a prefix as text, and CMake names sources by absolute path, so
#     the source tree is named and mapped to nothing: a source is
#     `sce/src/...`, and a build tree inside the source tree, the compilation
#     directory among it, is `build/...`. The emscripten trees take this, emcc
#     being Clang.
#   - MSVC has no prefix map, and its builds keep the paths.
#
# A debugger is pointed at the source tree for the sources (`directory`). What
# reads a path at run time derives none from __FILE__: the W3C runner finds its
# report script in the tree it runs in (tests/w3c/W3CTestRunner.cpp).
#
# The maps are SCE's own build's (SCE_IS_TOP_LEVEL). A project that builds SCE
# as a subproject places its build tree, and decides what its objects name,
# itself: the way up from its build tree is to its own sources, not to SCE's.
file(RELATIVE_PATH _SCE_WAY_UP "${SCE_BINARY_DIR}" "${SCE_SOURCE_DIR}")
if(_SCE_WAY_UP MATCHES "^\\.\\.(/\\.\\.)*$")
    set(_SCE_BUILD_INSIDE_SOURCE TRUE)
else()
    set(_SCE_BUILD_INSIDE_SOURCE FALSE)
endif()
include(CheckCCompilerFlag)
include(CheckCXXCompilerFlag)
if(NOT SCE_IS_TOP_LEVEL)
    message(STATUS "Build paths: kept (SCE is built as a subproject of ${CMAKE_PROJECT_NAME})")
elseif(CMAKE_C_COMPILER_ID STREQUAL "GNU" AND CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    check_c_compiler_flag("-fcanon-prefix-map" SCE_C_HAS_CANON_PREFIX_MAP)
    check_cxx_compiler_flag("-fcanon-prefix-map" SCE_CXX_HAS_CANON_PREFIX_MAP)
    if(SCE_C_HAS_CANON_PREFIX_MAP AND SCE_CXX_HAS_CANON_PREFIX_MAP
       AND _SCE_BUILD_INSIDE_SOURCE AND CMAKE_GENERATOR MATCHES "Ninja")
        add_compile_options(
            "$<$<COMPILE_LANGUAGE:C,CXX>:-fcanon-prefix-map>"
            "$<$<COMPILE_LANGUAGE:C,CXX>:-ffile-prefix-map=${_SCE_WAY_UP}=.>")
    else()
        message(STATUS "Build paths: kept (GCC without -fcanon-prefix-map, a build tree outside "
                       "the source tree, or a generator that compiles outside the build tree)")
    endif()
elseif(CMAKE_C_COMPILER_ID MATCHES "Clang" AND CMAKE_CXX_COMPILER_ID MATCHES "Clang")
    check_c_compiler_flag("-ffile-prefix-map=/a=/b" SCE_C_HAS_FILE_PREFIX_MAP)
    check_cxx_compiler_flag("-ffile-prefix-map=/a=/b" SCE_CXX_HAS_FILE_PREFIX_MAP)
    if(SCE_C_HAS_FILE_PREFIX_MAP AND SCE_CXX_HAS_FILE_PREFIX_MAP)
        add_compile_options("$<$<COMPILE_LANGUAGE:C,CXX>:-ffile-prefix-map=${SCE_SOURCE_DIR}/=>")
    endif()
endif()

# Sanitizer options for Debug builds.
# ThreadSanitizer is a host-native build: `cmake -DENABLE_TSAN=ON` (see
# scripts/build_tsan.sh). No container is required: TSAN is a compiler
# instrumentation, and every test runs under it, the BasicHTTP ones included.
#
# The sanitizers are SCE's own build's (SCE_IS_TOP_LEVEL). A sanitizer is a
# setting of the whole program: the archives SCE builds, compiled with one,
# would not link into a program of a project that builds SCE as a subproject
# without it, and that project's ENABLE_TSAN, when it has one, is its own.
if(SCE_IS_TOP_LEVEL)
    option(ENABLE_TSAN "Enable ThreadSanitizer instead of AddressSanitizer (Debug only)" OFF)
endif()

if(SCE_IS_TOP_LEVEL AND CMAKE_BUILD_TYPE STREQUAL "Debug")
    if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
        if(ENABLE_TSAN)
            message(STATUS "Enabling ThreadSanitizer for Debug build")
            message(STATUS "  Tip: export TSAN_OPTIONS=ignore_noninstrumented_modules=1 to quiet system-library reports")

            add_compile_options(-fsanitize=thread -fno-omit-frame-pointer)
            add_link_options(-fsanitize=thread)
        elseif(NOT EMSCRIPTEN)
            # ASan disabled for WASM: QuickJS JS_CallInternal exceeds WebAssembly local variable limit
            message(STATUS "Enabling AddressSanitizer for Debug build")
            add_compile_options(-fsanitize=address -fno-omit-frame-pointer)
            add_link_options(-fsanitize=address)
        else()
            message(STATUS "WASM Debug build: ASan disabled (QuickJS compatibility)")
        endif()
    endif()
endif()

# =============================================================================
# WASM Memory Configuration (Single Source of Truth)
# =============================================================================
if(EMSCRIPTEN)
    # Central WASM memory configuration shared by sce/ and tests/
    set(WASM_INITIAL_MEMORY 4160749568 CACHE STRING "WASM initial heap size in bytes (4GB - 128MB)")
    message(STATUS "WASM: INITIAL_MEMORY=${WASM_INITIAL_MEMORY} (${WASM_INITIAL_MEMORY} bytes = 3.875 GB)")

    # C++ exceptions are caught under Emscripten only where the code that
    # catches was COMPILED with catching on: the default compiles every `catch`
    # away and a throw aborts the program. The engine reports a failed
    # expression by throwing and catches it where the specification raises
    # error.execution, so catching is one setting of the whole build, for
    # every C++ object and every link. It was a link option of each test
    # program before, which left the engine's own catches compiled away and
    # turned the first such error into an abort of the W3C run.
    add_compile_options($<$<COMPILE_LANGUAGE:CXX>:-sDISABLE_EXCEPTION_CATCHING=0>)
    add_link_options(-sDISABLE_EXCEPTION_CATCHING=0)

    # Whether this tree has threads, which decides the engine's execution model
    # (sce/include/common/ThreadSupport.h): `-pthread` defines
    # __EMSCRIPTEN_PTHREADS__ and the engine is threaded, as natively; without
    # it the engine is host-driven. It is one setting of the whole tree because
    # it is part of every object's ABI (shared memory and atomics): a program
    # linked without `-pthread` against archives compiled with it mixes two
    # ABIs, which the browser module did while the model was chosen by the
    # target and no thread was ever started.
    #
    #   ON  (build_wasm): the Node programs, every test suite among them.
    #   OFF (build_wasm_web): the browser module, which runs without
    #       cross-origin isolation and so without SharedArrayBuffer.
    option(SCE_WASM_THREADS "Build the emscripten tree with pthreads (the threaded engine)" ON)
    if(SCE_WASM_THREADS)
        add_compile_options(-pthread)
        add_link_options(-pthread)
    endif()
    message(STATUS "WASM: threads ${SCE_WASM_THREADS}")
endif()

# Include GNUInstallDirs for installation paths
include(GNUInstallDirs)

# Include SCE code generation utilities
include(cmake/SCECodegen.cmake)

# =============================================================================
# Optional Event Dispatchers
# =============================================================================
# Platform-specific event dispatcher implementations
# - Qt: Requires Qt5/Qt6 Core module
# - GLib: Requires glib-2.0

include(cmake/dispatchers/qt.cmake)
include(cmake/dispatchers/glib.cmake)

# The COSE operations of the C++ reference host, on libsodium where it is found
# (docs/adr/0107, D7): option SCE_HOST_COSE, target sce_host_cose.
include(cmake/SCEHostCose.cmake)

# The network transport of the C++ reference host's HTTP operation, on libcurl
# where it is found, behind a destination policy (docs/adr/0109, D4): option
# SCE_HOST_HTTP_CURL, target sce_host_http_curl.
include(cmake/SCEHostHttp.cmake)

# Position independent code generation (for shared libraries)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# Disable cpp-httplib zstd support
# Reason: Current project uses only small HTTP messages, compression unnecessary
# Avoids cpp-httplib CMake zstd integration issues
set(HTTPLIB_USE_ZSTD_IF_AVAILABLE OFF CACHE BOOL "Disable zstd compression support" FORCE)

# Look a host's name up with getaddrinfo, on the thread that posts.
# cpp-httplib's default bounds the lookup by the connection timeout, and on
# glibc it does that with getaddrinfo_a, where the release
# third_party/dependencies.json pins has two faults:
#   - The lookup runs on a thread glibc starts for itself, by a call inside
#     libc.so that ThreadSanitizer's pthread_create cannot intercept. The
#     sanitizer holds no state for that thread, so a program built with it dies
#     at the thread's first allocation, with no report (upstream #2631).
#   - A lookup that outlasts the timeout is cancelled and not waited for, so
#     glibc writes its answer into a stack frame that is gone (upstream #2431).
# The cost: a name server that does not answer holds a post for as long as the
# system's resolver waits (resolv.conf's timeout and attempts), past the
# connection timeout. A release that repairs both (0.62.0 is the first) waits
# for the resolver in that case too.
set(HTTPLIB_USE_NON_BLOCKING_GETADDRINFO OFF CACHE BOOL "Look names up with getaddrinfo on the calling thread" FORCE)

# Compilation options. The warnings are SCE's for its own directories wherever it
# is built; treating them as errors is its own build's (SCE_IS_TOP_LEVEL), since
# a compiler SCE was never built with can warn where it did not, and a project
# that builds SCE as a subproject would then stop on SCE's code.
if(MSVC)
    add_compile_options(/W4)
    if(SCE_IS_TOP_LEVEL)
        add_compile_options(/WX)  # /WX: treat warnings as errors
    endif()
    # The sources are UTF-8, which cl reads in the system's code page unless told:
    # a comment's em dash is then a warning (C4819, an error under /WX) on a
    # machine set to another one, and a string literal's bytes change with it.
    # /bigobj: a translation unit of generated machines and a test framework
    # passes the 2^16 sections an object holds by default (C1128).
    add_compile_options(/utf-8 /bigobj)
    # The C library functions every platform has (getenv, fopen, strdup) are
    # deprecated by the Microsoft C runtime in favour of its own *_s forms,
    # which only it has (C4996). The portable names are the ones this tree calls.
    add_compile_definitions(_CRT_SECURE_NO_WARNINGS _CRT_NONSTDC_NO_WARNINGS)
else()
    add_compile_options(-Wall -Wextra -pedantic)
    if(SCE_IS_TOP_LEVEL)
        add_compile_options(-Werror)  # -Werror: treat warnings as errors
    endif()
endif()

# The root the C runtimes' headers are installed under, each runtime in a
# directory of its own below it ("Installation Configuration" below). The
# targets of the C runtimes' directories name it on their install interfaces,
# and so does sce_core, whose machines read the one engine's rows through the
# C runtime's header (docs/adr/0064, decision 8), so it is set before them all.
set(SCE_C_INCLUDE_INSTALL_DIR "${CMAKE_INSTALL_INCLUDEDIR}/sce-c")

# Modular Architecture - Add subdirectories
add_subdirectory(backends/cpp/forge-runtime)  # sce_forge_runtime: headers generated C++ includes
# Every upstream source comes from third_party/dependencies.json through one
# content-addressed store (docs/adr/0176).
include(${CMAKE_CURRENT_SOURCE_DIR}/cmake/SCEThirdParty.cmake)
add_subdirectory(sce)                 # Unified SCE library with integrated parsing

# The reference adapters of the Mesh https binding's port (docs/adr/0107, D2):
# options SCE_MESH_HTTPS_CURL and SCE_MESH_HTTPS_WINHTTP, targets
# sce_mesh_https_curl and sce_mesh_https_winhttp. After `sce`, which declares
# SCE_ENABLE_MESH, and after the warning options above, which they compile with.
include(cmake/SCEMeshHttps.cmake)
add_subdirectory(backends/c/runtime)       # C11 heapless runtime (RFC §5.J.1)
add_subdirectory(backends/c/forge-runtime) # sce_forge_runtime_c: headers generated C11 includes
add_subdirectory(backends/c/sim)           # C11 simulation host (docs/adr/0178)

# Tools - TXML conversion (code generation is handled by sce-codegen Rust binary)
# TXML converter (Native builds only - requires filesystem operations). It
# converts the W3C suite's TXML documents, which is SCE's own development, so
# only SCE's own build declares it.
if(SCE_IS_TOP_LEVEL AND NOT EMSCRIPTEN)
    add_subdirectory(tools/txml_converter)  # TXML to SCXML converter tool
endif()

# Test build option (enabled by default). SCE's tests are its own build's: a
# project that builds SCE as a subproject gets none of them, and its own
# BUILD_TESTS is left to it.
if(SCE_IS_TOP_LEVEL)
    option(BUILD_TESTS "Build the tests" ON)
endif()
if(SCE_IS_TOP_LEVEL AND BUILD_TESTS)
    enable_testing()

    # §scxml-C-2-3: where the W3C BasicHTTP fixture listener answers.
    #
    # The PATH is read out of `tests/w3c/basic_http_test_endpoint.h` instead of
    # being restated here, because that header is what the compiled runners
    # include. Restating it would make CMake a second author of one fact, and
    # the two would drift the first time either moved.
    #
    # The PORT has no default (the header says why). The one listener this tree
    # starts for its tests, the C11 suite's Node fixture, binds the port
    # SCE_W3C_HTTP_FIXTURE_PORT names, and when it names none (the default) one
    # the kernel assigns, which the fixture writes into a port file its runners
    # are pointed at (backends/c/tests/CMakeLists.txt). No run of this tree
    # needs a fixed port free, so two checkouts, or another account's program on
    # the host, cannot collide with it. The in-process listeners of the C++
    # runners read SCE_W3C_HTTP_PORT from the run's environment, and bind one
    # the kernel assigns without it.
    #
    # SCE_W3C_HTTP_FIXTURE_PORT replaces the cache variable SCE_W3C_HTTP_PORT,
    # which held the header's old default: a tree configured before keeps that
    # value in its cache, and a renamed variable is what keeps the fixed port
    # from surviving there. The old entry is dropped, saying so.
    if(DEFINED CACHE{SCE_W3C_HTTP_PORT})
        message(STATUS
            "SCE_W3C_HTTP_PORT (${SCE_W3C_HTTP_PORT}) is no longer a cache variable: "
            "the C11 fixture listener takes a kernel-assigned port unless "
            "-DSCE_W3C_HTTP_FIXTURE_PORT=N names one. Dropping the old entry.")
        unset(SCE_W3C_HTTP_PORT CACHE)
    endif()
    set(SCE_W3C_HTTP_ENDPOINT_HEADER
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/w3c/basic_http_test_endpoint.h")
    file(STRINGS "${SCE_W3C_HTTP_ENDPOINT_HEADER}" _sce_w3c_http_path_line
        REGEX "^#define[ \t]+SCE_W3C_HTTP_TEST_PATH[ \t]")
    string(REGEX MATCH "\"[^\"]+\"" _sce_w3c_http_default_path "${_sce_w3c_http_path_line}")
    string(REPLACE "\"" "" _sce_w3c_http_default_path "${_sce_w3c_http_default_path}")
    if(NOT _sce_w3c_http_default_path)
        message(FATAL_ERROR
            "${SCE_W3C_HTTP_ENDPOINT_HEADER} no longer declares "
            "SCE_W3C_HTTP_TEST_PATH. That header owns the BasicHTTP fixture "
            "endpoint for every channel; configuring on a guessed path would "
            "bind one address and publish another.")
    endif()
    set(SCE_W3C_HTTP_FIXTURE_PORT "" CACHE STRING
        "TCP port the C11 suite's W3C BasicHTTP fixture listener binds. Empty \
(the default) takes one the kernel assigns and hands it to the runners through \
a port file, so no run needs a fixed port free.")
    if(NOT SCE_W3C_HTTP_FIXTURE_PORT STREQUAL ""
       AND NOT SCE_W3C_HTTP_FIXTURE_PORT MATCHES "^[1-9][0-9]*$")
        message(FATAL_ERROR
            "SCE_W3C_HTTP_FIXTURE_PORT=\"${SCE_W3C_HTTP_FIXTURE_PORT}\" is not a TCP "
            "port; leave it empty for one the kernel assigns.")
    endif()
    set(SCE_W3C_HTTP_PATH "${_sce_w3c_http_default_path}" CACHE STRING
        "Path the W3C BasicHTTP fixture listener answers on. Read from \
tests/w3c/basic_http_test_endpoint.h; the documents address it through the \
published location, so this rarely needs overriding.")

    # Which families of tests the directories below register: every one,
    # unless SCE_TEST_FAMILIES names some (cmake/SCETestFamilies.cmake).
    include(cmake/SCETestFamilies.cmake)

    add_subdirectory(tests)
    # RFC §5.J.1 — C11 backend conformance harness, sibling of the
    # C++ tests/ tree. Lives at the repo root next to backends/c/runtime
    # so the C-only translation units stay isolated from C++ link.
    #
    # Not declared under Emscripten. What this project ships as WebAssembly is
    # the C++ engine (the visualizer), and the emscripten tree builds and runs
    # that engine's suites under Node (`cpp-suite-wasm`). The C11 harness holds
    # the generated C a host or a microcontroller compiles; no product of it is
    # WebAssembly, so a build of it with emcc would check a target nothing
    # ships. Every target the emscripten tree declares is built and run by a
    # gate, so a target with no WebAssembly purpose is not declared there.
    # Test family `c11`.
    if(NOT EMSCRIPTEN AND SCE_TEST_FAMILY_C11)
        add_subdirectory(backends/c/tests)
    endif()
endif()

# Example build option (enabled by default)
#
# Not declared under Emscripten: each example is a native program that embeds
# the engine in a host process (its own threads, timers and terminal), which is
# what it demonstrates. The emscripten tree declares only what a gate builds
# and runs there (see backends/c/tests above).
#
# SCE's own build's too, as its tests are: a project that builds SCE as a
# subproject gets none of them, and its own BUILD_EXAMPLES is left to it.
if(SCE_IS_TOP_LEVEL)
    option(BUILD_EXAMPLES "Build the examples" ON)
endif()
if(SCE_IS_TOP_LEVEL AND BUILD_EXAMPLES AND NOT EMSCRIPTEN)
    add_subdirectory(examples/cmake_function)
    add_subdirectory(examples/traffic_light)
    add_subdirectory(examples/smart_light)
    add_subdirectory(examples/timer)
    add_subdirectory(examples/async_dispatcher)
    add_subdirectory(examples/traffic_light_auto)
    add_subdirectory(examples/ai_loop)
    add_subdirectory(examples/model_harness)
endif()

# Python bindings option (disabled by default, excluded from WASM builds)
option(BUILD_PYTHON_BINDINGS "Build Python bindings via pybind11" OFF)
if(BUILD_PYTHON_BINDINGS AND NOT EMSCRIPTEN)
    find_package(Python3 REQUIRED COMPONENTS Interpreter Development)
    add_subdirectory(backends/python/bindings)
endif()

# =============================================================================
# Thread Safety Option
# =============================================================================
# Enable thread-safe event queues for cross-thread event submission
# - When enabled: Adds mutex protection to EventQueueManager operations
# - When disabled: Zero overhead (default for single-threaded usage)
# - Zero Duplication: Single implementation in EventQueueManager applies to all engines
option(SCE_THREAD_SAFE "Enable thread-safe event queues" OFF)

if(SCE_THREAD_SAFE)
    message(STATUS "SCE: Thread-safe event queues enabled")
    target_compile_definitions(sce_base PUBLIC SCE_THREAD_SAFE)
else()
    message(STATUS "SCE: Thread-safe event queues disabled (zero overhead)")
endif()

# =============================================================================
# Local Visualizer Deployment
# =============================================================================
# Deploy visualizer to project root matching GitHub Pages structure
# Automatic deployment: Runs during build if web/visualizer/ doesn't exist
# Manual deployment: cmake --build build --target deploy-visualizer-local
#
# SCE's own build only (SCE_IS_TOP_LEVEL): the deployment writes into SCE's
# source tree, and the visualizer it deploys is a target of SCE's tests.

if(SCE_IS_TOP_LEVEL)
    # Automatic deployment strategy:
    # EMSCRIPTEN builds always deploy WASM files after visualizer target builds
    if(NOT EXISTS "${SCE_SOURCE_DIR}/web/visualizer")
        if(EMSCRIPTEN)
            message(STATUS "Visualizer directory not found, will create during EMSCRIPTEN build")
        else()
            message(STATUS "Visualizer deployment skipped: web/visualizer/ source directory not found")
        endif()
    else()
        if(EMSCRIPTEN)
            message(STATUS "WASM files will be automatically deployed to web/visualizer/ after build")
        endif()
    endif()

    # Deployment target: Copy WASM build outputs to web/visualizer/ source directory
    # web/visualizer/ contains both source files (tracked in git) and build outputs (gitignored)
    set(VISUALIZER_DIR "${SCE_SOURCE_DIR}/web/visualizer")
    set(VISUALIZER_WASM_FILE "${VISUALIZER_DIR}/visualizer.wasm")
    set(VISUALIZER_JS_FILE "${VISUALIZER_DIR}/visualizer.js")

    if(EMSCRIPTEN)
        # EMSCRIPTEN: Build WASM and copy directly to web/visualizer/
        # Manual deployment target (always available)
        add_custom_target(deploy-visualizer-local
            COMMAND ${CMAKE_COMMAND} -E copy_if_different
                    ${SCE_BINARY_DIR}/tests/visualizer.wasm
                    ${VISUALIZER_WASM_FILE}
            COMMAND ${CMAKE_COMMAND} -E copy_if_different
                    ${SCE_BINARY_DIR}/tests/visualizer.js
                    ${VISUALIZER_JS_FILE}
            COMMAND ${CMAKE_COMMAND} -E create_symlink
                    visualizer.html
                    ${VISUALIZER_DIR}/index.html
            DEPENDS visualizer
            WORKING_DIRECTORY ${SCE_SOURCE_DIR}
            COMMENT "Deploying WASM files to web/visualizer/"
            VERBATIM
        )
    else()
        # Non-EMSCRIPTEN: WASM files should be pre-built or obtained from CI
        add_custom_target(deploy-visualizer-local
            COMMAND ${CMAKE_COMMAND} -E echo "Non-EMSCRIPTEN build: WASM files should be pre-built or obtained from CI"
            COMMAND ${CMAKE_COMMAND} -E create_symlink
                    visualizer.html
                    ${VISUALIZER_DIR}/index.html
            WORKING_DIRECTORY ${SCE_SOURCE_DIR}
            COMMENT "Visualizer source files in place, WASM pre-built or from CI"
            VERBATIM
        )
    endif()
endif()

# =============================================================================
# Installation Configuration
# =============================================================================
# Tier-scoped export sets (ARCHITECTURE.md §4-Tier):
#   SCE_CoreTargets       — sce_core + sce_base        (pure static AOT)
#                           + sce_forge_runtime        (headers generated C++ includes)
#   SCE_ScriptingTargets  — sce_scripting + qjs/lua54  (static hybrid AOT)
#   SCE_RuntimeTargets    — sce_runtime                (full interpreter)
#   SCE_ForgeRuntimeCTargets — sce_forge_runtime_c     (headers generated C11 includes)
#                           + sce_c_runtime            (the C11 runtime's header tier)
#                           + sce_c_engine             (the one engine of every C11 machine)
#   SCE_SeamRuntimeCTargets  — sce_seam_runtime_c      (the standard seams' C11 headers)
# Each set lands in its own SCE_XxxTargets.cmake. SCEConfig.cmake includes
# them in dependency order; consumers link whichever tier they need, and the
# unused tiers are simply not linked — "you don't pay for what you don't use".
# qjs / lua54 register themselves into SCE_ScriptingTargets from their own
# CMakeLists (sce/CMakeLists.txt and third_party/lua/CMakeLists.txt).

# Define installation directories
set(SCE_INSTALL_CMAKEDIR "${CMAKE_INSTALL_LIBDIR}/cmake/SCE")
set(SCE_INSTALL_CODEGENDIR "${CMAKE_INSTALL_DATADIR}/sce/codegen")

# Install components mirror the 4-tier export sets so `cmake --install
# --component <Tier>` ships exactly the artifacts for that tier:
#   Core        — sce_core + sce_base + sce_forge_runtime + public headers
#                 + SCEConfig entry
#   Scripting   — sce_scripting + qjs + lua54 (+ lua headers)
#   Runtime     — sce_runtime + txml-converter
#   Codegen — SCECodegen/SCEClangFormat + sce-codegen binary + templates
#   ForgeRuntimeC — sce_forge_runtime_c + sce_c_runtime + their headers
#   SeamRuntimeC  — sce_seam_runtime_c + its headers
# Codegen stays separate because it is independent of tier selection —
# any consumer (base/scripting/runtime) that uses sce_add_state_machine()
# relies on the same codegen binary + Jinja2 templates.

# Core tier: sce_core (header-only) + sce_base (pure static AOT utilities)
# + sce_forge_runtime (header-only), which sce_core links INTERFACE and so
# must share its export set: the C++ the generator writes includes
# <sce/forge/algorithm.h>, <sce/forge/optional.h> and <sce/forge/span.h>, and
# a consumer reaches them by linking the tier it already links.
install(TARGETS sce_core sce_base sce_forge_runtime
    EXPORT SCE_CoreTargets
    LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Core
    RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR} COMPONENT Core
    ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Core
    INCLUDES DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
)

# The rows a generated C++ machine's policy holds are the one engine's
# (docs/adr/0064, decision 8): its unit includes <sce/engine/tables.h>, which
# sce_core's install interface finds under the C runtime's root. The engine's
# headers are installed there with the Core component, so a consumer of Core
# alone compiles a machine; ForgeRuntimeC installs the same files with the rest
# of the C runtime's headers.
install(DIRECTORY backends/c/runtime/include/sce/engine
    DESTINATION ${SCE_C_INCLUDE_INSTALL_DIR}/runtime/sce
    COMPONENT Core
    FILES_MATCHING PATTERN "*.h"
)
# The one header the engine's procedures read from beside their directory: the
# C runtime's portability macros, which <sce/engine/procedures.h> includes and
# StaticExecutionEngine.h reads the procedures through (docs/adr/0242, the
# amendment of 2026-12-21). Installed with Core for the same reason.
install(FILES backends/c/runtime/include/sce/portability.h
    DESTINATION ${SCE_C_INCLUDE_INSTALL_DIR}/runtime/sce
    COMPONENT Core
)

# The Forge C++ runtime's headers, all of them and in every configuration:
# generated statechart code names them without the mesh, and the mesh headers
# (EventQueueBridge.h, ShmChannel.h) name its queue. They land under
# include/sce/forge, below the `${CMAKE_INSTALL_INCLUDEDIR}` that
# sce_forge_runtime's install interface exposes.
install(DIRECTORY backends/cpp/forge-runtime/include/sce
    DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
    COMPONENT Core
    FILES_MATCHING PATTERN "*.h"
)

# The C runtimes (docs/adr/0111, the amendments of 2026-12-07): the C forge
# runtime, sce_forge_runtime_c, with the header tier of the C11 runtime its
# headers include, sce_c_runtime; and the C seam runtime, sce_seam_runtime_c,
# the headers of the standard seams, which links the forge runtime its byte
# strings are held in. A C project's generated C11 includes them
# (`sce/c/forge/bytes.h` for a seam of a byte string), and sce_add_forge links
# them for LANGUAGE c11.
#
# The C forge runtime's headers are `sce/c/forge/*.h` and the C++ runtime's
# `sce/forge/*.h`, so a C++ unit that includes generated C11 headers links both
# and reads each header by its own name (docs/adr/0111, order step 4). No C
# header is installed under include/ itself: each runtime is installed under a
# root of its own below ${SCE_C_INCLUDE_INSTALL_DIR} (include/sce-c), the one
# directory its target puts on a consumer's include path, and a C project links
# the target whose headers it includes. The roots mirror the source tree, one
# directory per target, so a target given its headers in the build tree is
# given the same ones from an install.
install(TARGETS sce_c_runtime sce_forge_runtime_c sce_c_engine
    EXPORT SCE_ForgeRuntimeCTargets
    ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT ForgeRuntimeC
)
install(DIRECTORY backends/c/runtime/include/
    DESTINATION ${SCE_C_INCLUDE_INSTALL_DIR}/runtime
    COMPONENT ForgeRuntimeC
    FILES_MATCHING PATTERN "*.h"
)
install(DIRECTORY backends/c/forge-runtime/include/
    DESTINATION ${SCE_C_INCLUDE_INSTALL_DIR}/forge-runtime
    COMPONENT ForgeRuntimeC
    FILES_MATCHING PATTERN "*.h" PATTERN "*.inc"
)
# A standard seam's header is named from its root as `seams/generated/<seam>.h`.
install(TARGETS sce_seam_runtime_c
    EXPORT SCE_SeamRuntimeCTargets
)
install(DIRECTORY backends/c/runtime/seams/generated
    DESTINATION ${SCE_C_INCLUDE_INSTALL_DIR}/seam-runtime/seams
    COMPONENT SeamRuntimeC
    FILES_MATCHING PATTERN "*.h"
)

# Mesh transport (opt-in via SCE_ENABLE_MESH). sce_mesh_common is a
# C++-first static library per mesh_cpp_first_policy; it ships with the
# Core component so `--component Core` on a mesh-enabled build still gets
# everything required to link AOT mesh machines. Its CBOR is the generated
# envelope codec over the header-only forge runtime, compiled into the
# archive, so no CBOR library is installed beside it.
if(SCE_ENABLE_MESH)
    install(TARGETS sce_mesh_common
        EXPORT SCE_CoreTargets
        LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Core
        ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Core
        INCLUDES DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
    )
    # The forge runtime's queue these headers name is installed with the rest
    # of that runtime, above, for every configuration.
    # The https adapters' headers (transports/https) stay out: their targets
    # are not installed (cmake/SCEMeshHttps.cmake), and a header without the
    # archive that defines it would be a declaration nothing links.
    install(DIRECTORY sce/include/mesh
        DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
        COMPONENT Core
        FILES_MATCHING PATTERN "*.h"
        PATTERN "https" EXCLUDE
    )
endif()

# Scripting tier: sce_scripting (qjs/lua54 register themselves here)
if(SCE_HAS_SCRIPTING)
    install(TARGETS sce_scripting
        EXPORT SCE_ScriptingTargets
        LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Scripting
        RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR} COMPONENT Scripting
        ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Scripting
    )
endif()

# Runtime tier: sce_runtime (full interpreter, PUBLIC-links httplib)
install(TARGETS sce_runtime
    EXPORT SCE_RuntimeTargets
    LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Runtime
    RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR} COMPONENT Runtime
    ARCHIVE DESTINATION ${CMAKE_INSTALL_LIBDIR} COMPONENT Runtime
)

# Install txml-converter (Native builds only), where this build declared it
if(TARGET txml-converter)
    install(TARGETS txml-converter
        RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR} COMPONENT Runtime
    )
endif()

# Install headers partitioned by tier. Each subdirectory below is installed
# with the component that owns the code it declares, so a consumer requesting
# `--component Core` does not end up with Runtime-only headers on disk.
#
# Top-level *.h files (types.h, SCXMLTypes.h, GuardUtils.h, SCXMLEngine.h,
# ReadySCXMLEngine.h) stay with Core because lower-tier headers already
# include them (core/EventMetadata.h → SCXMLTypes.h, common/*.h → types.h)
# and shipping them conditionally would break Core-only compilation.

# Core: sce_core (header-only) + sce_base + AOT-side helpers (wrappers,
# dispatchers interface/impls). Mesh headers are gated separately because
# sce_mesh_common only exists when SCE_ENABLE_MESH=ON; shipping the
# headers unconditionally would leave stale mesh/*.h on disk without the
# archive that defines their symbols.
# `test` is the test profile's runtime (docs/SCE_TEST_PROFILE.md §12), header-only:
# a generated test component reaches it, so it ships with the code that does.
foreach(_sce_core_dir core static common backends wrappers dispatchers test)
    install(DIRECTORY sce/include/${_sce_core_dir}
        DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
        COMPONENT Core
        FILES_MATCHING PATTERN "*.h"
    )
endforeach()
install(DIRECTORY sce/include/
    DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
    COMPONENT Core
    FILES_MATCHING
        PATTERN "*.h"
        PATTERN "actions"     EXCLUDE
        PATTERN "backends"    EXCLUDE
        PATTERN "common"      EXCLUDE
        PATTERN "core"        EXCLUDE
        PATTERN "dispatchers" EXCLUDE
        PATTERN "events"      EXCLUDE
        PATTERN "factory"     EXCLUDE
        PATTERN "mesh"        EXCLUDE
        PATTERN "model"       EXCLUDE
        PATTERN "parsing"     EXCLUDE
        PATTERN "runtime"     EXCLUDE
        PATTERN "scripting"   EXCLUDE
        PATTERN "static"      EXCLUDE
        PATTERN "test"        EXCLUDE
        PATTERN "wrappers"    EXCLUDE
)

# Scripting: JSEngine / LuaEngine / ScriptEngineProvider, and the
# EventRaiser registry both engines route a script's raise through. The
# registry's code is compiled into sce_scripting and scripting/JSEngine.h
# includes its interface, so its headers ship with this component even
# though they live under events/.
install(DIRECTORY sce/include/scripting
    DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
    COMPONENT Scripting
    FILES_MATCHING PATTERN "*.h"
)
set(SCE_SCRIPTING_EVENT_HEADERS
    IEventRaiserRegistry.h
    EventRaiserRegistry.h
    EventRaiserService.h
)
foreach(_sce_header IN LISTS SCE_SCRIPTING_EVENT_HEADERS)
    install(FILES sce/include/events/${_sce_header}
        DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}/events
        COMPONENT Scripting
    )
endforeach()

# Runtime: Interpreter/state-machine/parser/events headers, less the
# events/ headers the Scripting component ships.
set(_sce_runtime_header_excludes)
foreach(_sce_header IN LISTS SCE_SCRIPTING_EVENT_HEADERS)
    list(APPEND _sce_runtime_header_excludes PATTERN "${_sce_header}" EXCLUDE)
endforeach()
foreach(_sce_runtime_dir model runtime actions events parsing factory)
    install(DIRECTORY sce/include/${_sce_runtime_dir}
        DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
        COMPONENT Runtime
        FILES_MATCHING PATTERN "*.h"
        ${_sce_runtime_header_excludes}
    )
endforeach()

# Codegen-component assets (cmake utilities + templates) are declared in
# sce/sce_codegen_assets.cmake — the single source of truth shared with
# scripts/package_embed.sh. Adding a file to the Codegen component means
# editing only the SSOT; both install() rules and the embed packager
# pick it up automatically.
include(${CMAKE_CURRENT_SOURCE_DIR}/sce/sce_codegen_assets.cmake)

# License-text distribution is declared in sce/sce_licenses.cmake — the
# single source of truth shared with scripts/package_embed.sh. AGPL-3.0
# section 4 (SCE itself) and MIT section 1 (every third-party dep with a
# standalone LICENSE file) both require the licence text to ride along
# with the distribution; a flat hardcoded list in either consumer
# drifts the moment a new third-party dep lands. Each file is shipped
# with the tier component that links the code it covers, so
# `--component Core` does not pull Runtime-only licence files.
include(${CMAKE_CURRENT_SOURCE_DIR}/sce/sce_licenses.cmake)

# SCE-self covenant (always Core — SCE itself is the Core baseline).
install(FILES ${SCE_LICENSE_FILES_SCE}
    DESTINATION ${CMAKE_INSTALL_DOCDIR}
    COMPONENT Core
)
# Each third-party dependency's licence files, from the tree the build read,
# under third_party/<dep>/ (sce/sce_licenses.cmake names the deps per tier).
function(_sce_install_third_party_licenses component)
    foreach(_dep IN LISTS ARGN)
        sce_third_party_licenses("${_dep}" _files)
        install(FILES ${_files}
            DESTINATION "${CMAKE_INSTALL_DOCDIR}/third_party/${_dep}"
            COMPONENT ${component}
        )
    endforeach()
endfunction()
_sce_install_third_party_licenses(Core ${SCE_LICENSE_DEPS_THIRD_PARTY_CORE})
if(SCE_USE_SPDLOG)
    _sce_install_third_party_licenses(Core ${SCE_LICENSE_DEPS_THIRD_PARTY_SPDLOG})
endif()
if(SCE_HAS_SCRIPTING)
    _sce_install_third_party_licenses(Scripting ${SCE_LICENSE_DEPS_THIRD_PARTY_SCRIPTING})
endif()
if(SCE_ENABLE_HTTP AND NOT EMSCRIPTEN)
    _sce_install_third_party_licenses(Runtime ${SCE_LICENSE_DEPS_THIRD_PARTY_RUNTIME})
endif()

# Install Jinja2 templates (used by sce-codegen at runtime via SCE_TEMPLATE_DIR)
install(DIRECTORY ${SCE_CODEGEN_TEMPLATE_DIR}
    DESTINATION ${SCE_INSTALL_CODEGENDIR}
    COMPONENT Codegen
    FILES_MATCHING PATTERN "${SCE_CODEGEN_TEMPLATE_PATTERN}"
)

# Install clang-format style file alongside templates so SCEClangFormat.cmake
# can locate it in system-install layout via auto-detection.
install(FILES ${SCE_CODEGEN_STYLE_FILE}
    DESTINATION ${SCE_INSTALL_CODEGENDIR}
    COMPONENT Codegen
)

# Install the sce-codegen binary this build used.
#
# `SCE_CODEGEN` is already resolved — `cmake/SCECodegen.cmake` runs the
# ecosystem locator near the top of this file, and that locator has both
# checked the binary against its own sources and put the profiles in the
# order that keeps a stale one from outranking a fresh one.
#
# A second `find_program` used to stand here with the profiles reversed,
# which meant `cmake --install` could ship a release binary this build
# never used while the build itself ran on debug. Nothing reported the
# difference: both steps succeeded, and the installed generator was simply
# not the one anything had verified.
install(PROGRAMS "${SCE_CODEGEN}"
    DESTINATION ${CMAKE_INSTALL_BINDIR}
    COMPONENT Codegen
)

# =============================================================================
# Package Configuration for find_package(SCE)
# =============================================================================
# Two consumer paths are supported:
#   1. Install-tree:  cmake --install ...; find_package(SCE)
#   2. Build-tree:    find_package(SCE PATHS /path/to/sce/build NO_DEFAULT_PATH)
# Both generate their own SCEConfig.cmake with correctly resolved paths.
include(CMakePackageConfigHelpers)

# Version file (shared by both trees)
write_basic_package_version_file(
    "${CMAKE_CURRENT_BINARY_DIR}/SCEConfigVersion.cmake"
    VERSION ${PROJECT_VERSION}
    COMPATIBILITY SameMajorVersion
)

# httplib transitive-dep detection (used by both trees of SCEConfig.cmake).
# sce_runtime publicly links httplib::httplib when SCE_ENABLE_HTTP is on
# (sce/CMakeLists.txt:501). export() is strict about unresolved deps, so when
# we emit httplibTargets below we must also replay httplib's
# find_dependency(OpenSSL/ZLIB/Brotli/zstd) chain in SCEConfig — cpp-httplib's
# own build-tree httplibConfig.cmake is unusable here because it computes
# PACKAGE_PREFIX_DIR incorrectly for the uninstalled layout. We detect which
# transitive deps are actually in play by scanning the target's link interface
# for marker namespaces, and pass the flags to SCEConfig.cmake.in via
# @SCE_HTTPLIB_NEEDS_*@ substitution.
set(SCE_HTTPLIB_NEEDS_OPENSSL FALSE)
set(SCE_HTTPLIB_NEEDS_ZLIB    FALSE)
set(SCE_HTTPLIB_NEEDS_BROTLI  FALSE)
set(SCE_HTTPLIB_NEEDS_ZSTD    FALSE)
if(SCE_ENABLE_HTTP AND NOT EMSCRIPTEN AND TARGET httplib)
    # Detect by matching the enabled generator-expression form
    # $<$<BOOL:TRUE>:<namespace>::…>. The disabled form has $<BOOL:> (empty),
    # which we must NOT pick up — hence the literal "TRUE>:" prefix.
    get_target_property(_sce_httplib_iface httplib INTERFACE_LINK_LIBRARIES)
    if(_sce_httplib_iface MATCHES "BOOL:TRUE>:OpenSSL::")
        set(SCE_HTTPLIB_NEEDS_OPENSSL TRUE)
    endif()
    if(_sce_httplib_iface MATCHES "BOOL:TRUE>:ZLIB::")
        set(SCE_HTTPLIB_NEEDS_ZLIB TRUE)
    endif()
    if(_sce_httplib_iface MATCHES "BOOL:TRUE>:Brotli::")
        set(SCE_HTTPLIB_NEEDS_BROTLI TRUE)
    endif()
    if(_sce_httplib_iface MATCHES "BOOL:TRUE>:zstd::")
        set(SCE_HTTPLIB_NEEDS_ZSTD TRUE)
    endif()
    unset(_sce_httplib_iface)
endif()

# ---------------------------------------------------------------------------
# Build-tree package config (consumed directly from ${CMAKE_CURRENT_BINARY_DIR})
# Paths are absolute source-tree paths; build tree is not relocatable.
# ---------------------------------------------------------------------------
set(INCLUDE_INSTALL_DIR  "${CMAKE_CURRENT_SOURCE_DIR}/sce/include")
set(CODEGEN_INSTALL_DIR  "${CMAKE_CURRENT_SOURCE_DIR}/tools/codegen")
# Derived from the resolved binary rather than named, so a build-tree
# consumer is pointed at the generator this build actually used. Named, it
# said `target/release` — a directory nothing in this repository produces
# any more, so `find_package(SCE)` against a build tree handed consumers a
# path that does not exist.
get_filename_component(CODEGEN_BIN_DIR "${SCE_CODEGEN}" DIRECTORY)
if(SCE_ENABLE_HTTP AND NOT EMSCRIPTEN)
    sce_third_party_source_dir(cpp-httplib _sce_httplib_dir)
    set(SCE_HTTPLIB_FIND_MODULES_DIR "${_sce_httplib_dir}/cmake")
    unset(_sce_httplib_dir)
else()
    set(SCE_HTTPLIB_FIND_MODULES_DIR "")
endif()
# The lowering staticlib sce_scripting links (cmake/SCEBuildLowering.cmake): where cargo put it
# in this build; empty when sce_scripting does not link it (no scripting tier).
if(TARGET SCE::Lowering)
    get_target_property(LOWERING_LIB_PATH SCE::Lowering IMPORTED_LOCATION)
else()
    set(LOWERING_LIB_PATH "")
endif()
configure_package_config_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/cmake/SCEConfig.cmake.in"
    "${CMAKE_CURRENT_BINARY_DIR}/SCEConfig.cmake"
    INSTALL_DESTINATION "${CMAKE_CURRENT_BINARY_DIR}"
    PATH_VARS INCLUDE_INSTALL_DIR CODEGEN_INSTALL_DIR CODEGEN_BIN_DIR LOWERING_LIB_PATH
)

# Build-tree target exports (one file per tier, mirrors install(EXPORT) below).
# httplib is a PUBLIC link dep of sce_runtime only, so its build-tree export
# sits alongside SCE_RuntimeTargets and is loaded by SCEConfig only when the
# Runtime tier is present.
export(EXPORT SCE_CoreTargets
    FILE "${CMAKE_CURRENT_BINARY_DIR}/SCE_CoreTargets.cmake"
    NAMESPACE SCE::
)
if(SCE_HAS_SCRIPTING)
    export(EXPORT SCE_ScriptingTargets
        FILE "${CMAKE_CURRENT_BINARY_DIR}/SCE_ScriptingTargets.cmake"
        NAMESPACE SCE::
    )
endif()
export(EXPORT SCE_RuntimeTargets
    FILE "${CMAKE_CURRENT_BINARY_DIR}/SCE_RuntimeTargets.cmake"
    NAMESPACE SCE::
)
export(EXPORT SCE_ForgeRuntimeCTargets
    FILE "${CMAKE_CURRENT_BINARY_DIR}/SCE_ForgeRuntimeCTargets.cmake"
    NAMESPACE SCE::
)
export(EXPORT SCE_SeamRuntimeCTargets
    FILE "${CMAKE_CURRENT_BINARY_DIR}/SCE_SeamRuntimeCTargets.cmake"
    NAMESPACE SCE::
)
if(SCE_ENABLE_HTTP AND NOT EMSCRIPTEN AND TARGET httplib)
    export(EXPORT httplibTargets
        FILE "${CMAKE_CURRENT_BINARY_DIR}/httplibTargets.cmake"
        NAMESPACE httplib::
    )
endif()

# Stage SCECodegen.cmake into the build tree so find_package(SCE PATHS build)
# can include() it from the same directory as SCEConfig.cmake, with every
# module it includes from its own directory beside it: the list the install
# ships (sce/sce_codegen_assets.cmake), so the two cannot name different files.
foreach(_sce_codegen_cmake IN LISTS SCE_CODEGEN_CMAKE_FILES)
    get_filename_component(_sce_codegen_cmake_name "${_sce_codegen_cmake}" NAME)
    configure_file(
        "${CMAKE_CURRENT_SOURCE_DIR}/${_sce_codegen_cmake}"
        "${CMAKE_CURRENT_BINARY_DIR}/${_sce_codegen_cmake_name}"
        COPYONLY
    )
endforeach()

# ---------------------------------------------------------------------------
# Install-tree package config (staged under _install/ to avoid overwriting
# the build-tree SCEConfig.cmake above)
# ---------------------------------------------------------------------------
set(INCLUDE_INSTALL_DIR  "${CMAKE_INSTALL_INCLUDEDIR}")
set(CODEGEN_INSTALL_DIR  "${SCE_INSTALL_CODEGENDIR}")
set(CODEGEN_BIN_DIR      "${CMAKE_INSTALL_BINDIR}")
# Install-tree takes the find_dependency(httplib) branch, which handles
# transitive module paths itself — no build-tree FindBrotli fallback needed.
set(SCE_HTTPLIB_FIND_MODULES_DIR "")
# The lowering staticlib is a build product, not a target install(TARGETS) can export: it is
# installed as a file with the Scripting tier, and the installed config names it as the
# imported target SCE::Lowering that sce_scripting's exported link interface asks for.
if(TARGET SCE::Lowering)
    get_target_property(_sce_lowering_built SCE::Lowering IMPORTED_LOCATION)
    get_filename_component(_sce_lowering_file "${_sce_lowering_built}" NAME)
    set(LOWERING_LIB_PATH "${CMAKE_INSTALL_LIBDIR}/${_sce_lowering_file}")
    install(FILES "${_sce_lowering_built}"
        DESTINATION ${CMAKE_INSTALL_LIBDIR}
        COMPONENT Scripting
    )
else()
    set(LOWERING_LIB_PATH "")
endif()
configure_package_config_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/cmake/SCEConfig.cmake.in"
    "${CMAKE_CURRENT_BINARY_DIR}/_install/SCEConfig.cmake"
    INSTALL_DESTINATION ${SCE_INSTALL_CMAKEDIR}
    PATH_VARS INCLUDE_INSTALL_DIR CODEGEN_INSTALL_DIR CODEGEN_BIN_DIR LOWERING_LIB_PATH
)

install(EXPORT SCE_CoreTargets
    FILE SCE_CoreTargets.cmake
    NAMESPACE SCE::
    DESTINATION ${SCE_INSTALL_CMAKEDIR}
    COMPONENT Core
)
if(SCE_HAS_SCRIPTING)
    install(EXPORT SCE_ScriptingTargets
        FILE SCE_ScriptingTargets.cmake
        NAMESPACE SCE::
        DESTINATION ${SCE_INSTALL_CMAKEDIR}
        COMPONENT Scripting
    )
endif()
install(EXPORT SCE_RuntimeTargets
    FILE SCE_RuntimeTargets.cmake
    NAMESPACE SCE::
    DESTINATION ${SCE_INSTALL_CMAKEDIR}
    COMPONENT Runtime
)
install(EXPORT SCE_ForgeRuntimeCTargets
    FILE SCE_ForgeRuntimeCTargets.cmake
    NAMESPACE SCE::
    DESTINATION ${SCE_INSTALL_CMAKEDIR}
    COMPONENT ForgeRuntimeC
)
install(EXPORT SCE_SeamRuntimeCTargets
    FILE SCE_SeamRuntimeCTargets.cmake
    NAMESPACE SCE::
    DESTINATION ${SCE_INSTALL_CMAKEDIR}
    COMPONENT SeamRuntimeC
)

# SCEConfig.cmake is the entry point for every tier (it parses COMPONENTS and
# decides which target files to include), so it must ship with the Core
# component so `--component Core` alone yields a usable find_package(SCE).
# SCECodegen / SCEClangFormat are tool-independent utilities and ride with
# the Codegen component alongside the sce-codegen binary + templates.
install(FILES
    "${CMAKE_CURRENT_BINARY_DIR}/_install/SCEConfig.cmake"
    "${CMAKE_CURRENT_BINARY_DIR}/SCEConfigVersion.cmake"
    DESTINATION ${SCE_INSTALL_CMAKEDIR}
    COMPONENT Core
)
# SCECodegen.cmake and the modules it includes (SCECodegenPlan.cmake,
# SCEFindCodegen.cmake, SCEClangFormat.cmake) — file list in
# sce/sce_codegen_assets.cmake (SSOT shared with package_embed.sh).
foreach(_sce_codegen_cmake IN LISTS SCE_CODEGEN_CMAKE_FILES)
    install(FILES "${CMAKE_CURRENT_SOURCE_DIR}/${_sce_codegen_cmake}"
        DESTINATION ${SCE_INSTALL_CMAKEDIR}
        COMPONENT Codegen
    )
endforeach()
