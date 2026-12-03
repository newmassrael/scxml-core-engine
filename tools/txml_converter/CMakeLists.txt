# TXML to SCXML Converter Tool
# Command-line tool for converting W3C SCXML Test Suite TXML files to standard SCXML
#
# Added by the top-level CMakeLists.txt only when SCE is the project being built
# (SCE_IS_TOP_LEVEL): converting the W3C suite is SCE's own development. Its
# sources are named from SCE's tree (SCE_SOURCE_DIR), not from the top of the
# build.

add_executable(txml-converter
    main.cpp
    ${SCE_SOURCE_DIR}/tests/w3c/impl/TXMLConverter.cpp
)

target_include_directories(txml-converter
    PRIVATE
        ${SCE_SOURCE_DIR}
        ${SCE_SOURCE_DIR}/sce/include
)

target_link_libraries(txml-converter
    PRIVATE
        stdc++fs
)
