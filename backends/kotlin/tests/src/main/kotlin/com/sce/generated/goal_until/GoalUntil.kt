// SCE-GENERATED — DO NOT EDIT
// source-hash: 6d11eebd31ae951e37d15993059cc1cbdb6600ff171bb0a1bb0cfbc30f6f49c1
// source: algorithm_goal_until.scxml
// SCE-MAP: algorithm_goal_until.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.goal_until`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.goal_until

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x6d11eebd31ae951euL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_6d11eebd31ae951e: ULong = 0x6d11eebd31ae951euL

fun goalUntil(today: Long, day: Long?): com.sce.forge.runtime.AlgorithmResult<Long?> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        if (day == null) {
            return com.sce.forge.runtime.AlgorithmResult.Ok(null)
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(com.sce.forge.runtime.SceChecked.sub(com.sce.forge.runtime.SceOptional.proven(day), today))
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
