// SCE-GENERATED — DO NOT EDIT
// source-hash: 7973737417cb8ea47734770193e07481b6487f8ce008338d6d9a4887b3c44cb5
// source: paint_color.scxml
// SCE-MAP: paint_color.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.paint_color

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x7973737417cb8ea4uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_7973737417cb8ea4: ULong = 0x7973737417cb8ea4uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class PaintColor(val raw: UByte) {
    RED(0u.toUByte()),
    GREEN(1u.toUByte()),
    BLUE(2u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        RED -> "red"
        GREEN -> "green"
        BLUE -> "blue"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): PaintColor? =
            entries.firstOrNull { it.raw == raw }
    }
}
