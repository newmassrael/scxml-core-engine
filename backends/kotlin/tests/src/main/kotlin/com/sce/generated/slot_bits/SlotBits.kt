// SCE-GENERATED — DO NOT EDIT
// source-hash: b3cd9f9d846e74a0e62fd5aa7cee12096f6c81385cec58b6391f247da5f93f86
// source: algorithm_slot_bits.scxml
// SCE-MAP: algorithm_slot_bits.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.slot_bits`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.
@file:OptIn(kotlin.ExperimentalUnsignedTypes::class)

package com.sce.generated.slot_bits

import com.sce.forge.runtime.SceListBuf

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xb3cd9f9d846e74a0uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_b3cd9f9d846e74a0: ULong = 0xb3cd9f9d846e74a0uL

fun slotBits(first: UInt, second: UInt): com.sce.forge.runtime.AlgorithmResult<UIntArray> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        if (!(first < 64.toUInt() && second < 64.toUInt())) {
            return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
        }
        var one: UInt = 1.toUInt()
        var low: UInt = 0.toUInt()
        var high: UInt = 0.toUInt()
        if (first < 32.toUInt()) {
            low = low or (one shl (first % 32.toUInt()).toInt())
        } else {
            high = high or (one shl (first % 32.toUInt()).toInt())
        }
        if (second < 32.toUInt()) {
            low = low or (one shl (second % 32.toUInt()).toInt())
        } else {
            high = high or (one shl (second % 32.toUInt()).toInt())
        }
        val out = SceListBuf(2)
        out.add(com.sce.forge.runtime.SceChecked.roomFor<UInt>(out.size, 2, low))
        out.add(com.sce.forge.runtime.SceChecked.roomFor<UInt>(out.size, 2, high))
        return com.sce.forge.runtime.AlgorithmResult.Ok(out.toUIntArray())
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
