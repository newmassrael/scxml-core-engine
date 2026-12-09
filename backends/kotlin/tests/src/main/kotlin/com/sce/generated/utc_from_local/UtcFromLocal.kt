// SCE-GENERATED — DO NOT EDIT
// source-hash: 581134fd2ffef078241f039314004756317886354f614e98ca03fb826253a68d
// source: sce:std/time/utc_from_local.scxml
// SCE-MAP: utc_from_local.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.utc_from_local`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.utc_from_local

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x581134fd2ffef078uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_581134fd2ffef078: ULong = 0x581134fd2ffef078uL

fun utcFromLocal(starts: LongArray, offsets: IntArray, local: Long): com.sce.forge.runtime.AlgorithmResult<Long> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        if (!(starts.size == offsets.size && starts.size > 0)) {
            return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
        }
        if (!(com.sce.forge.runtime.SceChecked.sub(local, offsets[0].toLong()) >= starts[0])) {
            return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
        }
        var n: UInt = starts.size.toUInt()
        var k: UInt = 0.toUInt()
        var before: Long = 0
        for (start in starts) {
            if (k > 0.toUInt()) {
                if (!(start > before)) {
                    return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
                }
            }
            var u: Long = com.sce.forge.runtime.SceChecked.sub(local, com.sce.forge.runtime.SceChecked.at(offsets, k.toLong()).toLong())
            if (u >= start && (com.sce.forge.runtime.SceChecked.add(k, 1.toUInt()) == n || u < com.sce.forge.runtime.SceChecked.at(starts, com.sce.forge.runtime.SceChecked.add(k, 1.toUInt()).toLong()))) {
                return com.sce.forge.runtime.AlgorithmResult.Ok(u)
            }
            before = start
            k = com.sce.forge.runtime.SceChecked.add(k, 1.toUInt())
        }
        var g: UInt = 0.toUInt()
        for (gapStart in starts) {
            if (g > 0.toUInt()) {
                var early: Long = com.sce.forge.runtime.SceChecked.sub(local, com.sce.forge.runtime.SceChecked.at(offsets, (g - 1.toUInt()).toLong()).toLong())
                if (early >= gapStart && com.sce.forge.runtime.SceChecked.sub(local, com.sce.forge.runtime.SceChecked.at(offsets, g.toLong()).toLong()) < gapStart) {
                    return com.sce.forge.runtime.AlgorithmResult.Ok(early)
                }
            }
            g = com.sce.forge.runtime.SceChecked.add(g, 1.toUInt())
        }
        if (!(false)) {
            return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(0)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
