// SCE-MAP: filter_low_pass:1 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="filter") */
/* Runtime: sce_forge_runtime */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_FILTER_LOW_PASS_H
#define SCE_C_GENERATED_FILTER_LOW_PASS_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

/* First-order exponential low-pass: y[n] = alpha * x[n] + (1 - alpha) * y[n-1].
 * On the first sample, y[0] = x[0] (no warm-up bias toward zero).
 * Operand order matches the cpp/Rust runtimes for byte-equal cross-language
 * conformance (alpha * input) + ((1 - alpha) * state). */
typedef struct {
    double state;
    bool initialized;
} filter_low_pass_t;

static inline double filter_low_pass_update(filter_low_pass_t *sce_self, double raw_signal) {
    if (!sce_self->initialized) {
        sce_self->state = (double)raw_signal;
        sce_self->initialized = true;
    } else {
        sce_self->state = (double)0.1 * (double)raw_signal
                    + ((double)1 - (double)0.1) * sce_self->state;
    }
    return sce_self->state;
}

static inline void filter_low_pass_reset(filter_low_pass_t *sce_self) {
    sce_self->state = (double)0;
    sce_self->initialized = false;
}

#endif  /* SCE_C_GENERATED_FILTER_LOW_PASS_H */
