// SCE-GENERATED — DO NOT EDIT
// source-hash: e2bf212dfcacc07a5f234cb226581db9ed3d138a2139d84366a976d9c4f3be1d
// source: sce:std/merge/rga_remove.scxml
// SCE-MAP: rga_remove.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.rga_remove`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.rga_remove

import com.sce.generated.rga_gone.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xe2bf212dfcacc07auL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_e2bf212dfcacc07a: ULong = 0xe2bf212dfcacc07auL

fun rgaRemove(gone: List<RgaGonePayload>, removal: RgaGonePayload): com.sce.forge.runtime.AlgorithmResult<List<RgaGonePayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<RgaGonePayload>(256)
        var held: Boolean = false
        for (g in gone) {
            out.add(g)
            if (g.key == removal.key) {
                held = true
            }
        }
        if (!held) {
            out.add(removal)
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
