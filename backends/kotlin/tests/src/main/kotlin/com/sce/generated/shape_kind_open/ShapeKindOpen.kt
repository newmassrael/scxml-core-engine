// SCE-GENERATED — DO NOT EDIT
// source-hash: 597b137df5249c29585fa4f8ff8a9136a9d5f18294ef326b14cece3f4a7d249f
// source: shape_kind_open.scxml
// SCE-MAP: shape_kind_open.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.shape_kind_open

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x597b137df5249c29uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_597b137df5249c29: ULong = 0x597b137df5249c29uL

@JvmInline
@OptIn(ExperimentalUnsignedTypes::class)
value class ShapeKindOpen(val raw: UByte) {
    companion object {
        val DOT = ShapeKindOpen(0u.toUByte())
        val CIRCLE = ShapeKindOpen(1u.toUByte())
        val RECT = ShapeKindOpen(2u.toUByte())

        /** The value [raw] stands for. Total: the declared set is open. */
        fun fromUnderlying(raw: UByte) = ShapeKindOpen(raw)
    }

    /** The carrier value this holds. */
    fun toUnderlying(): UByte = raw

    /**
     * The name the document declares for this value, or null for a value
     * the open set holds without naming.
     */
    fun declaredName(): String? = when (this) {
        DOT -> "dot"
        CIRCLE -> "circle"
        RECT -> "rect"
        else -> null
    }
}
