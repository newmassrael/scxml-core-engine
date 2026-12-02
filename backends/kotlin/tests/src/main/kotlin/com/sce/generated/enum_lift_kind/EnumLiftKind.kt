// SCE-GENERATED — DO NOT EDIT
// source-hash: 257fc4ff0ee49e833cae625af6f30d3cba25016aee82a12b9a36aa0f4666b33d
// source: enum_lift_kind.scxml
// SCE-MAP: enum_lift_kind.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.enum_lift_kind

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x257fc4ff0ee49e83uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_257fc4ff0ee49e83: ULong = 0x257fc4ff0ee49e83uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class EnumLiftKind(val raw: UByte) {
    MEETING(0u.toUByte()),
    TASK(1u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        MEETING -> "meeting"
        TASK -> "task"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): EnumLiftKind? =
            entries.firstOrNull { it.raw == raw }
    }
}
