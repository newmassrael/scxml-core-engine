// SCE-GENERATED — DO NOT EDIT
// source-hash: 85f4ad9a236dfd429987d41a78aed6eef77c3c1fde7cd2d1c2fa1def9f03d5e8
// source: rpc_status.scxml
// SCE-MAP: rpc_status.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.rpc_status

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x85f4ad9a236dfd42uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_85f4ad9a236dfd42: ULong = 0x85f4ad9a236dfd42uL

@OptIn(ExperimentalUnsignedTypes::class)
enum class RpcStatus(val raw: UByte) {
    OK(0u.toUByte()),
    CANCELLED(1u.toUByte()),
    INVALID_ARGUMENT(3u.toUByte()),
    DEADLINE_EXCEEDED(4u.toUByte()),
    NOT_FOUND(5u.toUByte()),
    UNIMPLEMENTED(12u.toUByte()),
    INTERNAL_ERROR(13u.toUByte()),
    UNAVAILABLE(14u.toUByte()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UByte = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        OK -> "ok"
        CANCELLED -> "cancelled"
        INVALID_ARGUMENT -> "invalidArgument"
        DEADLINE_EXCEEDED -> "deadlineExceeded"
        NOT_FOUND -> "notFound"
        UNIMPLEMENTED -> "unimplemented"
        INTERNAL_ERROR -> "internalError"
        UNAVAILABLE -> "unavailable"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UByte): RpcStatus? =
            entries.firstOrNull { it.raw == raw }
    }
}
