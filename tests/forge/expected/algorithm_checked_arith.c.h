// SCE-MAP: algorithm_checked_arith:18 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm") */
/* Runtime: sce_forge_runtime */
/* Do not edit — regenerate from the source SCXML file. */
/* */
/* RFC §synth-5-A: free function with bounded loops, no allocs, no I/O. */
/* RFC §synth-5-J-5 emitter table: `static T <snake>(...)` with `bytes` */
/* lowered to the borrowed `sce_forge_bytes_view_t` (zero-copy). */

#ifndef SCE_C_GENERATED_ALGORITHM_CHECKED_ARITH_H
#define SCE_C_GENERATED_ALGORITHM_CHECKED_ARITH_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/c/forge/algorithm.h"  /* integer operations, SCE_FORGE.md §3.4.1 and §3.4.2 */
static inline bool algorithm_checked_arith(int32_t a, int32_t b, uint8_t op, int32_t *sce_out_, sce_forge_algorithm_failure_t *sce_caller_failure_) {
#include "sce/forge/algorithm.h"  /* integer operations, SCE_FORGE.md §3.4.1 and §3.4.2 */
#include "sce/portability.h"  /* SCE_RESTRICT, the place the function writes, docs/adr/0175 D11 */
/* docs/adr/0175, D11: no argument overlaps the place `sce_out_` points to.
 * The function writes that place part by part while it still reads its
 * arguments, so `sce_out_` is restrict (SCE_RESTRICT, sce/portability.h). */
static inline bool algorithm_checked_arith(int32_t a, int32_t b, uint8_t op, int32_t *SCE_RESTRICT sce_out_, sce_forge_algorithm_failure_t *sce_caller_failure_) {
    /* SCE_FORGE.md §3.4.1: each checked operation records a failure here,
     * and the statement around it returns it before the next statement runs. */
    sce_forge_algorithm_failure_t sce_failure_ = { false, SCE_FORGE_ALGORITHM_OVERFLOW };
    int32_t r = 0;
    if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
    {
        const bool sce_cond1_ = op == 0;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_add_i32(&sce_failure_, a, b);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 1;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_sub_i32(&sce_failure_, a, b);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 2;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_mul_i32(&sce_failure_, a, b);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 3;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_div_i32(&sce_failure_, a, b);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 4;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_rem_i32(&sce_failure_, a, b);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 5;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_neg_i32(&sce_failure_, a);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        const bool sce_cond1_ = op == 6;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        if (sce_cond1_) {
            r = sce_forge_checked_sub_u8(&sce_failure_, op, 7);
            if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        }
    }
    {
        int32_t sce_value_ = r;
        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, sce_failure_.error); return false; }
        (*sce_out_) = sce_value_;
        return true;
    }
}

/* docs/adr/0175, D11: the value `algorithm_checked_arith` writes, or the failure recorded
 * in `sce_failure_`, the caller's record, and a zero the caller never reads. */
static inline int32_t algorithm_checked_arith_take(sce_forge_algorithm_failure_t *sce_failure_, int32_t a, int32_t b, uint8_t op) {
    int32_t sce_value_ = (int32_t)0;
    if (!algorithm_checked_arith(a, b, op, &sce_value_, sce_failure_)) {
        return (int32_t)0;
    }
    return sce_value_;
}

#endif  /* SCE_C_GENERATED_ALGORITHM_CHECKED_ARITH_H */
