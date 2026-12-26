// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceForgeRuntime

// What an algorithm appends to the text or the byte string it builds lies within the
// bound of what it returns, whole or not at all (docs/adr/0184, D1 and D3): a code point
// as its UTF-8 bytes, a text as its own, a byte string as it is. The cases are those of
// backends/go/forge-runtime/algorithm/algorithm_test.go.

private let encodings: [(UInt32, [UInt8])] = [
    (0x41, [0x41]),
    (0xE9, [0xC3, 0xA9]),
    (0x20AC, [0xE2, 0x82, 0xAC]),
    (0xD7FF, [0xED, 0x9F, 0xBF]),
    (0xE000, [0xEE, 0x80, 0x80]),
    (0x10FFFF, [0xF4, 0x8F, 0xBF, 0xBF]),
]

private func failure(_ append: () throws(AlgorithmError) -> Void) -> AlgorithmError? {
    do throws(AlgorithmError) {
        try append()
        return nil
    } catch {
        return error
    }
}

@Test(arguments: encodings.indices)
func aCodePointIsAppendedWholeOrNotAtAll(index: Int) {
    let (codePoint, encoded) = encodings[index]
    let longest = 2 + encoded.count
    var text: [UInt8] = [0x4B, 0x2D]
    let fits = failure { () throws(AlgorithmError) in
        try Checked.appendCodePoint(&text, longest, codePoint)
    }
    #expect(fits == nil)
    #expect(text == [0x4B, 0x2D] + encoded)

    var short: [UInt8] = [0x4B, 0x2D]
    let past = failure { () throws(AlgorithmError) in
        try Checked.appendCodePoint(&short, longest - 1, codePoint)
    }
    #expect(past == .capacityExceeded)
    #expect(short == [0x4B, 0x2D])
}

@Test(arguments: [UInt32(0xD800), 0xDFFF, 0x110000, UInt32.max])
func aCodePointThatIsNoScalarValueFailsAndAppendsNothing(codePoint: UInt32) {
    var text: [UInt8] = [0x4B, 0x2D]
    let failed = failure { () throws(AlgorithmError) in
        try Checked.appendCodePoint(&text, 16, codePoint)
    }
    #expect(failed == .outOfRange)
    #expect(text == [0x4B, 0x2D])
}

@Test
func aTextAndAByteStringAreAppendedWholeOrNotAtAll() {
    // The euro sign is three bytes: it ends on the bound, and lies across one a byte short.
    var text: [UInt8] = [0x4B, 0x2D]
    let fits = failure { () throws(AlgorithmError) in
        try Checked.appendText(&text, 5, "\u{20AC}")
        try Checked.appendText(&text, 5, "")
    }
    #expect(fits == nil)
    #expect(text == [0x4B, 0x2D, 0xE2, 0x82, 0xAC])
    let across = failure { () throws(AlgorithmError) in
        try Checked.appendText(&text, 7, "\u{20AC}")
    }
    #expect(across == .capacityExceeded)
    #expect(text.count == 5)

    var bytes: [UInt8] = [1]
    let held = failure { () throws(AlgorithmError) in
        try Checked.appendBytes(&bytes, 3, [2, 3])
    }
    #expect(held == nil)
    let past = failure { () throws(AlgorithmError) in
        try Checked.appendBytes(&bytes, 4, [4, 5])
    }
    #expect(past == .capacityExceeded)
    let oneMore = failure { () throws(AlgorithmError) in
        try Checked.append(&bytes, 3, 4)
    }
    #expect(oneMore == .capacityExceeded)
    #expect(bytes == [1, 2, 3])
}
