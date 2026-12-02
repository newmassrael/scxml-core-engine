// SCE-GENERATED — DO NOT EDIT
// source-hash: c8dbd7025e6276c104b2cdfc73ad2f4136c50815d80807258fdeded7459f2b79
// source: shape_kind.scxml
// SCE-MAP: shape_kind.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.shape_kind

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xc8dbd7025e6276c1uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_c8dbd7025e6276c1: ULong = 0xc8dbd7025e6276c1uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class ShapeKind(val raw: UByte) {
    DOT(0u.toUByte()),
    CIRCLE(1u.toUByte()),
    RECT(2u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        DOT -> "dot"
        CIRCLE -> "circle"
        RECT -> "rect"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): ShapeKind? =
            entries.firstOrNull { it.raw == raw }
    }
}
