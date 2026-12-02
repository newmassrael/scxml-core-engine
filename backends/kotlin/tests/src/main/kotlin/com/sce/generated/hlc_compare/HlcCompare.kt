// SCE-GENERATED — DO NOT EDIT
// source-hash: 436eea8c8d0150406f984eef5b598e7161bca475544c019fef48012635167920
// source: sce:std/merge/hlc_compare.scxml
// SCE-MAP: hlc_compare.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.hlc_compare`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.hlc_compare

import com.sce.generated.hlc_timestamp.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x436eea8c8d015040uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_436eea8c8d015040: ULong = 0x436eea8c8d015040uL

fun hlcCompare(a: HlcTimestampPayload, b: HlcTimestampPayload): Int {
    if (a.wallTime != b.wallTime) {
        return if (a.wallTime < b.wallTime) -1 else 1
    }
    if (a.counter != b.counter) {
        return if (a.counter < b.counter) -1 else 1
    }
    if (a.nodeId != b.nodeId) {
        return if (a.nodeId < b.nodeId) -1 else 1
    }
    return 0
}
