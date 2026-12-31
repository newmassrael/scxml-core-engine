// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceForgeRuntime

// The one judge of a chain's entries (docs/adr/0229) refuses in the order docs/adr/0199, D5 fixes,
// and an observer's read judges nothing.
//
// Each entry of the chain `admissionRules` states is one byte, its identity the low five bits, bit 4
// its mandatory mark and the value 0b11 of bits 5..6 reserved; 0x01 is known, 0x02 refuses its
// repeat and the body of 0x03 is read by `oneByte` from the byte after the carrier.

private let site = ChainSite("codec", "chain")

/// Reads one byte of a body, and refuses a body of none.
private let oneByte: BodyRead = { (cursor: inout SceCursor) throws(CodecError) in
    try cursor.advance(1)
}

/// Refuses every body for the capacity of a deployment.
private let wholeCapacity: BodyRead = { (_: inout SceCursor) throws(CodecError) in
    throw .capacityExceeded
}

/// The rules of the chain, whose own document refuses its reserved value where `refuseReserved`.
private func rules(refuseReserved: Bool) -> ChainRules {
    ChainRules(
        site: site,
        known: [
            KnownIdentity(id: 0x01, refuseRepeat: false, body: nil),
            KnownIdentity(id: 0x02, refuseRepeat: true, body: nil),
            KnownIdentity(id: 0x03, refuseRepeat: false, body: oneByte),
        ],
        idShift: 0, idMask: 0x1f, mandatoryMask: 0x10, reservedMask: 0x60, reservedBits: 0x60, bodyAt: 1,
        refuseReserved: refuseReserved)
}

private let admissionRules = rules(refuseReserved: false)

private func admissionSet(
    unknownMandatory: Bool = false, reserved: ReservedRule = .read, unread: Bool = false,
    bodies: [SetBody] = []
) -> AdmissionSet {
    AdmissionSet(
        refuseUnknownMandatory: unknownMandatory, reserved: reserved, refuseUnreadBody: unread,
        bodies: bodies)
}

/// The entry the judge refuses of `entry` by `set`, `nil` where it admits it; the judge throws
/// `chainEntryRefused` exactly where the admission records an entry.
private func admit(
    _ set: AdmissionSet?, _ carrier: UInt64, _ entry: [UInt8], _ walk: inout ChainWalk,
    by rules: ChainRules = admissionRules
) -> RefusedEntry? {
    let admission = Admission(set)
    var thrown: CodecError? = nil
    do throws(CodecError) {
        try chainAdmit(admission, rules, carrier, entry, &walk)
    } catch {
        thrown = error
    }
    #expect(thrown == (admission.refused == nil ? nil : .chainEntryRefused))
    return admission.refused
}

@Test func theReservedValueIsRefusedFirstWhereTheSetRefusesIt() {
    var walk = ChainWalk()
    walk.place = 2
    let refused = admit(admissionSet(unknownMandatory: true, reserved: .refuse), 0x61, [0x61], &walk)
    #expect(
        refused
            == RefusedEntry(site: site, entry: 2, identity: 0x01, mandatory: false, why: .reserved, bodyError: nil))
    #expect(admit(nil, 0x61, [0x61], &walk) == nil, "the document's rules read the reserved value")
    #expect(walk.place == 4)
}

/// An entry of the reserved value refuses the frame under a set that leaves the value to the chain
/// where the chain's own document refuses it (docs/adr/0199, D2), whatever the entry is, and is
/// judged as any other where the document says nothing; a set that reads it or refuses it does so of
/// both chains.
@Test func theReservedValueIsRefusedByTheDocumentsRulesWhereTheChainRefusesIt() {
    let states = rules(refuseReserved: true)
    let reads = admissionSet(unknownMandatory: true)
    let refuses = admissionSet(unknownMandatory: true, reserved: .refuse)
    // The known 0x01, 0x04, which the chain does not know, and 0x14, which it does not know and is
    // marked mandatory, each of the reserved value.
    for carrier: UInt64 in [0x61, 0x64, 0x74] {
        let entry = [UInt8(carrier)]
        let otherwise: Refusal? = carrier & 0x10 != 0 ? .unknownMandatory : nil
        let cases: [(ChainRules, AdmissionSet?, Refusal?)] = [
            (states, nil, .reserved),
            (admissionRules, nil, otherwise),
            (states, reads, otherwise),
            (admissionRules, refuses, .reserved),
        ]
        for (chain, set, expected) in cases {
            var walk = ChainWalk()
            #expect(admit(set, carrier, entry, &walk, by: chain)?.why == expected)
        }
    }
}

