// SCE-GENERATED — DO NOT EDIT
// source-hash: 149d29e5a6fb9b699a3c8bed9a59b7d09d416ce7dd7049dfb2811f577c5b6105
// source: sce:std/merge/mv_value_keep.scxml
// SCE-MAP: mv_value_keep.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.mv_value_keep`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.mv_value_keep

import com.sce.generated.mv_value.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x149d29e5a6fb9b69uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_149d29e5a6fb9b69: ULong = 0x149d29e5a6fb9b69uL

fun mvValueKeep(values: List<MvValuePayload>, held: MvValuePayload): com.sce.forge.runtime.AlgorithmResult<List<MvValuePayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<MvValuePayload>(512)
        var there: Boolean = false
        for (v in values) {
            if (v.id == held.id && v.field == held.field && v.wallTime == held.wallTime && v.counter == held.counter && v.nodeId == held.nodeId) {
                there = true
            }
            out.add(com.sce.forge.runtime.SceChecked.roomFor<MvValuePayload>(out.size, 512, v))
        }
        if (!there) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<MvValuePayload>(out.size, 512, held))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
