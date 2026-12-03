// SCE-GENERATED — DO NOT EDIT
// source-hash: 926e95b45416823c70a7329d32930ddb1f1a67e5352f024e0289b6a435c93b38
// source: sce:std/lift/refusal_code.scxml
// SCE-MAP: refusal_code.scxml:51 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.refusal_code

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x926e95b45416823cuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_926e95b45416823c: ULong = 0x926e95b45416823cuL

@OptIn(ExperimentalUnsignedTypes::class)
enum class RefusalCode(val raw: UByte) {
    NOT_JSON(1u.toUByte()),
    NOT_OBJECT(2u.toUByte()),
    TOO_DEEP(3u.toUByte()),
    MISSING(4u.toUByte()),
    NULL_NOT_OPTIONAL(5u.toUByte()),
    WRONG_KIND(6u.toUByte()),
    BAD_NUMBER(7u.toUByte()),
    OUT_OF_RANGE(8u.toUByte()),
    TOO_LONG(9u.toUByte()),
    TOO_MANY(10u.toUByte()),
    UNKNOWN_VARIANT(11u.toUByte()),
    NOT_BYTE_TEXT(12u.toUByte()),
    NUL_IN_TEXT(13u.toUByte()),
    TOO_FEW(14u.toUByte()),
    UNEXPECTED(17u.toUByte()),
    NOT_IN_LANGUAGE(19u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        NOT_JSON -> "notJson"
        NOT_OBJECT -> "notObject"
        TOO_DEEP -> "tooDeep"
        MISSING -> "missing"
        NULL_NOT_OPTIONAL -> "nullNotOptional"
        WRONG_KIND -> "wrongKind"
        BAD_NUMBER -> "badNumber"
        OUT_OF_RANGE -> "outOfRange"
        TOO_LONG -> "tooLong"
        TOO_MANY -> "tooMany"
        UNKNOWN_VARIANT -> "unknownVariant"
        NOT_BYTE_TEXT -> "notByteText"
        NUL_IN_TEXT -> "nulInText"
        TOO_FEW -> "tooFew"
        UNEXPECTED -> "unexpected"
        NOT_IN_LANGUAGE -> "notInLanguage"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): RefusalCode? =
            entries.firstOrNull { it.raw == raw }
    }
}
