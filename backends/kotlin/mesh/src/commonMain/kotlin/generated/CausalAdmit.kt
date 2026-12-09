// SCE-GENERATED — DO NOT EDIT
// source-hash: 99d53753314d063b2c9a889c8079ccbc5ed76bbdef5b803aac359e94eddad2c1
// source: causal_admit.scxml
// SCE-MAP: causal_admit.scxml:25 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.causal_admit`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.causal_admit

import com.sce.generated.causal_entry.*
import com.sce.generated.causal_admission.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x99d53753314d063buL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_99d53753314d063b: ULong = 0x99d53753314d063buL

fun causalAdmit(delivered: List<CausalEntryPayload>, dot: CausalEntryPayload, context: List<CausalEntryPayload>): com.sce.forge.runtime.AlgorithmResult<CausalAdmission> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var seen: ULong = 0.toULong()
        for (mine in delivered) {
            if (mine.hi == dot.hi && mine.lo == dot.lo) {
                seen = mine.seq
            }
        }
        var covered: Boolean = true
        var have: ULong = 0.toULong()
        for (needed in context) {
            have = 0.toULong()
            for (held in delivered) {
                if (held.hi == needed.hi && held.lo == needed.lo) {
                    have = held.seq
                }
            }
            if ((needed.hi != dot.hi || needed.lo != dot.lo) && needed.seq > have) {
                covered = false
            }
        }
        var result: CausalAdmission = CausalAdmission.HOLD
        if (dot.seq <= seen) {
            result = CausalAdmission.DROP
        }
        if (dot.seq == com.sce.forge.runtime.SceChecked.add(seen, 1.toULong()) && covered) {
            result = CausalAdmission.DELIVER
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(result)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
