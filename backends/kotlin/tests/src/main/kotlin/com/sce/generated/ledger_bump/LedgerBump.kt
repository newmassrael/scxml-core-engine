// SCE-GENERATED — DO NOT EDIT
// source-hash: 38a66500e6cc70975d9f3f67cdf5fdeaacb80b49bfd3616e91393351833b7503
// source: algorithm_ledger_bump.scxml
// SCE-MAP: algorithm_ledger_bump.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_bump`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_bump

import com.sce.generated.schema_total.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x38a66500e6cc7097uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_38a66500e6cc7097: ULong = 0x38a66500e6cc7097uL

fun ledgerBump(total: SchemaTotalPayload, delta: Int): com.sce.forge.runtime.AlgorithmResult<SchemaTotalPayload> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var next = SchemaTotalPayload(count = com.sce.forge.runtime.SceChecked.add(total.count, 1.toUInt()), sum = com.sce.forge.runtime.SceChecked.add(total.sum, delta))
        return com.sce.forge.runtime.AlgorithmResult.Ok(next)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
