// SCE-GENERATED — DO NOT EDIT
// source-hash: adf78aa1169c7f47efa976d26ba2f4947f6557edc4599feda292deb15e1f1b12
// source: tx_result.scxml
// SCE-MAP: tx_result.scxml:13 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_TX_RESULT_H
#define SCE_C_GENERATED_TX_RESULT_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_TX_RESULT 0xadf78aa1169c7f47ULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_TX_RESULT_DECLARED
#define SCE_ENUM_TX_RESULT_DECLARED
typedef enum {
    TX_RESULT_SENT = 0,
    TX_RESULT_DROPPED = 1,
} TxResult_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *tx_result_declared_name(TxResult_t value) {
    switch (value) {
    case TX_RESULT_SENT:
        return "sent";
    case TX_RESULT_DROPPED:
        return "dropped";
    }
    return NULL;
}
#endif  /* SCE_ENUM_TX_RESULT_DECLARED */

/* The carrier value this holds. */
static inline uint8_t tx_result_to_underlying(TxResult_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool tx_result_from_underlying(uint8_t raw, TxResult_t *out) {
    switch (raw) {
    case 0:
        *out = TX_RESULT_SENT;
        return true;
    case 1:
        *out = TX_RESULT_DROPPED;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_TX_RESULT_H */
