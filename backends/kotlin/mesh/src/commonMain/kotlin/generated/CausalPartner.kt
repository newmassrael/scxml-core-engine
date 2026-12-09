// SCE-GENERATED — DO NOT EDIT
// source-hash: 34c5035ff4721200cdf3edd2f5fee12af490f1860cae1f2d5adf8a3936ee3b5b
// source: causal_partner.scxml
// SCE-MAP: causal_partner.scxml:31 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.causal_partner`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.causal_partner

import com.sce.generated.envelope_id.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x34c5035ff4721200uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_34c5035ff4721200: ULong = 0x34c5035ff4721200uL

fun causalPartner(members: List<EnvelopeIdPayload>, own: EnvelopeIdPayload, last: EnvelopeIdPayload): List<EnvelopeIdPayload> {
    var hasAfter: Boolean = false
    var afterHi: ULong = 0.toULong()
    var afterLo: ULong = 0.toULong()
    var hasLeast: Boolean = false
    var leastHi: ULong = 0.toULong()
    var leastLo: ULong = 0.toULong()
    for (member in members) {
        if (member.hi != own.hi || member.lo != own.lo) {
            if (!hasLeast || member.hi < leastHi || member.hi == leastHi && member.lo < leastLo) {
                leastHi = member.hi
                leastLo = member.lo
                hasLeast = true
            }
            if ((member.hi > last.hi || member.hi == last.hi && member.lo > last.lo) && (!hasAfter || member.hi < afterHi || member.hi == afterHi && member.lo < afterLo)) {
                afterHi = member.hi
                afterLo = member.lo
                hasAfter = true
            }
        }
    }
    val out = ArrayList<EnvelopeIdPayload>(1)
    if (hasAfter) {
        var next = EnvelopeIdPayload(hi = afterHi, lo = afterLo)
        out.add(next)
    }
    if (!hasAfter && hasLeast) {
        var first = EnvelopeIdPayload(hi = leastHi, lo = leastLo)
        out.add(first)
    }
    return out
}
