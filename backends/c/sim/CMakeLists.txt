# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# backends/c/sim — the C11 lane's simulation host (docs/adr/0178; what it
# computes to the bit is docs/SCE_SIM_HOST.md).
#
#   sce_c_sim                    STATIC. The host: its generator and strategies,
#                                its actors, its clock and the schedule it
#                                writes. Hosted (it formats the schedule with
#                                stdio's snprintf, as the saved state's writer
#                                does) and allocation-free. Its public headers
#                                are `sce/sim.h` and `sce/sim_machine.h`, which
#                                defines the operations of one generated machine
#                                type.
#
#   sce_c_sim_wall_clock_trap    OBJECT. The program's link-time clock
#                                (`_sce_clock_now_ms`), which ends the run going on
#                                as `wall_clock` and stops the process: a program
#                                that links it states `PROVIDES clock` to
#                                `sce_c_link_runtime`, so no other clock is linked.

add_library(sce_c_sim STATIC src/sim.c)
add_library(SCE::c_sim ALIAS sce_c_sim)
target_include_directories(sce_c_sim PUBLIC
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:include>
)
# The header tier: `sce/clock.h` and `sce/saved_json.h`.
target_link_libraries(sce_c_sim PUBLIC sce_c_runtime)
set_target_properties(sce_c_sim PROPERTIES
    C_STANDARD 11
    C_STANDARD_REQUIRED ON
    C_EXTENSIONS OFF
)
if(NOT MSVC)
    target_compile_options(sce_c_sim PRIVATE
        -Wall -Wextra -Werror -Wpedantic
        -Wconversion -Wsign-conversion -Wshadow -Wcast-align
    )
endif()

add_library(sce_c_sim_wall_clock_trap OBJECT src/wall_clock_trap.c)
target_link_libraries(sce_c_sim_wall_clock_trap PUBLIC sce_c_sim)
set_target_properties(sce_c_sim_wall_clock_trap PROPERTIES
    C_STANDARD 11
    C_STANDARD_REQUIRED ON
    C_EXTENSIONS OFF
)
if(NOT MSVC)
    target_compile_options(sce_c_sim_wall_clock_trap PRIVATE
        -Wall -Wextra -Werror -Wpedantic
        -Wconversion -Wsign-conversion -Wshadow -Wcast-align
    )
endif()
