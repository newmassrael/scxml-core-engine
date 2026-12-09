// SCE-GENERATED — DO NOT EDIT
// source-hash: 7e7926158079232aae88d6fc9074ef51de0496839cbbf31a19af8d2ce72b5245
// source: value_end_reason.scxml
// SCE-MAP: value_end_reason.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_end_reason

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x7e7926158079232auL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_7e7926158079232a: ULong = 0x7e7926158079232auL

@OptIn(ExperimentalUnsignedTypes::class)
enum class ValueEndReason(val raw: UByte) {
    ENDED_BY_CLIENT(1u.toUByte()),
    NOT_IN_AUDIENCE(2u.toUByte()),
    NOT_SIGNED(3u.toUByte()),
    BOUND_REACHED(4u.toUByte()),
    NUMBER_USED(5u.toUByte()),
    VALUE_GONE(6u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        ENDED_BY_CLIENT -> "endedByClient"
        NOT_IN_AUDIENCE -> "notInAudience"
        NOT_SIGNED -> "notSigned"
        BOUND_REACHED -> "boundReached"
        NUMBER_USED -> "numberUsed"
        VALUE_GONE -> "valueGone"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): ValueEndReason? =
            entries.firstOrNull { it.raw == raw }
    }
}
