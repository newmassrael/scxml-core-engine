// SCE-GENERATED — DO NOT EDIT
// source-hash: 03769a5d9a6225f114abfa8054295302256ea54732f9c1321e81c947d7e4efa2
// source: algorithm_ledger_has.scxml
// SCE-MAP: algorithm_ledger_has.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_has`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_has

import com.sce.generated.schema_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x03769a5d9a6225f1uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_03769a5d9a6225f1: ULong = 0x03769a5d9a6225f1uL

fun ledgerHas(entries: List<SchemaEntryPayload>, id: UInt): Boolean {
    var found: Boolean = false
    for (e in entries) {
        if (e.id == id) {
            found = true
        }
    }
    return found
}
