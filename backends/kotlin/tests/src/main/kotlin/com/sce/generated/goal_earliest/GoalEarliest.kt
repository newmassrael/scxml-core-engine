// SCE-GENERATED — DO NOT EDIT
// source-hash: 397894f5558fb551b85afc2f3cbb0f8c20ae5d35db55d70704d77b9ccbfc1859
// source: algorithm_goal_earliest.scxml
// SCE-MAP: algorithm_goal_earliest.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.goal_earliest`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.goal_earliest

import com.sce.generated.schema_goal.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x397894f5558fb551uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_397894f5558fb551: ULong = 0x397894f5558fb551uL

fun goalEarliest(goals: List<SchemaGoalPayload>): Long? {
    var best: Long? = null
    for (g in goals) {
        if (g.day != null && (best == null || com.sce.forge.runtime.SceOptional.proven(g.day) < com.sce.forge.runtime.SceOptional.proven(best))) {
            best = g.day
        }
    }
    return best
}
