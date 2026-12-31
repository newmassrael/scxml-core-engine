// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.forge.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertSame

/**
 * The one judge of a chain's entries (docs/adr/0229) refuses in the order
 * docs/adr/0199, D5 fixes, and an observer's read judges nothing.
 *
 * Each entry of the chain [rules] states is one byte, its identity the low five
 * bits, bit 4 its mandatory mark and the value 0b11 of bits 5..6 reserved; 0x01
 * is known, 0x02 refuses its repeat and the body of 0x03 is read by [oneByte]
 * from the byte after the carrier.
 */
class AdmissionTest {

    private val site = ChainSite("codec", "chain")

    /// Reads one byte of a body, and refuses a body of none.
    private val oneByte = BodyRead { cursor ->
        if (cursor.advance(1)) null else CodecError.NeedMoreBytes
    }

    /// Refuses every body for the capacity of a deployment.
    private val wholeCapacity = BodyRead { CodecError.CapacityExceeded }

    private val rules = rulesOf(refuseReserved = false)

    /// The rules of the chain, whose own document refuses its reserved value
    /// where `refuseReserved`.
    private fun rulesOf(refuseReserved: Boolean) = ChainRules(
        site = site,
        known = listOf(
            KnownIdentity(0x01uL, refuseRepeat = false, body = null),
            KnownIdentity(0x02uL, refuseRepeat = true, body = null),
            KnownIdentity(0x03uL, refuseRepeat = false, body = oneByte),
        ),
        idShift = 0,
        idMask = 0x1fuL,
        mandatoryMask = 0x10uL,
        reservedMask = 0x60uL,
        reservedBits = 0x60uL,
        bodyAt = 1,
        refuseReserved = refuseReserved,
    )

    private fun set(
        unknownMandatory: Boolean = false,
        reserved: ReservedRule = ReservedRule.Read,
        unread: Boolean = false,
        bodies: List<SetBody> = emptyList(),
    ) = AdmissionSet(unknownMandatory, reserved, unread, bodies)

    private fun wire(vararg bytes: Int): ByteArray = ByteArray(bytes.size) { bytes[it].toByte() }

    /// The entry the judge refuses of `entry` by `set`, `null` where it admits
    /// it; the answer and the record of the admission agree.
    private fun admit(
        set: AdmissionSet?,
        carrier: Int,
        entry: ByteArray,
        walk: ChainWalk,
        by: ChainRules = rules,
    ): RefusedEntry? {
        val admission = Admission(set)
        val answer = chainAdmit(admission, by, carrier.toULong(), entry, walk)
        assertEquals(if (admission.refused == null) null else CodecError.ChainEntryRefused, answer)
        return admission.refused
    }

    @Test
    fun theReservedValueIsRefusedFirstWhereTheSetRefusesIt() {
        val walk = ChainWalk()
        walk.place = 2
        val refused = admit(set(unknownMandatory = true, reserved = ReservedRule.Refuse), 0x61, wire(0x61), walk)
        assertEquals(RefusedEntry(site, 2, 0x01uL, false, Refusal.Reserved, null), refused)
        assertNull(admit(null, 0x61, wire(0x61), walk), "the document's rules read the reserved value")
        assertEquals(4, walk.place)
    }

    /// An entry of the reserved value refuses the frame under a set that leaves
    /// the value to the chain where the chain's own document refuses it
    /// (docs/adr/0199, D2), whatever the entry is, and is judged as any other
    /// where the document says nothing; a set that reads it or refuses it does
    /// so of both chains.
    @Test
    fun theReservedValueIsRefusedByTheDocumentsRulesWhereTheChainRefusesIt() {
        val states = rulesOf(refuseReserved = true)
        val reads = set(unknownMandatory = true)
        val refuses = set(unknownMandatory = true, reserved = ReservedRule.Refuse)
        // The known 0x01, 0x04, which the chain does not know, and 0x14, which
        // it does not know and is marked mandatory, each of the reserved value.
        for (carrier in listOf(0x61, 0x64, 0x74)) {
            val otherwise = if (carrier and 0x10 != 0) Refusal.UnknownMandatory else null
            for ((by, judge, expected) in listOf(
                Triple(states, null, Refusal.Reserved),
                Triple(rules, null, otherwise),
                Triple(states, reads, otherwise),
                Triple(rules, refuses, Refusal.Reserved),
            )) {
                assertEquals(expected, admit(judge, carrier, wire(carrier), ChainWalk(), by)?.why)
            }
        }
    }

