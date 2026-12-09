// SCE-GENERATED — DO NOT EDIT
// source-hash: 8c73545209fb47bf9277534659c9a16c618bfa681f6974e173e8d77807ec0458
// source: sce:std/mesh/value_change.scxml
// SCE-MAP: value_change.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and skips one this codec
/// does not declare; encode writes the entries present in ascending key order, every head in its
/// shortest form. A required entry starts at its type's zero and an optional one absent (`nil`), so
/// `ValueChange()` is the infallible initializer every codec offers.
public struct ValueChange: Equatable, Sendable {
    /// Map key 0, required.
    public var version: UInt64 = 0

    /// Map key 1, required.
    public var moves: [UInt8] = []

    public init() {}

    public init(version: UInt64, moves: [UInt8]) {
        self.version = version
        self.moves = moves
    }

    /// Decodes one map at the cursor and moves the cursor past it. The map is read through a copy of
    /// the cursor, which replaces it only when the whole map was read: a map that is short answers
    /// `needMoreBytes`, one that is not a map this codec reads the kind that refused it
    /// (`cborMalformed`, `cborWrongType`, `cborDuplicateKey`, ...), and either leaves the cursor where
    /// it was.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> ValueChange {
        var reader = cursor
        let count = try Cbor.readMapLen(&reader)
        var version_held: UInt64? = nil
        var moves_held: [UInt8]? = nil
        var index: UInt64 = 0
        while index < count {
            index += 1
            switch try Cbor.readUint(&reader) {
            case 0:
                // A key given twice is not one map entry.
                if version_held != nil { throw CodecError.cborDuplicateKey }
                version_held = UInt64(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 18446744073709551615))
            case 1:
                // A key given twice is not one map entry.
                if moves_held != nil { throw CodecError.cborDuplicateKey }
                moves_held = try Cbor.readBytes(&reader, maxSize: 16777216)
            default:
                try Cbor.skip(&reader)
            }
        }
        var frame = ValueChange()
        guard let version_value = version_held else { throw CodecError.cborRequiredKeyMissing }
        frame.version = version_value
        guard let moves_value = moves_held else { throw CodecError.cborRequiredKeyMissing }
        frame.moves = moves_value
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
            let value = self.version
            Cbor.writeUint(0, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        do {
            let value = self.moves
            Cbor.writeUint(1, to: &frame)
            if value.count > 16777216 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        try sink.writeBytes(frame)
    }
}
