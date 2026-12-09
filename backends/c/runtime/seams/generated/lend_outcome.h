// SCE-GENERATED — DO NOT EDIT
// source-hash: 3a6bc4eebb44af05caa353ed21fb657ed741d707e63b1c55d6da31392a76aeae
// source: lend_outcome.scxml
// SCE-MAP: lend_outcome.scxml:16 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_LEND_OUTCOME_H
#define SCE_C_GENERATED_LEND_OUTCOME_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_LEND_OUTCOME 0x3a6bc4eebb44af05ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_LEND_OUTCOME_DECLARED
#define SCE_ENUM_LEND_OUTCOME_DECLARED
typedef enum {
    LEND_OUTCOME_HELD = 0,
    LEND_OUTCOME_DONE = 1,
    LEND_OUTCOME_REFUSED = 2,
} LendOutcome_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *lend_outcome_declared_name(LendOutcome_t value) {
    switch (value) {
    case LEND_OUTCOME_HELD:
        return "held";
    case LEND_OUTCOME_DONE:
        return "done";
    case LEND_OUTCOME_REFUSED:
        return "refused";
    }
    return NULL;
}
#endif  /* SCE_ENUM_LEND_OUTCOME_DECLARED */

/* The carrier value this holds. */
static inline uint8_t lend_outcome_to_underlying(LendOutcome_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool lend_outcome_from_underlying(uint8_t raw, LendOutcome_t *out) {
    switch (raw) {
    case 0:
        *out = LEND_OUTCOME_HELD;
        return true;
    case 1:
        *out = LEND_OUTCOME_DONE;
        return true;
    case 2:
        *out = LEND_OUTCOME_REFUSED;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_LEND_OUTCOME_H */
