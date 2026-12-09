// SCE-GENERATED — DO NOT EDIT
// source-hash: b613f26775fb5bb3add61a165dfecf52ac0e48f6577588d1b01ace6005b7aa64
// source: sce:std/mesh/value_end.scxml
// SCE-MAP: value_end.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and skips one this codec
/// does not declare; encode writes the entries present in ascending key order, every head in its
/// shortest form. A required entry starts at its type's zero and an optional one absent (`nil`), so
/// `ValueEnd()` is the infallible initializer every codec offers.
public struct ValueEnd: Equatable, Sendable {
    /// Map key 0, required.
    public var number: UInt64 = 0

    /// Map key 1, required.
    public var reason: ValueEndReason = ValueEndReason.endedByClient

    public init() {}

    public init(number: UInt64, reason: ValueEndReason) {
        self.number = number
        self.reason = reason
    }

    /// Decodes one map at the cursor and moves the cursor past it. The map is read through a copy of
    /// the cursor, which replaces it only when the whole map was read: a map that is short answers
    /// `needMoreBytes`, one that is not a map this codec reads the kind that refused it
    /// (`cborMalformed`, `cborWrongType`, `cborDuplicateKey`, ...), and either leaves the cursor where
    /// it was.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> ValueEnd {
        var reader = cursor
        let count = try Cbor.readMapLen(&reader)
        var number_held: UInt64? = nil
        var reason_held: ValueEndReason? = nil
        var index: UInt64 = 0
        while index < count {
            index += 1
            switch try Cbor.readUint(&reader) {
            case 0:
                // A key given twice is not one map entry.
                if number_held != nil { throw CodecError.cborDuplicateKey }
                number_held = UInt64(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 18446744073709551615))
            case 1:
                // A key given twice is not one map entry.
                if reason_held != nil { throw CodecError.cborDuplicateKey }
                // A closed enum holds only the numbers it declares.
                guard let declared = ValueEndReason.fromUnderlying(UInt8(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 255))) else {
                    throw CodecError.cborOutOfRange
                }
                reason_held = declared
            default:
                try Cbor.skip(&reader)
            }
        }
        var frame = ValueEnd()
        guard let number_value = number_held else { throw CodecError.cborRequiredKeyMissing }
        frame.number = number_value
        guard let reason_value = reason_held else { throw CodecError.cborRequiredKeyMissing }
        frame.reason = reason_value
        cursor = reader
        return frame
    }

    /// Writes the map to `sink` in one write: a value that breaks the bound its entry declares (an
    /// exact length, a maximum size) is refused and nothing is written, and a bounded sink that cannot
    /// hold all of it answers `bufferOverflow` and holds none of it.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        let count: UInt64 = 2
        Cbor.writeMapHead(count, to: &frame)
        do {
            let value = self.number
            Cbor.writeUint(0, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        do {
            let value = self.reason
            Cbor.writeUint(1, to: &frame)
            Cbor.writeUint(UInt64(ValueEndReason.toUnderlying(value)), to: &frame)
        }
        try sink.writeBytes(frame)
    }
}
