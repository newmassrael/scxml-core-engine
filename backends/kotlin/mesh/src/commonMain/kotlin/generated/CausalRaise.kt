// SCE-GENERATED — DO NOT EDIT
// source-hash: f1de03840c5c71e28e5e564ccf6ba07558a10634c06cd0173ed7f73d0180660a
// source: causal_raise.scxml
// SCE-MAP: causal_raise.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.causal_raise`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.causal_raise

import com.sce.generated.causal_entry.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xf1de03840c5c71e2uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_f1de03840c5c71e2: ULong = 0xf1de03840c5c71e2uL

fun causalRaise(vector: List<CausalEntryPayload>, other: List<CausalEntryPayload>): com.sce.forge.runtime.AlgorithmResult<List<CausalEntryPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<CausalEntryPayload>(64)
        var top: ULong = 0.toULong()
        for (mine in vector) {
            top = mine.seq
            for (theirs in other) {
                if (theirs.hi == mine.hi && theirs.lo == mine.lo && theirs.seq > top) {
                    top = theirs.seq
                }
            }
            var raised = CausalEntryPayload(hi = mine.hi, lo = mine.lo, seq = top)
            out.add(com.sce.forge.runtime.SceChecked.roomFor<CausalEntryPayload>(out.size, 64, raised))
        }
        var named: Boolean = false
        for (added in other) {
            named = false
            for (known in vector) {
                if (known.hi == added.hi && known.lo == added.lo) {
                    named = true
                }
            }
            if (!named) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<CausalEntryPayload>(out.size, 64, added))
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
