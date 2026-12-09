// SCE-GENERATED — DO NOT EDIT
// source-hash: cec5c87c753d0a676a172d0b04dfb5525cbcc213cef436ba3ae30448af97fbf6
// source: dial_cause.scxml
// SCE-MAP: dial_cause.scxml:20 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_DIAL_CAUSE_H
#define SCE_C_GENERATED_DIAL_CAUSE_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_DIAL_CAUSE 0xcec5c87c753d0a67ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_DIAL_CAUSE_DECLARED
#define SCE_ENUM_DIAL_CAUSE_DECLARED
typedef enum {
    DIAL_CAUSE_UNRESOLVED = 0,
    DIAL_CAUSE_UNREACHABLE = 1,
    DIAL_CAUSE_REFUSED = 2,
    DIAL_CAUSE_UNSUPPORTED = 3,
    DIAL_CAUSE_INVALID_LOCATOR = 4,
    DIAL_CAUSE_RESOURCES = 5,
    DIAL_CAUSE_DEADLINE = 6,
    DIAL_CAUSE_OTHER = 7,
} DialCause_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *dial_cause_declared_name(DialCause_t value) {
    switch (value) {
    case DIAL_CAUSE_UNRESOLVED:
        return "unresolved";
    case DIAL_CAUSE_UNREACHABLE:
        return "unreachable";
    case DIAL_CAUSE_REFUSED:
        return "refused";
    case DIAL_CAUSE_UNSUPPORTED:
        return "unsupported";
    case DIAL_CAUSE_INVALID_LOCATOR:
        return "invalidLocator";
    case DIAL_CAUSE_RESOURCES:
        return "resources";
    case DIAL_CAUSE_DEADLINE:
        return "deadline";
    case DIAL_CAUSE_OTHER:
        return "other";
    }
    return NULL;
}
#endif  /* SCE_ENUM_DIAL_CAUSE_DECLARED */

/* The carrier value this holds. */
static inline uint8_t dial_cause_to_underlying(DialCause_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool dial_cause_from_underlying(uint8_t raw, DialCause_t *out) {
    switch (raw) {
    case 0:
        *out = DIAL_CAUSE_UNRESOLVED;
        return true;
    case 1:
        *out = DIAL_CAUSE_UNREACHABLE;
        return true;
    case 2:
        *out = DIAL_CAUSE_REFUSED;
        return true;
    case 3:
        *out = DIAL_CAUSE_UNSUPPORTED;
        return true;
    case 4:
        *out = DIAL_CAUSE_INVALID_LOCATOR;
        return true;
    case 5:
        *out = DIAL_CAUSE_RESOURCES;
        return true;
    case 6:
        *out = DIAL_CAUSE_DEADLINE;
        return true;
    case 7:
        *out = DIAL_CAUSE_OTHER;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_DIAL_CAUSE_H */
