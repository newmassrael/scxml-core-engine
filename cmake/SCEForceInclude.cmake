# SCEForceInclude.cmake
# A C++ header read ahead of every C++ source file of a target, in the spelling
# of the command line that compiles it.
#
#   include(<SCE's tree>/cmake/SCEForceInclude.cmake)
#   sce_force_include(<target> <PRIVATE|PUBLIC|INTERFACE> <header>...)
#
# GCC and Clang take `-include <header>`; MSVC takes `/FI<header>`, and so does
# clang-cl, whose command line is cl's. CMake names that command line, not the
# compiler, with its MSVC variable (true for cl and for clang-cl alike), so the
# spelling follows it: the compiler id alone would hand clang-cl the GCC form.
# Either way the header is found as `#include "<header>"` finds it, so a name
# relative to an include directory of the target is enough.
#
# The GCC form is passed through SHELL: so that `-include` and its argument stay
# two tokens and a second `-include` is not dropped as a repeat of the first,
# which target_compile_options does to an option it has seen. The argument is
# quoted inside it, so a path with a space stays one token.
#
# The header is C++, so it is read ahead of the target's C++ sources alone
# (`$<COMPILE_LANGUAGE:CXX>`): a C source a target compiles beside them, such
# as a host of the C runtime a C++ test links, stays a C translation unit and is
# never handed `<iostream>` to find. CMake evaluates the expression before it
# splits a SHELL: option, so the guarded option is still two tokens.
include_guard(GLOBAL)

function(sce_force_include target scope)
    foreach(_sce_force_included IN LISTS ARGN)
        if(MSVC)
            target_compile_options(${target} ${scope}
                "$<$<COMPILE_LANGUAGE:CXX>:/FI${_sce_force_included}>")
        else()
            target_compile_options(${target} ${scope}
                "$<$<COMPILE_LANGUAGE:CXX>:SHELL:-include \"${_sce_force_included}\">")
        endif()
    endforeach()
endfunction()
