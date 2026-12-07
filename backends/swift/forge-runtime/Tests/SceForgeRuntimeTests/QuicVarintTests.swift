// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceForgeRuntime

// A QUIC variable-length integer (RFC 9000 §16, docs/adr/0198): a read takes every length and holds
// the value to its type, refusing a value past it as `vleWidthOverflow` and an integer the input
// ends inside as `needMoreBytes`, and an append takes the shortest length and refuses a value past
// 2^62 - 1. The vectors are RFC 9000 Appendix A.1's.

private let rfcVectors: [([UInt8], UInt64)] = [
    ([0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C], 151_288_809_941_952_652),
    ([0x9D, 0x7F, 0x3E, 0x7D], 494_878_333),
    ([0x7B, 0xBD], 15293),
    ([0x25], 37),
]

@Test func aQuicVarintOf64BitsReadsEachRfcVector() throws {
    for (wire, value) in rfcVectors {
        var cursor = SceCursor(wire)
        #expect(try cursor.readQuicVarint(UInt64.self) == value, "\(wire)")
        #expect(cursor.remaining == 0, "\(wire) is read whole")
    }
}

@Test func aNarrowQuicVarintReadsAValueItHoldsAtEveryLength() throws {
    var four = SceCursor([0x9D, 0x7F, 0x3E, 0x7D])
    #expect(try four.readQuicVarint(UInt32.self) == 494_878_333)
    var two = SceCursor([0x7B, 0xBD])
    #expect(try two.readQuicVarint(UInt16.self) == 15293)
    // RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read.
    var padded = SceCursor([0x40, 0x25])
    #expect(try padded.readQuicVarint(UInt8.self) == 37)
    #expect(padded.remaining == 0, "the padded read takes both bytes")
    var eight = SceCursor([0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF])
    #expect(try eight.readQuicVarint(UInt8.self) == .max)
}

@Test func aNarrowQuicVarintRefusesTheFirstValuePastItsType() throws {
    var past8 = SceCursor([0x41, 0x00])
    #expect(throws: CodecError.vleWidthOverflow) { try past8.readQuicVarint(UInt8.self) }
    #expect(past8.remaining == 2, "a refused read has consumed nothing")
    var past16 = SceCursor([0x80, 0x01, 0x00, 0x00])
    #expect(throws: CodecError.vleWidthOverflow) { try past16.readQuicVarint(UInt16.self) }
    var past32 = SceCursor([0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00])
    #expect(throws: CodecError.vleWidthOverflow) { try past32.readQuicVarint(UInt32.self) }
}

@Test func everyPrefixOfAQuicVarintNeedsMoreBytes() throws {
    for (wire, _) in rfcVectors {
        for cut in 0..<wire.count {
            var cursor = SceCursor(Array(wire[0..<cut]))
            #expect(throws: CodecError.needMoreBytes) { try cursor.readQuicVarint(UInt64.self) }
            #expect(cursor.remaining == cut, "a refused read has consumed nothing")
        }
    }
}

@Test func aQuicVarintTakesTheShortestLength() throws {
    for (wire, value) in rfcVectors {
        var out: [UInt8] = []
        try appendQuicVarint(value, to: &out)
        #expect(out == wire, "\(value)")
    }
    let edges: [(UInt64, Int)] = [
        (63, 1), (64, 2), (16383, 2), (16384, 4), (1_073_741_823, 4), (1_073_741_824, 8),
    ]
    for (value, length) in edges {
        var out: [UInt8] = []
        try appendQuicVarint(value, to: &out)
        #expect(out.count == length, "\(value)")
    }
    var narrow: [UInt8] = []
    try appendQuicVarint(UInt8(37), to: &narrow)
    try appendQuicVarint(UInt16(15293), to: &narrow)
    try appendQuicVarint(UInt32(494_878_333), to: &narrow)
    #expect(narrow == [0x25, 0x7B, 0xBD, 0x9D, 0x7F, 0x3E, 0x7D])
}

@Test func aQuicVarintOf64BitsRefusesAValuePast62Bits() throws {
    var out: [UInt8] = []
    try appendQuicVarint(quicVarintMax, to: &out)
    #expect(out == [UInt8](repeating: 0xFF, count: 8))
    var refused: [UInt8] = []
    #expect(throws: CodecError.vleWidthOverflow) { try appendQuicVarint(quicVarintMax + 1, to: &refused) }
    #expect(refused.isEmpty, "a refused value appends nothing")
    #expect(throws: CodecError.vleWidthOverflow) { try appendQuicVarint(UInt64.max, to: &refused) }
}
