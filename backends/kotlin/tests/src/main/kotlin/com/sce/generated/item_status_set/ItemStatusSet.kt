// SCE-GENERATED — DO NOT EDIT
// source-hash: 8d17e4ec93667891a8556078136c99a6d04fd74a37a7eef34c53e661b71d4fa6
// source: algorithm_item_status_set.scxml
// SCE-MAP: algorithm_item_status_set.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.item_status_set`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.item_status_set

import com.sce.generated.schema_item.*
import com.sce.generated.enum_item_status.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x8d17e4ec93667891uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_8d17e4ec93667891: ULong = 0x8d17e4ec93667891uL

fun itemStatusSet(items: List<SchemaItemPayload>, id: UInt, status: EnumItemStatus): com.sce.forge.runtime.AlgorithmResult<List<SchemaItemPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var moved = SchemaItemPayload(id = id, status = status)
        val out = ArrayList<SchemaItemPayload>(4)
        for (e in items) {
            if (e.id == id) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<SchemaItemPayload>(out.size, 4, moved))
            } else {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<SchemaItemPayload>(out.size, 4, e))
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
