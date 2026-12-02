// SCE-GENERATED — DO NOT EDIT
// source-hash: 877621f37229fecc457ee8a018ed01bc608e1a8e4c0614dec2a1a4502368fff1
// source: pattern_kind.scxml
// SCE-MAP: pattern_kind.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.pattern_kind

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x877621f37229feccuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_877621f37229fecc: ULong = 0x877621f37229feccuL

@OptIn(ExperimentalUnsignedTypes::class)
enum class PatternKind(val raw: UShort) {
    FIRE_FORGET(1u.toUShort()),
    RPC_REQUEST(2u.toUShort()),
    RPC_REPLY(3u.toUShort()),
    EVENT_SUBSCRIBE(4u.toUShort()),
    EVENT_UNSUBSCRIBE(5u.toUShort()),
    EVENT_NOTIFY(6u.toUShort()),
    FIELD_READ(7u.toUShort()),
    FIELD_WRITE(8u.toUShort()),
    FIELD_NOTIFY(9u.toUShort()),
    INVOKE_START(14u.toUShort()),
    INVOKE_STARTED(15u.toUShort()),
    CHILD_EVENT(16u.toUShort()),
    PARENT_EVENT(17u.toUShort()),
    INVOKE_DONE(18u.toUShort()),
    INVOKE_CANCEL(19u.toUShort()),
    INVOKE_ERROR(20u.toUShort()),
    PARALLEL_REGION_DONE(21u.toUShort()),
    DURABLE_RECEIPT(22u.toUShort()),
    CAUSAL_VECTOR(23u.toUShort()),
    ;

    /** The carrier value this variant declares. */
    fun toUnderlying(): UShort = raw

    /** The name the document declares for this variant. */
    fun declaredName(): String = when (this) {
        FIRE_FORGET -> "fireForget"
        RPC_REQUEST -> "rpcRequest"
        RPC_REPLY -> "rpcReply"
        EVENT_SUBSCRIBE -> "eventSubscribe"
        EVENT_UNSUBSCRIBE -> "eventUnsubscribe"
        EVENT_NOTIFY -> "eventNotify"
        FIELD_READ -> "fieldRead"
        FIELD_WRITE -> "fieldWrite"
        FIELD_NOTIFY -> "fieldNotify"
        INVOKE_START -> "invokeStart"
        INVOKE_STARTED -> "invokeStarted"
        CHILD_EVENT -> "childEvent"
        PARENT_EVENT -> "parentEvent"
        INVOKE_DONE -> "invokeDone"
        INVOKE_CANCEL -> "invokeCancel"
        INVOKE_ERROR -> "invokeError"
        PARALLEL_REGION_DONE -> "parallelRegionDone"
        DURABLE_RECEIPT -> "durableReceipt"
        CAUSAL_VECTOR -> "causalVector"
    }

    companion object {
        /**
         * The variant [raw] declares, or null — the declared set is closed,
         * so a value outside it is not a value of this type.
         */
        fun fromUnderlying(raw: UShort): PatternKind? =
            entries.firstOrNull { it.raw == raw }
    }
}
