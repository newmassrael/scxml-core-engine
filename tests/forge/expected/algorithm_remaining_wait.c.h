// SCE-MAP: algorithm_remaining_wait:12 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */
/* */
/* RFC §synth-5-A: free function with bounded loops, no allocs, no I/O. */
/* RFC §synth-5-J-5 emitter table: `static T <snake>(...)` with `bytes` */
/* lowered to the borrowed `sce_forge_bytes_view_t` (zero-copy). */

#ifndef SCE_C_GENERATED_ALGORITHM_REMAINING_WAIT_H
#define SCE_C_GENERATED_ALGORITHM_REMAINING_WAIT_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/c/forge/algorithm.h"  /* integer operations, SCE_FORGE.md §3.4.1 and §3.4.2 */
static inline uint32_t algorithm_remaining_wait(uint32_t timeout, uint32_t spent) {
    return sce_forge_lattice_max_u32(sce_forge_saturating_sub_u32(timeout, spent), 1);
}

#endif  /* SCE_C_GENERATED_ALGORITHM_REMAINING_WAIT_H */
