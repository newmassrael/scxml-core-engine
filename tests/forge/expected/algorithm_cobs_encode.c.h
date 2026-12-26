// SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm") */
/* Runtime: sce_forge_runtime */
/* Do not edit — regenerate from the source SCXML file. */
/* */
/* RFC §synth-5-A: free function with bounded loops, no allocs, no I/O. */
/* RFC §synth-5-J-5 emitter table: `static T <snake>(...)` with `bytes` */
/* lowered to the borrowed `sce_forge_bytes_view_t` (zero-copy). */

#ifndef SCE_C_GENERATED_ALGORITHM_COBS_ENCODE_H
#define SCE_C_GENERATED_ALGORITHM_COBS_ENCODE_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/c/forge/bytes.h"  /* sce_forge_bytes_view_t */
#include "sce/c/forge/algorithm.h"  /* integer operations, SCE_FORGE.md §3.4.1 and §3.4.2 */
typedef struct {
    uint8_t bytes[32];
    size_t len;
} algorithm_cobs_encode_bytes_t;

static inline bool algorithm_cobs_encode(sce_forge_bytes_view_t data, algorithm_cobs_encode_bytes_t *out, sce_forge_algorithm_failure_t *sce_caller_failure_) {
    /* SCE_FORGE.md §3.4.1: each checked operation records a failure here,
     * and the statement around it returns it before the next statement runs. */
    sce_forge_algorithm_failure_t sce_failure_ = { false, SCE_FORGE_ALGORITHM_OVERFLOW };
    uint32_t n = data.len;
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    (*out).len = 0u;
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    uint32_t p = 0;
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    bool done = false;
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    while (true) {
        const bool sce_cond1_ = done == false;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (!sce_cond1_) break;
        uint32_t q = p;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        uint16_t run = 0;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        while (true) {
            const bool sce_cond2_ = q < n && run < 254 && data.data[q] != 0;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            if (!sce_cond2_) break;
            q = q + 1;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            run = run + 1;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
        uint8_t code = run + 1;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        {
            const uint8_t sce_item_ = (uint8_t)(code);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            if ((*out).len < 32u) { (*out).bytes[(*out).len++] = sce_item_; } else { sce_forge_algorithm_fail(sce_caller_failure_, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED); return false; }
        }
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        uint32_t k = p;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        while (true) {
            const bool sce_cond2_ = k < q;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            if (!sce_cond2_) break;
            {
                const uint8_t sce_item_ = (uint8_t)(data.data[k]);
                if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                if ((*out).len < 32u) { (*out).bytes[(*out).len++] = sce_item_; } else { sce_forge_algorithm_fail(sce_caller_failure_, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED); return false; }
            }
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            k = k + 1;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
        {
            const bool sce_cond2_ = q >= n;
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            if (sce_cond2_) {
                done = true;
                if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
            } else {
                {
                    const bool sce_cond4_ = run < 254;
                    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                    if (sce_cond4_) {
                        p = q + 1;
                        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                        {
                            const bool sce_cond6_ = p >= n;
                            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                            if (sce_cond6_) {
                                uint8_t last = 1;
                                if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                                {
                                    const uint8_t sce_item_ = (uint8_t)(last);
                                    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                                    if ((*out).len < 32u) { (*out).bytes[(*out).len++] = sce_item_; } else { sce_forge_algorithm_fail(sce_caller_failure_, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED); return false; }
                                }
                                if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                                done = true;
                                if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                            }
                        }
                    } else {
                        p = q;
                        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
                    }
                }
            }
        }
    }
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    return true;
}

#endif  /* SCE_C_GENERATED_ALGORITHM_COBS_ENCODE_H */
