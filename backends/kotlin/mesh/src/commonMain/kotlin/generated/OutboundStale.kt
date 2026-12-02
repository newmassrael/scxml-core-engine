// SCE-GENERATED — DO NOT EDIT
// source-hash: f2dc9b546278dd4f9277d3c405c0ac8cdb862aa90d388af32b4ac463d4fad15a
// source: outbound_stale.scxml
// SCE-MAP: outbound_stale.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.outbound_stale`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.outbound_stale

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xf2dc9b546278dd4fuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_f2dc9b546278dd4f: ULong = 0xf2dc9b546278dd4fuL

fun outboundStale(enqueuedAtMs: Long, now: Long, maxAgeMs: Long): com.sce.forge.runtime.AlgorithmResult<Boolean> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var stale: Boolean = false
        if (maxAgeMs > 0) {
            stale = com.sce.forge.runtime.SceChecked.sub(now, enqueuedAtMs) > maxAgeMs
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(stale)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
