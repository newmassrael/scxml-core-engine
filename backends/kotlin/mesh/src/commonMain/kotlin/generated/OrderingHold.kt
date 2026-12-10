// SCE-GENERATED — DO NOT EDIT
// source-hash: 8e2156205e00dd0d81e198d85ef6c87b579e0055cdc340ed12cdd3617f617f60
// source: ordering_hold.scxml
// SCE-MAP: ordering_hold.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ordering_hold`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ordering_hold

import com.sce.generated.ordering_slot.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x8e2156205e00dd0duL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_8e2156205e00dd0d: ULong = 0x8e2156205e00dd0duL

fun orderingHold(pending: List<OrderingSlotPayload>, seq: ULong, now: Long): com.sce.forge.runtime.AlgorithmResult<List<OrderingSlotPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var arrived = OrderingSlotPayload(seq = seq, arrivedAtMs = now)
        val out = ArrayList<OrderingSlotPayload>(256)
        var placed: Boolean = false
        for (slot in pending) {
            if (slot.seq == seq) {
                placed = true
            }
            if (!placed && seq < slot.seq) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<OrderingSlotPayload>(out.size, 256, arrived))
                placed = true
            }
            out.add(com.sce.forge.runtime.SceChecked.roomFor<OrderingSlotPayload>(out.size, 256, slot))
        }
        if (!placed) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<OrderingSlotPayload>(out.size, 256, arrived))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
