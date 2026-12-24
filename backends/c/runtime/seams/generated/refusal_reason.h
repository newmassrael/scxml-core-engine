// SCE-GENERATED — DO NOT EDIT
// source-hash: 92343e883e825f9bb49d3bbc5b11f1648377e0849b2f7a1449a3035ceb453845
// source: refusal_reason.scxml
// SCE-MAP: refusal_reason.scxml:22 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum") */
/* Runtime: none */
/* Underlying integer carrier: uint8_t */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_REFUSAL_REASON_H
#define SCE_C_GENERATED_REFUSAL_REASON_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_REFUSAL_REASON 0x92343e883e825f9bULL

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifndef SCE_ENUM_REFUSAL_REASON_DECLARED
#define SCE_ENUM_REFUSAL_REASON_DECLARED
typedef enum {
    REFUSAL_REASON_OVERSIZE = 0,
    REFUSAL_REASON_UNMATCHED = 1,
    REFUSAL_REASON_NEED_MORE_BYTES = 2,
    REFUSAL_REASON_LENGTH_OUT_OF_RANGE = 3,
    REFUSAL_REASON_TOO_MANY_ELEMENTS = 4,
    REFUSAL_REASON_VLE_WIDTH_OVERFLOW = 5,
    REFUSAL_REASON_INVALID_UTF8 = 6,
    REFUSAL_REASON_UNDECLARED_ENUM_VALUE = 7,
    REFUSAL_REASON_CAPACITY_EXCEEDED = 8,
    REFUSAL_REASON_VARIANT_ARM_NOT_BUILT = 9,
    REFUSAL_REASON_FIXED_VALUE_MISMATCH = 10,
    REFUSAL_REASON_VALUE_OUT_OF_RANGE = 11,
    REFUSAL_REASON_BYTES_ALL_ZERO = 12,
    REFUSAL_REASON_CBOR_MALFORMED = 13,
    REFUSAL_REASON_CBOR_WRONG_TYPE = 14,
    REFUSAL_REASON_CBOR_DUPLICATE_KEY = 15,
    REFUSAL_REASON_CBOR_UNKNOWN_VARIANT = 16,
    REFUSAL_REASON_CBOR_UNION_ENTRIES = 17,
    REFUSAL_REASON_CBOR_REQUIRED_KEY_MISSING = 18,
    REFUSAL_REASON_CBOR_WRONG_LENGTH = 19,
    REFUSAL_REASON_CBOR_TOO_DEEP = 20,
    REFUSAL_REASON_CBOR_OUT_OF_RANGE = 21,
    REFUSAL_REASON_LINE_MALFORMED = 22,
    REFUSAL_REASON_LINE_REQUIRED_MISSING = 23,
    REFUSAL_REASON_LINE_TOO_MANY = 24,
    REFUSAL_REASON_LINE_TOO_LONG = 25,
    REFUSAL_REASON_LINE_BAD_ESCAPE = 26,
    REFUSAL_REASON_LINE_BAD_VALUE = 27,
    REFUSAL_REASON_OTHER = 28,
    REFUSAL_REASON_TAG_REFUSED = 29,
    REFUSAL_REASON_TAG_UNMATCHED = 30,
} RefusalReason_t;

/* The name the document declares for this value, or NULL for a value no
 * variant names. */
static inline const char *refusal_reason_declared_name(RefusalReason_t value) {
    switch (value) {
    case REFUSAL_REASON_OVERSIZE:
        return "oversize";
    case REFUSAL_REASON_UNMATCHED:
        return "unmatched";
    case REFUSAL_REASON_NEED_MORE_BYTES:
        return "needMoreBytes";
    case REFUSAL_REASON_LENGTH_OUT_OF_RANGE:
        return "lengthOutOfRange";
    case REFUSAL_REASON_TOO_MANY_ELEMENTS:
        return "tooManyElements";
    case REFUSAL_REASON_VLE_WIDTH_OVERFLOW:
        return "vleWidthOverflow";
    case REFUSAL_REASON_INVALID_UTF8:
        return "invalidUtf8";
    case REFUSAL_REASON_UNDECLARED_ENUM_VALUE:
        return "undeclaredEnumValue";
    case REFUSAL_REASON_CAPACITY_EXCEEDED:
        return "capacityExceeded";
    case REFUSAL_REASON_VARIANT_ARM_NOT_BUILT:
        return "variantArmNotBuilt";
    case REFUSAL_REASON_FIXED_VALUE_MISMATCH:
        return "fixedValueMismatch";
    case REFUSAL_REASON_VALUE_OUT_OF_RANGE:
        return "valueOutOfRange";
    case REFUSAL_REASON_BYTES_ALL_ZERO:
        return "bytesAllZero";
    case REFUSAL_REASON_CBOR_MALFORMED:
        return "cborMalformed";
    case REFUSAL_REASON_CBOR_WRONG_TYPE:
        return "cborWrongType";
    case REFUSAL_REASON_CBOR_DUPLICATE_KEY:
        return "cborDuplicateKey";
    case REFUSAL_REASON_CBOR_UNKNOWN_VARIANT:
        return "cborUnknownVariant";
    case REFUSAL_REASON_CBOR_UNION_ENTRIES:
        return "cborUnionEntries";
    case REFUSAL_REASON_CBOR_REQUIRED_KEY_MISSING:
        return "cborRequiredKeyMissing";
    case REFUSAL_REASON_CBOR_WRONG_LENGTH:
        return "cborWrongLength";
    case REFUSAL_REASON_CBOR_TOO_DEEP:
        return "cborTooDeep";
    case REFUSAL_REASON_CBOR_OUT_OF_RANGE:
        return "cborOutOfRange";
    case REFUSAL_REASON_LINE_MALFORMED:
        return "lineMalformed";
    case REFUSAL_REASON_LINE_REQUIRED_MISSING:
        return "lineRequiredMissing";
    case REFUSAL_REASON_LINE_TOO_MANY:
        return "lineTooMany";
    case REFUSAL_REASON_LINE_TOO_LONG:
        return "lineTooLong";
    case REFUSAL_REASON_LINE_BAD_ESCAPE:
        return "lineBadEscape";
    case REFUSAL_REASON_LINE_BAD_VALUE:
        return "lineBadValue";
    case REFUSAL_REASON_OTHER:
        return "other";
    case REFUSAL_REASON_TAG_REFUSED:
        return "tagRefused";
    case REFUSAL_REASON_TAG_UNMATCHED:
        return "tagUnmatched";
    }
    return NULL;
}
#endif  /* SCE_ENUM_REFUSAL_REASON_DECLARED */

