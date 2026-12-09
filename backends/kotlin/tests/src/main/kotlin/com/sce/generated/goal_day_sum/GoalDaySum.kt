// SCE-GENERATED — DO NOT EDIT
// source-hash: 1b03418a818ec7b7c984dee97402bc521e39b47a483cb5a0d51ecc26416bd339
// source: algorithm_goal_day_sum.scxml
// SCE-MAP: algorithm_goal_day_sum.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.goal_day_sum`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.goal_day_sum

import com.sce.generated.schema_goal.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x1b03418a818ec7b7uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_1b03418a818ec7b7: ULong = 0x1b03418a818ec7b7uL

fun goalDaySum(goals: List<SchemaGoalPayload>, instead: Long): com.sce.forge.runtime.AlgorithmResult<Long> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var sum: Long = 0
        for (g in goals) {
            sum = com.sce.forge.runtime.SceChecked.add(sum, g.day ?: instead)
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(sum)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
