// SCE-GENERATED — DO NOT EDIT
// source-hash: 941f6a5df50e9572cca0f9ff27509772724eed0bca9864beec3b5926816f1559
// source: tx_outcome.scxml
// SCE-MAP: tx_outcome.scxml:31 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_TX_OUTCOME_H
#define SCE_C_GENERATED_TX_OUTCOME_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_TX_OUTCOME 0x941f6a5df50e9572ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_TX_OUTCOME_DECLARED
#define SCE_ENUM_TX_OUTCOME_DECLARED
typedef enum {
    TX_OUTCOME_OK = 0,
    TX_OUTCOME_SLOT_FULL = 1,
    TX_OUTCOME_POOL_EXHAUSTED = 2,
    TX_OUTCOME_PAST_LIMIT = 3,
    TX_OUTCOME_SLOT_SHORT = 4,
    TX_OUTCOME_ENCODE_REFUSED = 5,
    TX_OUTCOME_NO_OPEN_BATCH = 6,
    TX_OUTCOME_BATCH_OPEN = 7,
    TX_OUTCOME_STALE_LINK = 8,
    TX_OUTCOME_NOT_LOWER = 9,
    TX_OUTCOME_LIMIT_SHORT = 10,
} TxOutcome_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *tx_outcome_declared_name(TxOutcome_t value) {
    switch (value) {
    case TX_OUTCOME_OK:
        return "ok";
    case TX_OUTCOME_SLOT_FULL:
        return "slotFull";
    case TX_OUTCOME_POOL_EXHAUSTED:
        return "poolExhausted";
    case TX_OUTCOME_PAST_LIMIT:
        return "pastLimit";
    case TX_OUTCOME_SLOT_SHORT:
        return "slotShort";
    case TX_OUTCOME_ENCODE_REFUSED:
        return "encodeRefused";
    case TX_OUTCOME_NO_OPEN_BATCH:
        return "noOpenBatch";
    case TX_OUTCOME_BATCH_OPEN:
        return "batchOpen";
    case TX_OUTCOME_STALE_LINK:
        return "staleLink";
    case TX_OUTCOME_NOT_LOWER:
        return "notLower";
    case TX_OUTCOME_LIMIT_SHORT:
        return "limitShort";
    }
    return NULL;
}
#endif  /* SCE_ENUM_TX_OUTCOME_DECLARED */

/* The carrier value this holds. */
static inline uint8_t tx_outcome_to_underlying(TxOutcome_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool tx_outcome_from_underlying(uint8_t raw, TxOutcome_t *out) {
    switch (raw) {
    case 0:
        *out = TX_OUTCOME_OK;
        return true;
    case 1:
        *out = TX_OUTCOME_SLOT_FULL;
        return true;
    case 2:
        *out = TX_OUTCOME_POOL_EXHAUSTED;
        return true;
    case 3:
        *out = TX_OUTCOME_PAST_LIMIT;
        return true;
    case 4:
        *out = TX_OUTCOME_SLOT_SHORT;
        return true;
    case 5:
        *out = TX_OUTCOME_ENCODE_REFUSED;
        return true;
    case 6:
        *out = TX_OUTCOME_NO_OPEN_BATCH;
        return true;
    case 7:
        *out = TX_OUTCOME_BATCH_OPEN;
        return true;
    case 8:
        *out = TX_OUTCOME_STALE_LINK;
        return true;
    case 9:
        *out = TX_OUTCOME_NOT_LOWER;
        return true;
    case 10:
        *out = TX_OUTCOME_LIMIT_SHORT;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_TX_OUTCOME_H */
