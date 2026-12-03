# A project that builds SCE as one of its own directories (README.md, "Method 2:
# add_subdirectory"), configured, built and run by run.sh beside it. It is not
# a directory of SCE's own tree: CMAKE_SOURCE_DIR and CMAKE_BINARY_DIR name THIS
# project's root, as they do in every project that vendors SCE, so a path of
# SCE's that is named from them is found here, where it does not exist.
#
# The options run.sh passes are those of a project that reported it could not
# configure SCE this way: no tests, no examples, no HTTP, no script engine, and
# the reference host's COSE operations required.

# 3.20 because sce_add_state_machine() refuses an older CMake (its rules
# carry a DEPFILE; see the top CMakeLists.txt of SCE).
cmake_minimum_required(VERSION 3.20)
project(sce_subproject_consumer CXX)
# The interface standard of SCE (docs/adr/0059): SCE compiles its own
# directories at C++20 and this project's at the standard it names.
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT SCE_SUBPROJECT_SOURCE_DIR)
    message(FATAL_ERROR "run.sh must pass -DSCE_SUBPROJECT_SOURCE_DIR=<the SCE checkout>")
endif()

# EXCLUDE_FROM_ALL, as a project that vendors SCE adds it: what this project
# links is built, and nothing else of SCE's.
add_subdirectory("${SCE_SUBPROJECT_SOURCE_DIR}" "${CMAKE_CURRENT_BINARY_DIR}/sce" EXCLUDE_FROM_ALL)

# What belongs to SCE's own development stays out of a build SCE is a
# subproject of: its development targets, and the options of its own build
# that would decide how this project's program is compiled and linked.
foreach(_sce_development_target IN ITEMS txml-converter deploy-visualizer-local)
    if(TARGET ${_sce_development_target})
        message(FATAL_ERROR
            "SCE declared its development target ${_sce_development_target} in a "
            "project that builds it as a subproject")
    endif()
endforeach()
get_directory_property(_sce_compile_options DIRECTORY "${SCE_SUBPROJECT_SOURCE_DIR}" COMPILE_OPTIONS)
get_directory_property(_sce_link_options DIRECTORY "${SCE_SUBPROJECT_SOURCE_DIR}" LINK_OPTIONS)
foreach(_sce_option IN LISTS _sce_compile_options _sce_link_options)
    if(_sce_option MATCHES "-Werror|/WX|-fsanitize|-gsplit-dwarf|--gdb-index|-ffile-prefix-map|-fcanon-prefix-map")
        message(FATAL_ERROR
            "SCE's directory carries '${_sce_option}', an option of SCE's own build, in a "
            "project that builds it as a subproject")
    endif()
endforeach()

# The COSE operations of the reference host and the Forge C++ runtime, by the
# names SCE gives them for a subproject, a machine generated in this project's
# own directory, and the tier such a machine links (cmake/SCECodegen.cmake).
add_executable(sce_subproject_probe probe.cpp)
sce_add_state_machine(
    TARGET sce_subproject_probe
    SCXML_FILE ${CMAKE_CURRENT_SOURCE_DIR}/subproject_probe.scxml
)
target_link_libraries(sce_subproject_probe PRIVATE SCE::host_cose SCE::sce_forge_runtime sce_base)
