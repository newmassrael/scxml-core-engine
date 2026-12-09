// SCE-GENERATED — DO NOT EDIT
// source-hash: 2083f32927ec0aacc0a8924fec2e0f5518c8a3ce47c8429ca3ea542d1b3b1cef
// source: sce:std/text/text_slot_holds.scxml
// SCE-MAP: text_slot_holds.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.text_slot_holds`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.text_slot_holds

import com.sce.generated.text_slot.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x2083f32927ec0aacuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_2083f32927ec0aac: ULong = 0x2083f32927ec0aacuL

fun textSlotHolds(slots: List<TextSlotPayload>, probe: TextSlotPayload): Boolean {
    var found: Boolean = false
    for (s in slots) {
        if (s.slot == probe.slot && s.text == probe.text) {
            found = true
        }
    }
    return found
}
