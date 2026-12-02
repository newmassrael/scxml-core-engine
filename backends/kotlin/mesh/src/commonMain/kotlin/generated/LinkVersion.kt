// SCE-GENERATED — DO NOT EDIT
// source-hash: 7fcc11b5111f57728283b72216ac2cd69357f33d2917abd790529b969cb33d36
// source: link_version.scxml
// SCE-MAP: link_version.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.link_version

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x7fcc11b5111f5772uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_7fcc11b5111f5772: ULong = 0x7fcc11b5111f5772uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class LinkVersion(val raw: UByte) {
    BARE(1u.toUByte()),
    FRAMED(2u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        BARE -> "bare"
        FRAMED -> "framed"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): LinkVersion? =
            entries.firstOrNull { it.raw == raw }
    }
}
