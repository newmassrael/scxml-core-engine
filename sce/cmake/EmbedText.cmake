# EmbedText.cmake -- embed a text file as a C++ raw string literal header.
#
# Usage (from CMakeLists.txt):
#   cmake -D TEXT_SRC=path/to/file -D HDR_OUT=path/to/output.h
#         -D VAR_NAME=IDENTIFIER -D DELIMITER=DELIM -P EmbedText.cmake
#
# Generates a header containing:
#   static constexpr const char* IDENTIFIER = R"DELIM(...)DELIM";
#
# A file the C++ runtime compiles in and another engine reads too (the Lua
# preludes sce-rust-lua includes, the SCXML content model sce-build includes)
# stays one file in the tree, the single source of truth, and is carried into
# C++ this one way.

foreach(_arg TEXT_SRC HDR_OUT VAR_NAME DELIMITER)
    if(NOT DEFINED ${_arg} OR "${${_arg}}" STREQUAL "")
        message(FATAL_ERROR "EmbedText.cmake: -D ${_arg}=... is required")
    endif()
endforeach()

file(READ "${TEXT_SRC}" _text)

# A raw string ends at the first )DELIM" in it, so a text holding that
# sequence would end the literal early and compile into something else.
string(FIND "${_text}" ")${DELIMITER}\"" _closes_early)
if(NOT _closes_early EQUAL -1)
    message(FATAL_ERROR "EmbedText.cmake: ${TEXT_SRC} holds )${DELIMITER}\", which would end the raw string; "
                        "choose another DELIMITER")
endif()

get_filename_component(_name "${TEXT_SRC}" NAME)
set(_header "// Auto-generated from ${_name} by EmbedText.cmake. DO NOT EDIT\n")
string(APPEND _header "// Single Source of Truth: the file itself, which another engine reads too\n")
string(APPEND _header "static constexpr const char* ${VAR_NAME} = R\"${DELIMITER}(\n")
string(APPEND _header "${_text}")
string(APPEND _header ")${DELIMITER}\";\n")

file(WRITE "${HDR_OUT}" "${_header}")
