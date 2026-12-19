# SCEThirdParty.cmake
# Every upstream source an SCE build reads, fetched by its hash into one
# content-addressed store (docs/adr/0176).
#
# The record is third_party/dependencies.json: for each dependency its
# version, the URLs of one archive (tried in order), the archive's SHA-256,
# the directory the archive wraps its tree in, and its licence files. This
# file is the one implementation of fetching it; no reader spells a version,
# URL or hash of its own.
#
# The store (SCE_THIRD_PARTY_STORE, a CMake or environment variable; by
# default $XDG_CACHE_HOME/sce/third-party) holds
#   archives/<sha256>           an archive, kept only once its hash matched
#   src/<name>-<sha256>/        its tree, unpacked once beside its place and
#                               renamed into it, so a tree that is there is
#                               whole and never changes
# and every build tree, worktree and test on a machine shares it.
#
# With SCE_THIRD_PARTY_OFFLINE set (CMake or environment variable), nothing
# is downloaded: an archive the store lacks is an error naming the dependency,
# its version and its hash. A gate runs offline against the store its image
# carries (ADR 0145).
#
# In a configure:
#   include(<SCE's tree>/cmake/SCEThirdParty.cmake)
#   sce_third_party_populate(<name> <out-var>)   the tree's path
#   sce_third_party(<name> [ADD_SUBDIRECTORY <binary-dir> [EXCLUDE_FROM_ALL]])
#       declares <name> to FetchContent with the store's tree as its source,
#       so a project above SCE that declared <name> first keeps its own, and
#       sets <name>_SOURCE_DIR; ADD_SUBDIRECTORY builds it with its own
#       CMakeLists.txt under its authors' warning flags
#       (cmake/SCEVendoredSubdirectory.cmake)
#   sce_third_party_source_dir(<name> <out-var>) the tree a build reads
#   sce_third_party_licenses(<name> <out-var>)   absolute licence file paths
#
# In script mode, for a reader that runs no configure:
#   cmake -DSCE_THIRD_PARTY=<name>|all -P cmake/SCEThirdParty.cmake
# populates the named dependency, or every one, and prints "<name>\t<path>"
# per dependency on standard output; and
#   cmake -DSCE_THIRD_PARTY_VERIFY=<name> -P cmake/SCEThirdParty.cmake
# holds a committed copy to its release.
include_guard(GLOBAL)

# string(JSON) is 3.19's and file(RENAME ... RESULT) 3.21's; a CMake older
# than this file reads would otherwise fail inside it with an unclear error.
if(CMAKE_VERSION VERSION_LESS 3.21)
    message(FATAL_ERROR
        "cmake/SCEThirdParty.cmake needs CMake 3.21 or newer; this is ${CMAKE_VERSION}")
endif()

if(POLICY CMP0168)
    # A declaration with no download step is populated in place, without a
    # sub-build.
    cmake_policy(SET CMP0168 NEW)
endif()

# `if(... IN_LIST ...)` is a condition (CMP0057), recorded with the functions
# below where they are defined: a script run (`-P`) sets no policy, and an
# includer's own `cmake_minimum_required` may be older. An `include()` pushes
# a policy scope of its own, so this does not leak into the includer.
cmake_policy(SET CMP0057 NEW)