    @Test
    fun anUnknownMandatoryEntryIsRefusedOnlyWhereTheSetRefusesIt() {
        val walk = ChainWalk()
        val refused = admit(null, 0x14, wire(0x14), walk)
        assertEquals(RefusedEntry(site, 0, 0x14uL, true, Refusal.UnknownMandatory, null), refused)
        assertNull(admit(set(), 0x14, wire(0x14), walk), "a lenient set reads an unknown mandatory entry past")
        assertNull(admit(null, 0x04, wire(0x04), walk), "an unknown entry not marked mandatory is read past")
    }

    @Test
    fun aSecondEntryOfAnIdentityIsRefusedWhereTheChainRefusesItsRepeat() {
        val walk = ChainWalk()
        assertNull(admit(null, 0x01, wire(0x01), walk), "the first 0x01 is admitted")
        assertNull(admit(null, 0x01, wire(0x01), walk), "0x01 may repeat")
        assertNull(admit(null, 0x02, wire(0x02), walk), "the first 0x02 is admitted")
        assertEquals(Refusal.Repeated, admit(null, 0x02, wire(0x02), walk)?.why)
        assertEquals(0x3uL, walk.seen)
    }

    @Test
    fun aKnownBodyIsReadByTheSetsCodecElseTheDocuments() {
        val malformed = admit(null, 0x03, wire(0x03), ChainWalk())
        assertEquals(Refusal.MalformedBody, malformed?.why)
        assertEquals(CodecError.NeedMoreBytes, malformed?.bodyError)
        assertNull(admit(null, 0x03, wire(0x03, 0xaa, 0xbb), ChainWalk()), "the document reads a body's unread bytes past")
        assertEquals(Refusal.UnreadBody, admit(set(unread = true), 0x03, wire(0x03, 0xaa, 0xbb), ChainWalk())?.why)
        val capacity = set(unread = true, bodies = listOf(SetBody(site, 0x03uL, "other", wholeCapacity)))
        assertEquals(
            Refusal.UnreadBody,
            admit(capacity, 0x03, wire(0x03, 0xaa), ChainWalk())?.why,
            "the set's codec reads the body, its capacity no refusal of the entry",
        )
        val other = set(bodies = listOf(SetBody(ChainSite("codec", "other"), 0x03uL, "other", wholeCapacity)))
        assertEquals(
            Refusal.MalformedBody,
            admit(other, 0x03, wire(0x03), ChainWalk())?.why,
            "a set's body of another chain leaves the document's codec",
        )
    }

    @Test
    fun anObserversReadJudgesNothingAndAPartCarriesTheAdmission() {
        val frame = wire(0x14, 0x14)
        val observer = SceCursor(frame)
        observer.advance(1)
        assertNull(cursorAdmit(observer, rules, 0x14uL, 0, ChainWalk()), "an observer's read judges nothing")
        val participant = SceCursor(frame)
        val admission = Admission(null)
        participant.admission = admission
        val part = participant.part(wire(0x14))
        assertSame(admission, part.admission, "a part carries its parent's admission")
        part.advance(1)
        val walk = ChainWalk()
        walk.place = 3
        assertEquals(CodecError.ChainEntryRefused, cursorAdmit(part, rules, 0x14uL, 0, walk))
        assertEquals(3, admission.refused?.entry)
        assertEquals(1, part.position())
    }
}
