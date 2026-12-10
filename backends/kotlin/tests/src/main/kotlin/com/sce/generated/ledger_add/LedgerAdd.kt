// SCE-GENERATED — DO NOT EDIT
// source-hash: a1cee9c136ae26771959ba2cbbd305cdf8dd701a47d24b9c6aff4bb43ce53561
// source: algorithm_ledger_add.scxml
// SCE-MAP: algorithm_ledger_add.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_add`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_add

import com.sce.generated.schema_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xa1cee9c136ae2677uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_a1cee9c136ae2677: ULong = 0xa1cee9c136ae2677uL

fun ledgerAdd(entries: List<SchemaEntryPayload>, id: UInt, amount: Int): com.sce.forge.runtime.AlgorithmResult<List<SchemaEntryPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var fresh = SchemaEntryPayload(id = id, amount = amount)
        val out = ArrayList<SchemaEntryPayload>(8)
        var seen: Boolean = false
        for (e in entries) {
            if (e.id == id) {
                seen = true
                out.add(com.sce.forge.runtime.SceChecked.roomFor<SchemaEntryPayload>(out.size, 8, fresh))
            } else {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<SchemaEntryPayload>(out.size, 8, e))
            }
        }
        if (!seen) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<SchemaEntryPayload>(out.size, 8, fresh))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
