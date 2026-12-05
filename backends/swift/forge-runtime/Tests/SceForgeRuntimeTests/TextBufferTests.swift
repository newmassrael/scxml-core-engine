// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceForgeRuntime

// A code point is appended to a text buffer as its UTF-8 bytes (docs/adr/0184, D3);
// one that is no Unicode scalar value is U+FFFD where nothing checks it, and an
// out-of-range failure with nothing appended where a may-fail body checks it. The
// cases are those of backends/go/forge-runtime/algorithm/algorithm_test.go.

private let replacement: [UInt8] = [0xEF, 0xBF, 0xBD]

private let encodings: [(UInt32, [UInt8])] = [
    (0x41, [0x41]),
    (0xE9, [0xC3, 0xA9]),
    (0x20AC, [0xE2, 0x82, 0xAC]),
    (0xD7FF, [0xED, 0x9F, 0xBF]),
    (0xE000, [0xEE, 0x80, 0x80]),
    (0x10FFFF, [0xF4, 0x8F, 0xBF, 0xBF]),
    (0xD800, replacement),
    (0xDFFF, replacement),
    (0x110000, replacement),
    (UInt32.max, replacement),
]

@Test(arguments: encodings.indices)
func aCodePointIsAppendedAsItsUtf8Bytes(index: Int) {
    let (codePoint, encoded) = encodings[index]
    var text: [UInt8] = [0x4B, 0x2D]
    TextBuffer.appendCodePoint(&text, codePoint)
    #expect(text == [0x4B, 0x2D] + encoded)
}

@Test(arguments: [UInt32(0xD800), 0xDFFF, 0x110000, UInt32.max])
func aCheckedCodePointThatIsNoScalarValueFailsAndAppendsNothing(codePoint: UInt32) {
    var text: [UInt8] = [0x4B, 0x2D]
    var failure: AlgorithmError?
    do throws(AlgorithmError) {
        try Checked.appendCodePoint(&text, codePoint)
    } catch {
        failure = error
    }
    #expect(failure == .outOfRange)
    #expect(text == [0x4B, 0x2D])
}

@Test
func aCheckedScalarValueIsAppended() throws {
    var text: [UInt8] = []
    try Checked.appendCodePoint(&text, UInt32(0x20AC))
    try Checked.appendCodePoint(&text, 0x10FFFF)
    #expect(text == [0xE2, 0x82, 0xAC, 0xF4, 0x8F, 0xBF, 0xBF])
    #expect(String(decoding: text, as: UTF8.self).unicodeScalars.count == 2)
}
