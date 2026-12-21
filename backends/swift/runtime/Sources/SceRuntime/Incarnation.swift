// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/// The incarnation of a root session (docs/adr/0150, D6): 16 bytes drawn with the root's id when it is created,
/// from the same platform randomness, so a session made again under the id an earlier one had is told apart from
/// it. A restore keeps it; every session of a tree holds its root's; a host keys what it keeps of an invocation
/// under it beside the session id, the invoke id and the start.
///
/// A saved state writes it once, at its root, as `text`: the 16 bytes in 32 lowercase hexadecimal digits, the one
/// spelling `init(text:)` reads back.
///
/// Cross-language siblings: `sce_rust_runtime::helpers::session_id::Incarnation` (Rust),
/// `com.sce.runtime.Incarnation` (Kotlin) and `Incarnation` (Go).
public struct Incarnation: Equatable, Hashable, Sendable, CustomStringConvertible {
    /// How many bytes an incarnation is.
    public static let size = 16

    /// The 16 bytes.
    public let bytes: [UInt8]

    private init(unchecked bytes: [UInt8]) {
        self.bytes = bytes
    }

    /// The incarnation of `bytes`, 16 of them, which a host that draws its own gives where it creates a root, and
    /// a test gives fixed as it gives an id; nil for any other count.
    public init?(bytes: [UInt8]) {
        guard bytes.count == Self.size else { return nil }
        self.init(unchecked: bytes)
    }

    /// The incarnation `text` spells in 32 lowercase hexadecimal digits; nil for any other text.
    public init?(text: String) {
        let digits = Array(text.utf8)
        guard digits.count == Self.size * 2 else { return nil }
        func nibble(_ digit: UInt8) -> UInt8? {
            switch digit {
            case 0x30...0x39: return digit - 0x30
            case 0x61...0x66: return digit - 0x61 + 10
            default: return nil
            }
        }
        var bytes: [UInt8] = []
        bytes.reserveCapacity(Self.size)
        for at in stride(from: 0, to: digits.count, by: 2) {
            guard let high = nibble(digits[at]), let low = nibble(digits[at + 1]) else { return nil }
            bytes.append(high << 4 | low)
        }
        self.init(unchecked: bytes)
    }

    /// An incarnation drawn from the platform's secure randomness, as `drawSessionID` draws an id, for a root a
    /// host creates.
    public static func drawn() -> Incarnation {
        var generator = SystemRandomNumberGenerator()
        return Incarnation(unchecked: (0..<size).map { _ in UInt8.random(in: 0...255, using: &generator) })
    }

    /// The bytes in 32 lowercase hexadecimal digits, as a saved state writes them.
    public var text: String {
        bytes.map { byte -> String in
            let digits = String(byte, radix: 16)
            return digits.count == 1 ? "0" + digits : digits
        }.joined()
    }

    public var description: String { text }
}
