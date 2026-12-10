// SCE-GENERATED — DO NOT EDIT
// source-hash: 6c4473e3fb08095d17bb38e5e8e814c6099b38fb0b0daceef01d1bb70966e6c3
// source: sce:std/merge/lww_write.scxml
// SCE-MAP: lww_write.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.lww_write`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.lww_write

import com.sce.generated.lww_cell.*
import com.sce.generated.hlc_timestamp.*
import com.sce.generated.hlc_compare.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x6c4473e3fb08095duL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_6c4473e3fb08095d: ULong = 0x6c4473e3fb08095duL

fun lwwWrite(cells: List<LwwCellPayload>, write: LwwCellPayload): com.sce.forge.runtime.AlgorithmResult<List<LwwCellPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<LwwCellPayload>(256)
        var held: Boolean = false
        var incoming = HlcTimestampPayload(wallTime = write.wallTime, counter = write.counter, nodeId = write.nodeId)
        for (c in cells) {
            if (c.row == write.row && c.col == write.col) {
                held = true
                var stored = HlcTimestampPayload(wallTime = c.wallTime, counter = c.counter, nodeId = c.nodeId)
                if (hlcCompare(incoming, stored) > 0) {
                    out.add(com.sce.forge.runtime.SceChecked.roomFor<LwwCellPayload>(out.size, 256, write))
                } else {
                    out.add(com.sce.forge.runtime.SceChecked.roomFor<LwwCellPayload>(out.size, 256, c))
                }
            } else {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<LwwCellPayload>(out.size, 256, c))
            }
        }
        if (!held) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<LwwCellPayload>(out.size, 256, write))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
