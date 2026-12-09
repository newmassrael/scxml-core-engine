// SCE-GENERATED — DO NOT EDIT
// source-hash: 6f74251d767a074734cc909d5041e50673e7d97b5386d29f13fad7da1fa29650
// source: dedup_holds.scxml
// SCE-MAP: dedup_holds.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.dedup_holds`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.dedup_holds

import com.sce.generated.envelope_id.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x6f74251d767a0747uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_6f74251d767a0747: ULong = 0x6f74251d767a0747uL

fun dedupHolds(window: List<EnvelopeIdPayload>, id: EnvelopeIdPayload): Boolean {
    var held: Boolean = false
    for (x in window) {
        if (x.hi == id.hi && x.lo == id.lo) {
            held = true
        }
    }
    return held
}
