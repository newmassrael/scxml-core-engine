// SCE-GENERATED — DO NOT EDIT
// source-hash: 65a267bc5215191bc81943433db25daa1706f9bb16d943ef217624ee50920307
// source: algorithm_ledger_total.scxml
// SCE-MAP: algorithm_ledger_total.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_total`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_total

import com.sce.generated.schema_entry.*
import com.sce.generated.schema_total.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x65a267bc5215191buL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_65a267bc5215191b: ULong = 0x65a267bc5215191buL

fun ledgerTotal(entries: List<SchemaEntryPayload>): com.sce.forge.runtime.AlgorithmResult<SchemaTotalPayload> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var t = SchemaTotalPayload(count = 0.toUInt(), sum = 0)
        for (e in entries) {
            t = t.copy(count = com.sce.forge.runtime.SceChecked.add(t.count, 1.toUInt()))
            t = t.copy(sum = com.sce.forge.runtime.SceChecked.add(t.sum, e.amount))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(t)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
