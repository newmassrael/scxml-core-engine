// SCE-GENERATED — DO NOT EDIT
// source-hash: 481975b2c243262cb818a63aee894338ec0ac5397d903473df4d853eb8fdb47a
// source: sce:std/merge/hlc_receive.scxml
// SCE-MAP: hlc_receive.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.hlc_receive`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.hlc_receive

import com.sce.generated.hlc_timestamp.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x481975b2c243262cuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_481975b2c243262c: ULong = 0x481975b2c243262cuL

fun hlcReceive(prev: HlcTimestampPayload, msg: HlcTimestampPayload, now: Long, node: ULong): com.sce.forge.runtime.AlgorithmResult<HlcTimestampPayload> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        var seen: Long = if (prev.wallTime > msg.wallTime) prev.wallTime else msg.wallTime
        var next = HlcTimestampPayload(wallTime = if (now > seen) now else seen, counter = 0.toUInt(), nodeId = node)
        if (next.wallTime == prev.wallTime && next.wallTime == msg.wallTime) {
            next = next.copy(counter = com.sce.forge.runtime.SceChecked.add(if (prev.counter > msg.counter) prev.counter else msg.counter, 1.toUInt()))
        } else {
            if (next.wallTime == prev.wallTime) {
                next = next.copy(counter = com.sce.forge.runtime.SceChecked.add(prev.counter, 1.toUInt()))
            } else {
                if (next.wallTime == msg.wallTime) {
                    next = next.copy(counter = com.sce.forge.runtime.SceChecked.add(msg.counter, 1.toUInt()))
                }
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(next)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
