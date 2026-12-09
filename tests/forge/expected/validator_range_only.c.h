// SCE-MAP: validator_range_only:2 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="validator") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_VALIDATOR_RANGE_ONLY_H
#define SCE_C_GENERATED_VALIDATOR_RANGE_ONLY_H

#include <stdint.h>
#include <stdbool.h>
#include "sce/text.h"

typedef struct {
    bool        valid;
    const char *reason;
} validator_range_only_result_t;

static inline validator_range_only_result_t validator_range_only_validate(double temperature) {
    if (temperature < -40.0 || temperature > 150.0)
        return (validator_range_only_result_t){false, "temperature_out_of_range"};
    return (validator_range_only_result_t){true, ""};
}

#endif  /* SCE_C_GENERATED_VALIDATOR_RANGE_ONLY_H */
