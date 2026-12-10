// SCE-GENERATED — DO NOT EDIT
// source-hash: 6bb383a2d3cbb32bbba49d4f750a70bd942f101bbd2a5d67161de8c846717c32
// source: ordering_prune.scxml
// SCE-MAP: ordering_prune.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ordering_prune`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ordering_prune

import com.sce.generated.ordering_slot.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x6bb383a2d3cbb32buL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_6bb383a2d3cbb32b: ULong = 0x6bb383a2d3cbb32buL

fun orderingPrune(pending: List<OrderingSlotPayload>, next: ULong): List<OrderingSlotPayload> {
    val out = ArrayList<OrderingSlotPayload>(256)
    for (slot in pending) {
        if (slot.seq >= next) {
            out.add(slot)
        }
    }
    return out
}
