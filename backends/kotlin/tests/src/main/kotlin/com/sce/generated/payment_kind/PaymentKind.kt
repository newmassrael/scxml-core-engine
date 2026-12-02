// SCE-GENERATED — DO NOT EDIT
// source-hash: c5adbeaab86f399e2a5f61b0df743727628707f2c9fb98227d9c3b11c4e0758a
// source: payment_kind.scxml
// SCE-MAP: payment_kind.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.payment_kind

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xc5adbeaab86f399euL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_c5adbeaab86f399e: ULong = 0xc5adbeaab86f399euL

@OptIn(ExperimentalUnsignedTypes::class)
enum class PaymentKind(val raw: UByte) {
    CARD(0u.toUByte()),
    CASH(1u.toUByte()),
    VOUCHER(2u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        CARD -> "card"
        CASH -> "cash"
        VOUCHER -> "voucher"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): PaymentKind? =
            entries.firstOrNull { it.raw == raw }
    }
}
