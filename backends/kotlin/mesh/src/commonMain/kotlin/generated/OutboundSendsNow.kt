// SCE-GENERATED — DO NOT EDIT
// source-hash: 4c8c90edc2cc4c25bdd5ab946a3e87c1ccae74b3c8bae10a704a77526db579ed
// source: outbound_sends_now.scxml
// SCE-MAP: outbound_sends_now.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.outbound_sends_now`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.outbound_sends_now

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x4c8c90edc2cc4c25uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_4c8c90edc2cc4c25: ULong = 0x4c8c90edc2cc4c25uL

fun outboundSendsNow(ready: Boolean, depth: UInt): Boolean {
    return ready && depth == 0.toUInt()
}
