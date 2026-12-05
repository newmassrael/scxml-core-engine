// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The text an algorithm builds in a text buffer (docs/adr/0184, D3): the `[UInt8]`
// a byte string is built in, whose bytes the body returns as a `String`. A text is
// appended as its bytes; a code point is appended here as its UTF-8 bytes.
//
// Cross-language siblings: `AppendCodePoint` of `algorithm` (Go),
// `SceByteBuf.addCodePoint` (Kotlin) and `append_code_point` of
// `sce_forge_runtime.algorithm` (Python).

/// The code points a text buffer is built from.
public enum TextBuffer {
    /// Whether `codePoint` is a Unicode scalar value: at most U+10FFFF and no
    /// surrogate.
    public static func isScalar<T: BinaryInteger>(_ codePoint: T) -> Bool {
        UInt32(exactly: codePoint).flatMap { Unicode.Scalar($0) } != nil
    }

    /// Appends the UTF-8 bytes of `codePoint`, one to four, to `text`. A code
    /// point that is no Unicode scalar value, which the range a body that declares
    /// no may-fail proved never reaches here, is appended as U+FFFD; a may-fail
    /// body checks it first (`Checked.appendCodePoint`).
    public static func appendCodePoint<T: BinaryInteger>(_ text: inout [UInt8], _ codePoint: T) {
        let scalar = UInt32(exactly: codePoint).flatMap { Unicode.Scalar($0) } ?? "\u{FFFD}"
        text.append(contentsOf: String(Character(scalar)).utf8)
    }
}
