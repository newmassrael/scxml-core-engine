# sce_base_sources.cmake — Single Source of Truth for sce_base file list
#
# Included by both sce/CMakeLists.txt (in-tree) and embed CMakeLists.txt (vendored).
# Also read by scripts/package_embed.sh to know which files to copy.
#
# To add a new file: edit ONLY this file. All consumers pick it up automatically.

set(SCE_BASE_SOURCES
    # Common utilities (engine-agnostic)
    src/common/EventDataHelper.cpp
    src/common/GuardUtils.cpp
    src/common/Logger.cpp
    # Which SCE this is, as the records of a runtime name it. The in-tree build
    # gives it the header it reads (the digest block of sce/CMakeLists.txt); a
    # build of the sources elsewhere has none, and it then says `unavailable`.
    src/common/SourceDigest.cpp
    src/common/UniqueIdGenerator.cpp
    src/common/Uuid.cpp
    # RFC 3986 percent-encoding. common/IOProcessorHelper.h and
    # common/SendHelper.h call it inline, and every generated state machine
    # includes them (an _ioprocessors location is built for each session),
    # so it lives in the lowest tier that compiles code: in sce_runtime, an
    # AOT consumer resolved it only by linking the interpreter as well.
    # Depends on nothing but <string>.
    src/common/UrlEncodingHelper.cpp

    # Logger backends
    src/backends/DefaultBackend.cpp

    # Engine-agnostic scripting utilities (work with ScriptResult value types only)
    # IScriptEngine.cpp holds the language seam's contract — the check that an
    # engine handed a language it does not evaluate refuses rather than tries.
    # It names no engine, and it is here rather than inline in the header
    # because that header is included by every generated state machine.
    src/scripting/IScriptEngine.cpp
    src/scripting/ScriptResultUtils.cpp
    src/scripting/XMLDOMWrapper.cpp
    src/scripting/SessionRegistry.cpp

    # Runtime utilities (engine-agnostic)
    src/runtime/TypeRegistry.cpp
    src/runtime/JsonUtils.cpp
    # W3C SCXML B.2 text helpers (normalizeWhitespace, isXMLContent).
    # Pure string manipulation with no engine/runtime dependency;
    # referenced from sce_scripting's LuaEngine.cpp and
    # DataModelInitializer, so it lives in sce_base to keep the
    # dependency direction sce_scripting → sce_base unidirectional.
    src/runtime/DataContentHelpers.cpp
)

# SpdlogBackend is conditional — not in the base list
set(SCE_BASE_SPDLOG_SOURCES
    src/backends/SpdlogBackend.cpp
)

# Header directories required for sce_core + sce_base consumers
# Used by package_embed.sh to know which include/ subdirectories to copy.
set(SCE_BASE_INCLUDE_DIRS
    common
    core
    static
    events
    scripting
    runtime
    backends
    model
    actions
    # The standard engine documents generated for C++, the tree runtime-cpp of
    # tools/codegen/trees: common/ErrorData.h includes the reasons an engine
    # raises `error.*` for.
    generated
    # The saved-state JSON value model (docs/adr/0045) a generated machine
    # writes a record's and an enum's saved form with, and common/RecordCbor.h
    # reads a record signed or sealed by name through (docs/adr/0109, D9).
    saved
)
