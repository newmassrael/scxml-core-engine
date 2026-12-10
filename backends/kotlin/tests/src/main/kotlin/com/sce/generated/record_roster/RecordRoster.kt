// SCE-GENERATED — DO NOT EDIT
// source-hash: 7876a4340b8b0b4833e170b0f8af45c29d73533398897063183dcc5fc7579991
// source: sce:std/shared/record_roster.scxml
// SCE-MAP: record_roster.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.record_roster`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.record_roster

import com.sce.generated.record_member.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x7876a4340b8b0b48uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_7876a4340b8b0b48: ULong = 0x7876a4340b8b0b48uL

fun recordRoster(roster: List<RecordMemberPayload>, node: ULong, role: UByte): com.sce.forge.runtime.AlgorithmResult<List<RecordMemberPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<RecordMemberPayload>(64)
        for (m in roster) {
            if (m.node != node) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<RecordMemberPayload>(out.size, 64, m))
            }
        }
        if (role != 0.toUByte()) {
            var made = RecordMemberPayload(node = node, role = role)
            out.add(com.sce.forge.runtime.SceChecked.roomFor<RecordMemberPayload>(out.size, 64, made))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