get_filename_component(_SCE_TP_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(_SCE_TP_RECORD "${_SCE_TP_ROOT}/third_party/dependencies.json")
if(NOT CMAKE_SCRIPT_MODE_FILE)
    # A changed record (a version bump) configures the build again.
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${_SCE_TP_RECORD}")
endif()

function(_sce_tp_setting name out)
    if(DEFINED ${name} AND NOT "${${name}}" STREQUAL "")
        set(${out} "${${name}}" PARENT_SCOPE)
    elseif(DEFINED ENV{${name}} AND NOT "$ENV{${name}}" STREQUAL "")
        set(${out} "$ENV{${name}}" PARENT_SCOPE)
    else()
        set(${out} "" PARENT_SCOPE)
    endif()
endfunction()

function(_sce_tp_store out)
    _sce_tp_setting(SCE_THIRD_PARTY_STORE store)
    if(store STREQUAL "")
        if(DEFINED ENV{XDG_CACHE_HOME} AND NOT "$ENV{XDG_CACHE_HOME}" STREQUAL "")
            set(store "$ENV{XDG_CACHE_HOME}/sce/third-party")
        elseif(WIN32 AND DEFINED ENV{LOCALAPPDATA})
            set(store "$ENV{LOCALAPPDATA}/sce/third-party")
        elseif(DEFINED ENV{HOME})
            set(store "$ENV{HOME}/.cache/sce/third-party")
        else()
            message(FATAL_ERROR
                "SCE third party: no store; set SCE_THIRD_PARTY_STORE (docs/adr/0176)")
        endif()
    endif()
    file(TO_CMAKE_PATH "${store}" store)
    set(${out} "${store}" PARENT_SCOPE)
endfunction()

# The names the record holds, in its order.
function(sce_third_party_names out)
    file(READ "${_SCE_TP_RECORD}" record)
    string(JSON count LENGTH "${record}" dependencies)
    set(names "")
    math(EXPR last "${count} - 1")
    foreach(i RANGE ${last})
        string(JSON n GET "${record}" dependencies ${i} name)
        list(APPEND names "${n}")
    endforeach()
    set(${out} "${names}" PARENT_SCOPE)
endfunction()

# Sets <prefix>_VERSION, _FORM, _PATH, _URLS, _SHA256, _ROOT, _LICENSES and
# _SCE_FILES.
function(_sce_tp_entry name prefix)
    file(READ "${_SCE_TP_RECORD}" record)
    string(JSON count LENGTH "${record}" dependencies)
    math(EXPR last "${count} - 1")
    foreach(i RANGE ${last})
        string(JSON n GET "${record}" dependencies ${i} name)
        if(n STREQUAL name)
            string(JSON entry GET "${record}" dependencies ${i})
            break()
        endif()
    endforeach()
    if(NOT DEFINED entry)
        message(FATAL_ERROR
            "SCE third party: third_party/dependencies.json names no dependency '${name}'")
    endif()
    foreach(key version form sha256 root)
        string(JSON value GET "${entry}" ${key})
        string(TOUPPER "${key}" k)
        set(${prefix}_${k} "${value}" PARENT_SCOPE)
    endforeach()
    string(JSON path ERROR_VARIABLE no_path GET "${entry}" path)
    if(no_path)
        set(path "")
    endif()
    set(${prefix}_PATH "${path}" PARENT_SCOPE)
    foreach(key urls licenses sce_files)
        set(list "")
        string(JSON n ERROR_VARIABLE absent LENGTH "${entry}" ${key})
        if(absent)
            set(n 0)
        endif()
        if(n GREATER 0)
            math(EXPR last "${n} - 1")
            foreach(i RANGE ${last})
                string(JSON item GET "${entry}" ${key} ${i})
                list(APPEND list "${item}")
            endforeach()
        endif()
        string(TOUPPER "${key}" k)
        set(${prefix}_${k} "${list}" PARENT_SCOPE)
    endforeach()
endfunction()

# The archive of <name> in the store, downloaded unless it is there; its path
# in <out>. Shared by the fetched and the committed forms: a committed copy is
# held to the same archive (docs/adr/0176, D6).
function(sce_third_party_archive name out)
    _sce_tp_entry("${name}" dep)
    _sce_tp_store(store)
    set(archive "${store}/archives/${dep_SHA256}")
    if(EXISTS "${archive}")
        file(SHA256 "${archive}" held)
        if(NOT held STREQUAL dep_SHA256)
            message(FATAL_ERROR
                "SCE third party: ${archive} holds ${held}, not the archive of ${name} "
                "${dep_VERSION} (${dep_SHA256}); the store is damaged, remove that file")
        endif()
        set(${out} "${archive}" PARENT_SCOPE)
        return()
    endif()
    _sce_tp_setting(SCE_THIRD_PARTY_OFFLINE offline)
    if(offline)
        message(FATAL_ERROR
            "SCE third party: the store ${store} holds no archive of ${name} ${dep_VERSION} "
            "(sha256 ${dep_SHA256}), and SCE_THIRD_PARTY_OFFLINE forbids a download. "
            "Populate it with: cmake -DSCE_THIRD_PARTY=${name} -P cmake/SCEThirdParty.cmake")
    endif()
    file(MAKE_DIRECTORY "${store}/archives")
    string(RANDOM LENGTH 12 nonce)
    set(part "${archive}.part-${nonce}")
    set(tried "")
    foreach(url IN LISTS dep_URLS)
        file(DOWNLOAD "${url}" "${part}"
            EXPECTED_HASH SHA256=${dep_SHA256}
            TLS_VERIFY ON
            STATUS status)
        list(GET status 0 code)
        if(code EQUAL 0)
            file(RENAME "${part}" "${archive}")
            set(${out} "${archive}" PARENT_SCOPE)
            return()
        endif()
        list(GET status 1 why)
        string(APPEND tried "\n  ${url}: ${why}")
        file(REMOVE "${part}")
    endforeach()
    message(FATAL_ERROR
        "SCE third party: no URL gave the archive of ${name} ${dep_VERSION} "
        "(sha256 ${dep_SHA256}):${tried}")
endfunction()

# The path of <name>'s tree in <out>: the store's tree for a fetched
# dependency, the committed directory for a committed one.
function(sce_third_party_populate name out)
    _sce_tp_entry("${name}" dep)
    if(dep_FORM STREQUAL "committed")
        set(${out} "${_SCE_TP_ROOT}/${dep_PATH}" PARENT_SCOPE)
        return()
    endif()
    if(NOT dep_FORM STREQUAL "fetched")
        message(FATAL_ERROR
            "SCE third party: ${name} has form '${dep_FORM}'; a form is 'fetched' or 'committed'")
    endif()
    _sce_tp_store(store)
    set(tree "${store}/src/${name}-${dep_SHA256}")
    if(IS_DIRECTORY "${tree}")
        set(${out} "${tree}" PARENT_SCOPE)
        return()
    endif()
    sce_third_party_archive("${name}" archive)
    string(RANDOM LENGTH 12 nonce)
    set(scratch "${store}/src/.unpack-${name}-${nonce}")
    file(REMOVE_RECURSE "${scratch}")
    file(ARCHIVE_EXTRACT INPUT "${archive}" DESTINATION "${scratch}")
    if(NOT IS_DIRECTORY "${scratch}/${dep_ROOT}")
        file(REMOVE_RECURSE "${scratch}")
        message(FATAL_ERROR
            "SCE third party: the archive of ${name} holds no directory '${dep_ROOT}' "
            "(the record's root)")
    endif()
    # Another process may have put the tree in place meanwhile; then its copy
    # stands and this one goes.
    if(NOT IS_DIRECTORY "${tree}")
        file(RENAME "${scratch}/${dep_ROOT}" "${tree}" RESULT renamed)
    endif()
    file(REMOVE_RECURSE "${scratch}")
    if(NOT IS_DIRECTORY "${tree}")
        message(FATAL_ERROR "SCE third party: could not put ${name}'s tree at ${tree}: ${renamed}")
    endif()
    set(${out} "${tree}" PARENT_SCOPE)
endfunction()

# Holds a committed copy to its release (docs/adr/0176, D6): every file under
# the entry's path, less those sce_files names, equals the file at the same
# place under the archive's root. A difference is an error naming each file.
function(sce_third_party_verify name)
    _sce_tp_entry("${name}" dep)
    if(NOT dep_FORM STREQUAL "committed")
        message(FATAL_ERROR "SCE third party: ${name} is not committed; only a committed copy is verified")
    endif()
    sce_third_party_archive("${name}" archive)
    # Unpacked in a temporary directory, not the store: an image's store is
    # read-only to the user a gate runs as.
    if(DEFINED ENV{TMPDIR} AND NOT "$ENV{TMPDIR}" STREQUAL "")
        set(tmp "$ENV{TMPDIR}")
    elseif(WIN32 AND DEFINED ENV{TEMP})
        set(tmp "$ENV{TEMP}")
    else()
        set(tmp "/tmp")
    endif()
    string(RANDOM LENGTH 12 nonce)
    set(scratch "${tmp}/sce-third-party-verify-${name}-${nonce}")
    file(ARCHIVE_EXTRACT INPUT "${archive}" DESTINATION "${scratch}")
    set(release "${scratch}/${dep_ROOT}")
    set(copy "${_SCE_TP_ROOT}/${dep_PATH}")
    file(GLOB_RECURSE files RELATIVE "${copy}" "${copy}/*")
    set(differ "")
    foreach(f IN LISTS files)
        if(f IN_LIST dep_SCE_FILES)
            continue()
        endif()
        if(NOT EXISTS "${release}/${f}")
            string(APPEND differ "\n  ${dep_PATH}/${f}: not in ${dep_ROOT}")
            continue()
        endif()
        file(SHA256 "${copy}/${f}" a)
        file(SHA256 "${release}/${f}" b)
        if(NOT a STREQUAL b)
            string(APPEND differ "\n  ${dep_PATH}/${f}: differs from ${dep_ROOT}/${f}")
        endif()
    endforeach()
    file(REMOVE_RECURSE "${scratch}")
    if(NOT differ STREQUAL "")
        message(FATAL_ERROR
            "SCE third party: the committed copy of ${name} is not its release ${dep_VERSION}:${differ}")
    endif()
endfunction()

# Absolute paths of <name>'s licence files, from the tree its build reads.
function(sce_third_party_licenses name out)
    _sce_tp_entry("${name}" dep)
    sce_third_party_source_dir("${name}" tree)
    set(files "")
    foreach(f IN LISTS dep_LICENSES)
        list(APPEND files "${tree}/${f}")
    endforeach()
    set(${out} "${files}" PARENT_SCOPE)
endfunction()

# The tree <name>'s build reads: what sce_third_party() made available, or
# else the store's.
function(sce_third_party_source_dir name out)
    string(TOLOWER "${name}" lower)
    if(COMMAND FetchContent_GetProperties)
        FetchContent_GetProperties(${name})
    endif()
    if(${lower}_POPULATED)
        set(${out} "${${lower}_SOURCE_DIR}" PARENT_SCOPE)
    else()
        sce_third_party_populate("${name}" tree)
        set(${out} "${tree}" PARENT_SCOPE)
    endif()
endfunction()

if(NOT CMAKE_SCRIPT_MODE_FILE)
    include(FetchContent)
    include(${CMAKE_CURRENT_LIST_DIR}/SCEVendoredSubdirectory.cmake)
endif()

# Declares <name> to FetchContent with the store's tree as its source and
# makes it available, so <name>_SOURCE_DIR names the tree in the caller's
# scope. A declaration a project above SCE made first stands, and so does a
# dependency provider's answer (CMake's own rules). Nothing of the tree is
# built unless ADD_SUBDIRECTORY <binary-dir> is given: then its own
# CMakeLists.txt is added (EXCLUDE_FROM_ALL passed on) under its authors'
# warning flags
# (sce_add_vendored_subdirectory), unless a project above SCE added it
# already.
macro(sce_third_party name)
    cmake_parse_arguments(_sce_tp "EXCLUDE_FROM_ALL" "ADD_SUBDIRECTORY" "" ${ARGN})
    string(TOLOWER "${name}" _sce_tp_lower)
    FetchContent_GetProperties(${name})
    set(_sce_tp_added_above "${${_sce_tp_lower}_POPULATED}")
    if(NOT _sce_tp_added_above)
        sce_third_party_populate("${name}" _sce_tp_tree)
        # A SOURCE_SUBDIR that holds no CMakeLists.txt: FetchContent makes
        # the tree available and adds nothing of it; the build of it, when
        # asked for, is the wrapper's below.
        FetchContent_Declare(${name} SOURCE_DIR "${_sce_tp_tree}"
            SOURCE_SUBDIR "sce-third-party-not-built")
        FetchContent_MakeAvailable(${name})
        if(_sce_tp_ADD_SUBDIRECTORY)
            if(_sce_tp_EXCLUDE_FROM_ALL)
                sce_add_vendored_subdirectory("${${_sce_tp_lower}_SOURCE_DIR}" "${_sce_tp_ADD_SUBDIRECTORY}" EXCLUDE_FROM_ALL)
            else()
                sce_add_vendored_subdirectory("${${_sce_tp_lower}_SOURCE_DIR}" "${_sce_tp_ADD_SUBDIRECTORY}")
            endif()
        endif()
    endif()
    unset(_sce_tp_added_above)
    unset(_sce_tp_tree)
    unset(_sce_tp_lower)
endmacro()

if(CMAKE_SCRIPT_MODE_FILE STREQUAL CMAKE_CURRENT_LIST_FILE)
    if(DEFINED SCE_THIRD_PARTY_VERIFY)
        sce_third_party_verify("${SCE_THIRD_PARTY_VERIFY}")
        return()
    endif()
    if(NOT DEFINED SCE_THIRD_PARTY OR SCE_THIRD_PARTY STREQUAL "")
        message(FATAL_ERROR
            "usage: cmake -DSCE_THIRD_PARTY=<name>|all -P cmake/SCEThirdParty.cmake")
    endif()
    if(SCE_THIRD_PARTY STREQUAL "all")
        sce_third_party_names(_names)
    else()
        set(_names "${SCE_THIRD_PARTY}")
    endif()
    foreach(_name IN LISTS _names)
        sce_third_party_populate("${_name}" _tree)
        # Filling the store means every archive, a committed copy's too, so
        # an offline verify of that copy finds its release (D5, D6).
        if(SCE_THIRD_PARTY STREQUAL "all")
            sce_third_party_archive("${_name}" _archive)
        endif()
        execute_process(COMMAND "${CMAKE_COMMAND}" -E echo "${_name}\t${_tree}")
    endforeach()
endif()