@Test func anUnknownMandatoryEntryIsRefusedOnlyWhereTheSetRefusesIt() {
    var walk = ChainWalk()
    let refused = admit(nil, 0x14, [0x14], &walk)
    #expect(
        refused
            == RefusedEntry(
                site: site, entry: 0, identity: 0x14, mandatory: true, why: .unknownMandatory, bodyError: nil))
    #expect(admit(admissionSet(), 0x14, [0x14], &walk) == nil, "a lenient set reads an unknown mandatory entry past")
    #expect(admit(nil, 0x04, [0x04], &walk) == nil, "an unknown entry not marked mandatory is read past")
}

@Test func aSecondEntryOfAnIdentityIsRefusedWhereTheChainRefusesItsRepeat() {
    var walk = ChainWalk()
    #expect(admit(nil, 0x01, [0x01], &walk) == nil, "the first 0x01 is admitted")
    #expect(admit(nil, 0x01, [0x01], &walk) == nil, "0x01 may repeat")
    #expect(admit(nil, 0x02, [0x02], &walk) == nil, "the first 0x02 is admitted")
    #expect(admit(nil, 0x02, [0x02], &walk)?.why == .repeated)
    #expect(walk.seen == 0x3)
}

@Test func aKnownBodyIsReadByTheSetsCodecElseTheDocuments() {
    var walk = ChainWalk()
    let malformed = admit(nil, 0x03, [0x03], &walk)
    #expect(malformed?.why == .malformedBody)
    #expect(malformed?.bodyError == .needMoreBytes)
    walk = ChainWalk()
    #expect(admit(nil, 0x03, [0x03, 0xaa, 0xbb], &walk) == nil, "the document reads a body's unread bytes past")
    walk = ChainWalk()
    #expect(admit(admissionSet(unread: true), 0x03, [0x03, 0xaa, 0xbb], &walk)?.why == .unreadBody)
    walk = ChainWalk()
    let capacity = admissionSet(
        unread: true, bodies: [SetBody(site: site, id: 0x03, codec: "other", read: wholeCapacity)])
    #expect(
        admit(capacity, 0x03, [0x03, 0xaa], &walk)?.why == .unreadBody,
        "the set's codec reads the body, its capacity no refusal of the entry")
    walk = ChainWalk()
    let other = admissionSet(
        bodies: [SetBody(site: ChainSite("codec", "other"), id: 0x03, codec: "other", read: wholeCapacity)])
    #expect(
        admit(other, 0x03, [0x03], &walk)?.why == .malformedBody,
        "a set's body of another chain leaves the document's codec")
}

@Test func anObserversReadJudgesNothingAndAPartCarriesTheAdmission() throws {
    let frame: [UInt8] = [0x14, 0x14]
    var observer = SceCursor(frame)
    try observer.advance(1)
    var walk = ChainWalk()
    // An observer's read judges nothing: the judge throws nothing and walks no place.
    try cursorAdmit(observer, admissionRules, 0x14, from: 0, &walk)
    #expect(walk.place == 0)
    var participant = SceCursor(frame)
    let admission = Admission(nil)
    participant.admission = admission
    var part = participant.part([0x14])
    #expect(part.admission === admission, "a part carries its parent's admission")
    try part.advance(1)
    walk = ChainWalk()
    walk.place = 3
    #expect(throws: CodecError.chainEntryRefused) {
        try cursorAdmit(part, admissionRules, 0x14, from: 0, &walk)
    }
    #expect(admission.refused?.entry == 3)
    #expect(part.position == 1)
}
