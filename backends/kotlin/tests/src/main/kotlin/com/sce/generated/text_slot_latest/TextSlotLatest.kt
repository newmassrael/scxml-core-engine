// SCE-GENERATED — DO NOT EDIT
// source-hash: ffaa190a07e30df25d3080cb0ae2b255b15e12109f4d095a6651dc58c3ed152a
// source: sce:std/text/text_slot_latest.scxml
// SCE-MAP: text_slot_latest.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.text_slot_latest`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.text_slot_latest

import com.sce.generated.text_slot.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xffaa190a07e30df2uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_ffaa190a07e30df2: ULong = 0xffaa190a07e30df2uL

fun textSlotLatest(a: TextSlotPayload, b: TextSlotPayload): TextSlotPayload {
    var out = TextSlotPayload(slot = a.slot, version = a.version, text = a.text)
    if (b.version > a.version) {
        out = out.copy(version = b.version)
        if (b.text != a.text) {
            out = out.copy(text = b.text)
        }
    }
    return out
}
