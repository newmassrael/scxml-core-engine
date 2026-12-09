// SCE-GENERATED — DO NOT EDIT
// source-hash: e23c7d04d65b9949d345f67d5caf2a736051ec23e30ac28859085ee3594b6926
// source: algorithm_item_status_count.scxml
// SCE-MAP: algorithm_item_status_count.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.item_status_count`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.item_status_count

import com.sce.generated.schema_item.*
import com.sce.generated.enum_item_status.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xe23c7d04d65b9949uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_e23c7d04d65b9949: ULong = 0xe23c7d04d65b9949uL

fun itemStatusCount(items: List<SchemaItemPayload>, status: EnumItemStatus): com.sce.forge.runtime.AlgorithmResult<UInt> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var count: UInt = 0.toUInt()
        for (e in items) {
            if (e.status == status) {
                count = com.sce.forge.runtime.SceChecked.add(count, 1.toUInt())
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(count)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