/* The carrier value this holds. */
static inline uint8_t refusal_reason_to_underlying(RefusalReason_t value) {
    return (uint8_t)value;
}

/* The variant `raw` declares, written through `out`; false when `raw`
 * declares none — the declared set is closed, so a value outside it is not
 * a value of this type. */
static inline bool refusal_reason_from_underlying(uint8_t raw, RefusalReason_t *out) {
    switch (raw) {
    case 0:
        *out = REFUSAL_REASON_OVERSIZE;
        return true;
    case 1:
        *out = REFUSAL_REASON_UNMATCHED;
        return true;
    case 2:
        *out = REFUSAL_REASON_NEED_MORE_BYTES;
        return true;
    case 3:
        *out = REFUSAL_REASON_LENGTH_OUT_OF_RANGE;
        return true;
    case 4:
        *out = REFUSAL_REASON_TOO_MANY_ELEMENTS;
        return true;
    case 5:
        *out = REFUSAL_REASON_VLE_WIDTH_OVERFLOW;
        return true;
    case 6:
        *out = REFUSAL_REASON_INVALID_UTF8;
        return true;
    case 7:
        *out = REFUSAL_REASON_UNDECLARED_ENUM_VALUE;
        return true;
    case 8:
        *out = REFUSAL_REASON_CAPACITY_EXCEEDED;
        return true;
    case 9:
        *out = REFUSAL_REASON_VARIANT_ARM_NOT_BUILT;
        return true;
    case 10:
        *out = REFUSAL_REASON_FIXED_VALUE_MISMATCH;
        return true;
    case 11:
        *out = REFUSAL_REASON_VALUE_OUT_OF_RANGE;
        return true;
    case 12:
        *out = REFUSAL_REASON_BYTES_ALL_ZERO;
        return true;
    case 13:
        *out = REFUSAL_REASON_CBOR_MALFORMED;
        return true;
    case 14:
        *out = REFUSAL_REASON_CBOR_WRONG_TYPE;
        return true;
    case 15:
        *out = REFUSAL_REASON_CBOR_DUPLICATE_KEY;
        return true;
    case 16:
        *out = REFUSAL_REASON_CBOR_UNKNOWN_VARIANT;
        return true;
    case 17:
        *out = REFUSAL_REASON_CBOR_UNION_ENTRIES;
        return true;
    case 18:
        *out = REFUSAL_REASON_CBOR_REQUIRED_KEY_MISSING;
        return true;
    case 19:
        *out = REFUSAL_REASON_CBOR_WRONG_LENGTH;
        return true;
    case 20:
        *out = REFUSAL_REASON_CBOR_TOO_DEEP;
        return true;
    case 21:
        *out = REFUSAL_REASON_CBOR_OUT_OF_RANGE;
        return true;
    case 22:
        *out = REFUSAL_REASON_LINE_MALFORMED;
        return true;
    case 23:
        *out = REFUSAL_REASON_LINE_REQUIRED_MISSING;
        return true;
    case 24:
        *out = REFUSAL_REASON_LINE_TOO_MANY;
        return true;
    case 25:
        *out = REFUSAL_REASON_LINE_TOO_LONG;
        return true;
    case 26:
        *out = REFUSAL_REASON_LINE_BAD_ESCAPE;
        return true;
    case 27:
        *out = REFUSAL_REASON_LINE_BAD_VALUE;
        return true;
    case 28:
        *out = REFUSAL_REASON_OTHER;
        return true;
    case 29:
        *out = REFUSAL_REASON_TAG_REFUSED;
        return true;
    case 30:
        *out = REFUSAL_REASON_TAG_UNMATCHED;
        return true;
    default:
        return false;
    }
}

#endif  /* SCE_C_GENERATED_REFUSAL_REASON_H */
