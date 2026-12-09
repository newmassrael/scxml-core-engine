// SCE-GENERATED — DO NOT EDIT
// source-hash: 696e82704fd9bc1caee10734cff84e5b17aecfdf974958adef65f6d9af98252e
// source: close_cause.scxml
// SCE-MAP: close_cause.scxml:14 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CLOSE_CAUSE_H
#define SCE_C_GENERATED_CLOSE_CAUSE_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_CLOSE_CAUSE 0x696e82704fd9bc1cULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_CLOSE_CAUSE_DECLARED
#define SCE_ENUM_CLOSE_CAUSE_DECLARED
typedef enum {
    CLOSE_CAUSE_PEER = 0,
    CLOSE_CAUSE_HOST = 1,
} CloseCause_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *close_cause_declared_name(CloseCause_t value) {
    switch (value) {
    case CLOSE_CAUSE_PEER:
        return "peer";
    case CLOSE_CAUSE_HOST:
        return "host";
    }
    return NULL;
}
#endif  /* SCE_ENUM_CLOSE_CAUSE_DECLARED */

/* The carrier value this holds. */
static inline uint8_t close_cause_to_underlying(CloseCause_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool close_cause_from_underlying(uint8_t raw, CloseCause_t *out) {
    switch (raw) {
    case 0:
        *out = CLOSE_CAUSE_PEER;
        return true;
    case 1:
        *out = CLOSE_CAUSE_HOST;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_CLOSE_CAUSE_H */
