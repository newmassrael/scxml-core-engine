// SCE-GENERATED — DO NOT EDIT
// source-hash: 5bde8e8e8074ad7056159ea117badc6e1c3663a0275a473acbf0b12a9059f307
// source: sce:std/merge/orset_live.scxml
// SCE-MAP: orset_live.scxml:31 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.orset_live`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.orset_live

import com.sce.generated.orset_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x5bde8e8e8074ad70uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_5bde8e8e8074ad70: ULong = 0x5bde8e8e8074ad70uL

fun orsetLive(adds: List<OrsetEntryPayload>, tombstones: List<OrsetEntryPayload>): com.sce.forge.runtime.AlgorithmResult<List<OrsetEntryPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<OrsetEntryPayload>(1024)
        for (x in adds) {
            var removed: Boolean = false
            for (t in tombstones) {
                if (t.element == x.element && t.wallTime == x.wallTime && t.counter == x.counter && t.nodeId == x.nodeId) {
                    removed = true
                }
            }
            if (!removed) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<OrsetEntryPayload>(out.size, 1024, x))
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
