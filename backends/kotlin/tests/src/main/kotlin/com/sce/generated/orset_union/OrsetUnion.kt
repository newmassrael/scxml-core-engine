// SCE-GENERATED — DO NOT EDIT
// source-hash: 24e713aa4ecc83cc29b88d69922788108b47f494447533c339a484f4b4e7dcbf
// source: sce:std/merge/orset_union.scxml
// SCE-MAP: orset_union.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.orset_union`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.orset_union

import com.sce.generated.orset_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x24e713aa4ecc83ccuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_24e713aa4ecc83cc: ULong = 0x24e713aa4ecc83ccuL

fun orsetUnion(a: List<OrsetEntryPayload>, b: List<OrsetEntryPayload>): com.sce.forge.runtime.AlgorithmResult<List<OrsetEntryPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<OrsetEntryPayload>(1024)
        for (x in a) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<OrsetEntryPayload>(out.size, 1024, x))
        }
        for (y in b) {
            var held: Boolean = false
            for (z in a) {
                if (z.element == y.element && z.wallTime == y.wallTime && z.counter == y.counter && z.nodeId == y.nodeId) {
                    held = true
                }
            }
            if (!held) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<OrsetEntryPayload>(out.size, 1024, y))
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
