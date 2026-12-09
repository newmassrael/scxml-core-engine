// SCE-GENERATED — DO NOT EDIT
// source-hash: 325870f2428c8f8665b2ca191a63b47a7fd11a2f55400942bac30ab29be203f0
// source: close_reason.scxml
// SCE-MAP: close_reason.scxml:22 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CLOSE_REASON_H
#define SCE_C_GENERATED_CLOSE_REASON_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_CLOSE_REASON 0x325870f2428c8f86ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_CLOSE_REASON_DECLARED
#define SCE_ENUM_CLOSE_REASON_DECLARED
typedef enum {
    CLOSE_REASON_ASKED = 0,
    CLOSE_REASON_DISCARDED = 1,
    CLOSE_REASON_PEER = 2,
    CLOSE_REASON_HOST = 3,
    CLOSE_REASON_UNCLAIMED = 4,
    CLOSE_REASON_RESTORED = 5,
    CLOSE_REASON_DROPPED = 6,
} CloseReason_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *close_reason_declared_name(CloseReason_t value) {
    switch (value) {
    case CLOSE_REASON_ASKED:
        return "asked";
    case CLOSE_REASON_DISCARDED:
        return "discarded";
    case CLOSE_REASON_PEER:
        return "peer";
    case CLOSE_REASON_HOST:
        return "host";
    case CLOSE_REASON_UNCLAIMED:
        return "unclaimed";
    case CLOSE_REASON_RESTORED:
        return "restored";
    case CLOSE_REASON_DROPPED:
        return "dropped";
    }
    return NULL;
}
#endif  /* SCE_ENUM_CLOSE_REASON_DECLARED */

/* The carrier value this holds. */
static inline uint8_t close_reason_to_underlying(CloseReason_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool close_reason_from_underlying(uint8_t raw, CloseReason_t *out) {
    switch (raw) {
    case 0:
        *out = CLOSE_REASON_ASKED;
        return true;
    case 1:
        *out = CLOSE_REASON_DISCARDED;
        return true;
    case 2:
        *out = CLOSE_REASON_PEER;
        return true;
    case 3:
        *out = CLOSE_REASON_HOST;
        return true;
    case 4:
        *out = CLOSE_REASON_UNCLAIMED;
        return true;
    case 5:
        *out = CLOSE_REASON_RESTORED;
        return true;
    case 6:
        *out = CLOSE_REASON_DROPPED;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_CLOSE_REASON_H */
