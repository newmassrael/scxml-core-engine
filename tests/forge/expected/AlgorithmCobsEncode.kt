// SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.algorithm_cobs_encode`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.algorithm_cobs_encode

import com.sce.forge.runtime.SceByteBuf

fun algorithmCobsEncode(data: ByteArray): com.sce.forge.runtime.AlgorithmResult<ByteArray> {
    // SCE_FORGE.md §3.4.1: a checked operation, and a text past its bound,
    // throws its failure, and this boundary hands it to the caller as a value
    // — never as an exception.
    try {
        var n: UInt = data.size.toUInt()
        val out = SceByteBuf(32)
        var p: UInt = 0.toUInt()
        var done: Boolean = false
        while (done == false) {
            var q: UInt = p
            var run: UShort = 0.toUShort()
            while (q < n && run < 254.toUShort() && data[q.toInt()].toUByte() != 0.toUByte()) {
                q = q + 1.toUInt()
                run = (run.toUInt() + 1.toUInt()).toUShort()
            }
            var code: UByte = (run.toUInt() + 1.toUInt()).toUByte()
            out.add(com.sce.forge.runtime.SceChecked.roomFor(out.size, 32, (code).toByte()))
            var k: UInt = p
            while (k < q) {
                out.add(com.sce.forge.runtime.SceChecked.roomFor(out.size, 32, (data[k.toInt()].toUByte()).toByte()))
                k = k + 1.toUInt()
            }
            if (q >= n) {
                done = true
            } else {
                if (run < 254.toUShort()) {
                    p = q + 1.toUInt()
                    if (p >= n) {
                        var last: UByte = 1.toUByte()
                        out.add(com.sce.forge.runtime.SceChecked.roomFor(out.size, 32, (last).toByte()))
                        done = true
                    }
                } else {
                    p = q
                }
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out.toByteArray())
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}
