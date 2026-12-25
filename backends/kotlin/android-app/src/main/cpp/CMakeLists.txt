cmake_minimum_required(VERSION 3.22.1)
project(sce_android_jni C CXX)

set(CMAKE_C_STANDARD 11)
set(CMAKE_CXX_STANDARD 17)

# ---------------------------------------------------------------------------
# Source paths
# ---------------------------------------------------------------------------
# The upstream trees come from third_party/dependencies.json through
# cmake/SCEThirdParty.cmake (docs/adr/0176), located from the repository root
# that build.gradle.kts passes; the JNI bridges are relative to this file.
if(NOT DEFINED SCE_REPO_ROOT)
    message(FATAL_ERROR
        "SCE_REPO_ROOT must be set. Lua's and QuickJS's sources are read "
        "through cmake/SCEThirdParty.cmake, which is located from the "
        "repository root.")
endif()
include(${SCE_REPO_ROOT}/cmake/SCEThirdParty.cmake)
sce_third_party_populate(lua LUA_DIR)
set(LUA_SRC_DIR "${LUA_DIR}/src")
set(LUA_JNI_DIR "${CMAKE_SOURCE_DIR}/../../../../lua/src/main/cpp")
set(QUICKJS_JNI_DIR "${CMAKE_SOURCE_DIR}/../../../../quickjs/src/main/cpp")

# ---------------------------------------------------------------------------
# Lua 5.4 + JNI bridge
# ---------------------------------------------------------------------------
file(GLOB LUA_SOURCES "${LUA_SRC_DIR}/*.c")
list(FILTER LUA_SOURCES EXCLUDE REGEX "lua\\.c$")
list(FILTER LUA_SOURCES EXCLUDE REGEX "luac\\.c$")

add_library(sce_lua_jni SHARED
    ${LUA_SOURCES}
    ${LUA_JNI_DIR}/lua_jni.cpp
)

target_include_directories(sce_lua_jni PRIVATE
    ${LUA_SRC_DIR}
)

# Android (bionic): -lm for math, -llog for __android_log_print
# No -ldl (bionic embeds dlopen), no -lpthread (bionic embeds pthread)
target_link_libraries(sce_lua_jni PRIVATE m log)
target_compile_definitions(sce_lua_jni PRIVATE LUA_USE_LINUX)

set_source_files_properties(${LUA_SOURCES} PROPERTIES
    COMPILE_FLAGS "-w"
)

# ---------------------------------------------------------------------------
# QuickJS + JNI bridge
# ---------------------------------------------------------------------------
# QuickJS's own `qjs` library, as sce/CMakeLists.txt and the desktop JNI build
# (quickjs/src/main/cpp/CMakeLists.txt) take it: the sources, definitions and
# system libraries the QuickJS release names. The core library only: no libc
# module, no CLI tools, nothing installed. It is linked into a shared library,
# so it is compiled position-independent.
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(QJS_BUILD_LIBC OFF CACHE BOOL "" FORCE)
set(QJS_ENABLE_INSTALL OFF CACHE BOOL "" FORCE)
sce_third_party(quickjs)
add_subdirectory(${quickjs_SOURCE_DIR} ${CMAKE_CURRENT_BINARY_DIR}/quickjs EXCLUDE_FROM_ALL)

add_library(sce_quickjs_jni SHARED
    ${QUICKJS_JNI_DIR}/quickjs_jni.cpp
)

# scripting/QuickJSLimits.h, header-only, as the desktop JNI build takes it.
target_include_directories(sce_quickjs_jni PRIVATE
    ${SCE_REPO_ROOT}/sce/include
)
target_link_libraries(sce_quickjs_jni PRIVATE qjs log)
