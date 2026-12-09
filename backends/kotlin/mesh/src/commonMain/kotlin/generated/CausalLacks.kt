// SCE-GENERATED — DO NOT EDIT
// source-hash: 2f8e76553166e2f9d168af377639615c11c33034e2d2f79ad6641ec870227504
// source: causal_lacks.scxml
// SCE-MAP: causal_lacks.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.causal_lacks`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.causal_lacks

import com.sce.generated.causal_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x2f8e76553166e2f9uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_2f8e76553166e2f9: ULong = 0x2f8e76553166e2f9uL

fun causalLacks(vector: List<CausalEntryPayload>, dot: CausalEntryPayload): Boolean {
    var seen: ULong = 0.toULong()
    for (entry in vector) {
        if (entry.hi == dot.hi && entry.lo == dot.lo) {
            seen = entry.seq
        }
    }
    return dot.seq > seen
}
