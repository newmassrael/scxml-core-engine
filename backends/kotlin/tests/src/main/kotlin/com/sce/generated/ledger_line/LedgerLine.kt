// SCE-GENERATED — DO NOT EDIT
// source-hash: a4d51341b4c2faa9ecf7e674a095736d0b61e4dd0db21e43d561c13b65d4550d
// source: algorithm_ledger_line.scxml
// SCE-MAP: algorithm_ledger_line.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_line`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_line

import com.sce.generated.schema_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xa4d51341b4c2faa9uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_a4d51341b4c2faa9: ULong = 0xa4d51341b4c2faa9uL

fun ledgerLine(id: UInt, amount: Int): SchemaEntryPayload {
    var out = SchemaEntryPayload(id = id, amount = amount)
    return out
}
