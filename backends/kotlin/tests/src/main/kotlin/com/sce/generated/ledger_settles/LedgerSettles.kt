// SCE-GENERATED — DO NOT EDIT
// source-hash: da008e408cd55b290322e8155517ad19a85661d68eef0def5f8178d4e21288f7
// source: algorithm_ledger_settles.scxml
// SCE-MAP: algorithm_ledger_settles.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.ledger_settles`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.ledger_settles

import com.sce.generated.enum_item_status.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xda008e408cd55b29uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_da008e408cd55b29: ULong = 0xda008e408cd55b29uL

fun ledgerSettles(status: EnumItemStatus, amount: Int): Boolean {
    return status == EnumItemStatus.DONE && amount > 0
}
