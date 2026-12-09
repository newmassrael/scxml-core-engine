// SCE-GENERATED — DO NOT EDIT
// source-hash: 1cf3d573ab92fc9e08a050068ca6365172535ffdd5e49890cb5b8c8db56b4fdb
// source: causal_cut.scxml
// SCE-MAP: causal_cut.scxml:51 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.causal_cut`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.causal_cut

import com.sce.forge.runtime.SceListBuf
import com.sce.generated.causal_entry.*
import com.sce.generated.causal_known.*
import com.sce.generated.envelope_id.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x1cf3d573ab92fc9euL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_1cf3d573ab92fc9e: ULong = 0x1cf3d573ab92fc9euL

fun causalCut(members: UInt, known: List<CausalKnownPayload>): List<CausalEntryPayload> {
    val holders = ArrayList<EnvelopeIdPayload>(64)
    val bitOf = SceListBuf(4096)
    val named = ArrayList<EnvelopeIdPayload>(64)
    var everyone: ULong = 0.toULong()
    var firstHi: ULong = 0.toULong()
    var firstLo: ULong = 0.toULong()
    for (mark in known) {
        var whoHi: ULong = mark.holderHi
        var whoLo: ULong = mark.holderLo
        var bit: ULong = 0.toULong()
        var probe: ULong = 1.toULong()
        for (holder in holders) {
            if (holder.hi == whoHi && holder.lo == whoLo) {
                bit = probe
            }
            probe = probe shl 1
        }
        if (bit == 0.toULong()) {
            if (holders.size == 0) {
                firstHi = whoHi
                firstLo = whoLo
            }
            bit = probe
            everyone = everyone or bit
            var member = EnvelopeIdPayload(hi = whoHi, lo = whoLo)
            holders.add(member)
        }
        bitOf.add(bit)
        if (whoHi == firstHi && whoLo == firstLo) {
            var column = EnvelopeIdPayload(hi = mark.hi, lo = mark.lo)
            named.add(column)
        }
    }
    val out = ArrayList<CausalEntryPayload>(64)
    if (holders.size.toUInt() >= members) {
        val stable = ArrayList<CausalEntryPayload>(64)
        val firstAt = SceListBuf(64)
        for (author in named) {
            var aHi: ULong = author.hi
            var aLo: ULong = author.lo
            var low: ULong = 0.toULong()
            var first: UInt = 0.toUInt()
            var seen: Boolean = false
            var naming: ULong = 0.toULong()
            var t: UInt = 0.toUInt()
            for (entry in known) {
                if (t < bitOf.size.toUInt()) {
                    if (entry.hi == aHi && entry.lo == aLo) {
                        if (!seen) {
                            low = entry.seq
                            first = t
                            seen = true
                        } else {
                            if (entry.seq < low) {
                                low = entry.seq
                            }
                        }
                        naming = naming or bitOf.getULong(t.toInt())
                    }
                    t = t + 1.toUInt()
                }
            }
            if (naming == everyone && low > 0.toULong()) {
                var judged = CausalEntryPayload(hi = aHi, lo = aLo, seq = low)
                stable.add(judged)
                firstAt.add(first)
            }
        }
        var after: UInt = 0.toUInt()
        var started: Boolean = false
        var more: Boolean = stable.size > 0
        while (more) {
            var best: UInt = 0.toUInt()
            var chosen: Boolean = false
            var bestHi: ULong = 0.toULong()
            var bestLo: ULong = 0.toULong()
            var bestSeq: ULong = 0.toULong()
            var k: UInt = 0.toUInt()
            for (candidate in stable) {
                if (k < firstAt.size.toUInt()) {
                    var place: UInt = firstAt.getUInt(k.toInt())
                    if ((!started || place > after) && (!chosen || place < best)) {
                        best = place
                        chosen = true
                        bestHi = candidate.hi
                        bestLo = candidate.lo
                        bestSeq = candidate.seq
                    }
                    k = k + 1.toUInt()
                }
            }
            if (chosen) {
                var taken = CausalEntryPayload(hi = bestHi, lo = bestLo, seq = bestSeq)
                out.add(taken)
                after = best
                started = true
            }
            more = chosen && out.size < stable.size
        }
    }
    return out
}
