// SCE-GENERATED — DO NOT EDIT
// source-hash: 88a4c34328371d6133b16c8bafd48d466689947f646bd3d02beb2d8da966053d
// source: value_page.scxml
// SCE-MAP: value_page.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.value_page

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x88a4c34328371d61uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_88a4c34328371d61: ULong = 0x88a4c34328371d61uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class ValuePage(val raw: UByte) {
    MORE(1u.toUByte()),
    LAST(2u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        MORE -> "more"
        LAST -> "last"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): ValuePage? =
            entries.firstOrNull { it.raw == raw }
    }
}
