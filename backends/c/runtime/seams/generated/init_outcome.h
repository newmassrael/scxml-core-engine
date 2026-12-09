// SCE-GENERATED — DO NOT EDIT
// source-hash: 90a9a7b5fb07aea76494cca1af08683669805c1f71ba5801b44f35f055f37bec
// source: init_outcome.scxml
// SCE-MAP: init_outcome.scxml:13 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_INIT_OUTCOME_H
#define SCE_C_GENERATED_INIT_OUTCOME_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_INIT_OUTCOME 0x90a9a7b5fb07aea7ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_INIT_OUTCOME_DECLARED
#define SCE_ENUM_INIT_OUTCOME_DECLARED
typedef enum {
    INIT_OUTCOME_READY = 0,
    INIT_OUTCOME_REFUSED = 1,
} InitOutcome_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *init_outcome_declared_name(InitOutcome_t value) {
    switch (value) {
    case INIT_OUTCOME_READY:
        return "ready";
    case INIT_OUTCOME_REFUSED:
        return "refused";
    }
    return NULL;
}
#endif  /* SCE_ENUM_INIT_OUTCOME_DECLARED */

/* The carrier value this holds. */
static inline uint8_t init_outcome_to_underlying(InitOutcome_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool init_outcome_from_underlying(uint8_t raw, InitOutcome_t *out) {
    switch (raw) {
    case 0:
        *out = INIT_OUTCOME_READY;
        return true;
    case 1:
        *out = INIT_OUTCOME_REFUSED;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_INIT_OUTCOME_H */
