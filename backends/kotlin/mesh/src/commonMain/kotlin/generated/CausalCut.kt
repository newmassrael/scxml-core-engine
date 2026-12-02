// SCE-GENERATED — DO NOT EDIT
// source-hash: 07efdaec87010b32b964601ab49123dbe1bd0cc360a9d526376067b508d0ea16
// source: causal_cut.scxml
// SCE-MAP: causal_cut.scxml:39 :: _forge_body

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

import com.sce.generated.causal_entry.*
import com.sce.generated.causal_known.*
import com.sce.generated.envelope_id.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x07efdaec87010b32uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_07efdaec87010b32: ULong = 0x07efdaec87010b32uL

fun causalCut(members: UInt, known: List<CausalKnownPayload>): List<CausalEntryPayload> {
    val holders = ArrayList<EnvelopeIdPayload>(64)
    val named = ArrayList<EnvelopeIdPayload>(64)
    var firstHi: ULong = 0.toULong()
    var firstLo: ULong = 0.toULong()
    var found: Boolean = false
    for (mark in known) {
        found = false
        for (holder in holders) {
            if (holder.hi == mark.holderHi && holder.lo == mark.holderLo) {
                found = true
            }
        }
        if (!found) {
            if (holders.size == 0) {
                firstHi = mark.holderHi
                firstLo = mark.holderLo
            }
            var member = EnvelopeIdPayload(hi = mark.holderHi, lo = mark.holderLo)
            holders.add(member)
        }
        if (mark.holderHi == firstHi && mark.holderLo == firstLo) {
            found = false
            for (told in named) {
                if (told.hi == mark.hi && told.lo == mark.lo) {
                    found = true
                }
            }
            if (!found) {
                var column = EnvelopeIdPayload(hi = mark.hi, lo = mark.lo)
                named.add(column)
            }
        }
    }
    val out = ArrayList<CausalEntryPayload>(64)
    if (holders.size.toUInt() >= members) {
        val listed = ArrayList<EnvelopeIdPayload>(64)
        var fresh: Boolean = false
        var low: ULong = 0.toULong()
        for (author in known) {
            fresh = false
            for (candidate in named) {
                if (candidate.hi == author.hi && candidate.lo == author.lo) {
                    fresh = true
                }
            }
            if (fresh) {
                for (seen in listed) {
                    if (seen.hi == author.hi && seen.lo == author.lo) {
                        fresh = false
                    }
                }
            }
            if (fresh) {
                var judged = EnvelopeIdPayload(hi = author.hi, lo = author.lo)
                listed.add(judged)
                low = author.seq
                val naming = ArrayList<EnvelopeIdPayload>(64)
                for (entry in known) {
                    if (entry.hi == author.hi && entry.lo == author.lo) {
                        if (entry.seq < low) {
                            low = entry.seq
                        }
                        found = false
                        for (namer in naming) {
                            if (namer.hi == entry.holderHi && namer.lo == entry.holderLo) {
                                found = true
                            }
                        }
                        if (!found) {
                            var signer = EnvelopeIdPayload(hi = entry.holderHi, lo = entry.holderLo)
                            naming.add(signer)
                        }
                    }
                }
                if (naming.size == holders.size && low > 0.toULong()) {
                    var stable = CausalEntryPayload(hi = author.hi, lo = author.lo, seq = low)
                    out.add(stable)
                }
            }
        }
    }
    return out
}
