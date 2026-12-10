// SCE-GENERATED — DO NOT EDIT
// source-hash: f333d10440fa091c77845113d8f1b0a9ae608eada1ac44c2703c04dba10aa15b
// source: dedup_admit.scxml
// SCE-MAP: dedup_admit.scxml:26 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.dedup_admit`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.dedup_admit

import com.sce.generated.envelope_id.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xf333d10440fa091cuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_f333d10440fa091c: ULong = 0xf333d10440fa091cuL

fun dedupAdmit(window: List<EnvelopeIdPayload>, id: EnvelopeIdPayload, capacity: UInt): com.sce.forge.runtime.AlgorithmResult<List<EnvelopeIdPayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        if (!(capacity > 0.toUInt() && window.size.toUInt() <= capacity)) {
            return com.sce.forge.runtime.AlgorithmResult.Failed(com.sce.forge.runtime.AlgorithmError.Precondition)
        }
        var held: Boolean = false
        for (x in window) {
            if (x.hi == id.hi && x.lo == id.lo) {
                held = true
            }
        }
        val out = ArrayList<EnvelopeIdPayload>(256)
        var skip: UInt = (if (held || window.size.toUInt() < capacity) 0 else 1).toUInt()
        var i: UInt = 0.toUInt()
        for (kept in window) {
            if (i >= skip) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor<EnvelopeIdPayload>(out.size, 256, kept))
            }
            i = com.sce.forge.runtime.SceChecked.add(i, 1.toUInt())
        }
        if (!held) {
            out.add(com.sce.forge.runtime.SceChecked.roomFor<EnvelopeIdPayload>(out.size, 256, id))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
