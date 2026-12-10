// SCE-GENERATED — DO NOT EDIT
// source-hash: 145dfa952170272a6b549ad15cf56a77b0f9a716562123361d0492c1b7bebd7c
// source: sce:std/text/text_slot_retitled.scxml
// SCE-MAP: text_slot_retitled.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.text_slot_retitled`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.text_slot_retitled

import com.sce.generated.text_slot.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x145dfa952170272auL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_145dfa952170272a: ULong = 0x145dfa952170272auL

fun textSlotRetitled(slots: List<TextSlotPayload>): com.sce.forge.runtime.AlgorithmResult<List<TextSlotPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<TextSlotPayload>(16)
        for (s in slots) {
            var shown = TextSlotPayload(slot = s.slot, version = s.version, text = s.text)
            if (s.text == "") {
                shown = shown.copy(text = "untitled")
            }
            out.add(com.sce.forge.runtime.SceChecked.roomFor<TextSlotPayload>(out.size, 16, shown))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
