// SCE-GENERATED — DO NOT EDIT
// source-hash: dceb8d871b3995057965605bd13cc030867a98454064efc6a122ef80c3904a75
// source: sce:std/mesh/value_subscribe.scxml
// SCE-MAP: value_subscribe.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and skips one this codec
/// does not declare; encode writes the entries present in ascending key order, every head in its
/// shortest form. A required entry starts at its type's zero and an optional one absent (`nil`), so
/// `ValueSubscribe()` is the infallible initializer every codec offers.
public struct ValueSubscribe: Equatable, Sendable {
    /// Map key 0, required.
    public var number: UInt64 = 0

    /// Map key 1.
    public var value: String? = nil

    /// Map key 2.
    public var session_key: [UInt8]? = nil

    /// Map key 3.
    public var generation: [UInt8]? = nil

    /// Map key 4.
    public var version: UInt64? = nil

    /// Map key 5.
    public var after: [UInt8]? = nil

    public init() {}

    public init(number: UInt64, value: String?, session_key: [UInt8]?, generation: [UInt8]?, version: UInt64?, after: [UInt8]?) {
        self.number = number
        self.value = value
        self.session_key = session_key
        self.generation = generation
        self.version = version
        self.after = after
    }

    /// Decodes one map at the cursor and moves the cursor past it. The map is read through a copy of
    /// the cursor, which replaces it only when the whole map was read: a map that is short answers
    /// `needMoreBytes`, one that is not a map this codec reads the kind that refused it
    /// (`cborMalformed`, `cborWrongType`, `cborDuplicateKey`, ...), and either leaves the cursor where
    /// it was.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> ValueSubscribe {
        var reader = cursor
        let count = try Cbor.readMapLen(&reader)
        var number_held: UInt64? = nil
        var value_held: String? = nil
        var session_key_held: [UInt8]? = nil
        var generation_held: [UInt8]? = nil
        var version_held: UInt64? = nil
        var after_held: [UInt8]? = nil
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
                if value_held != nil { throw CodecError.cborDuplicateKey }
                value_held = try Cbor.readText(&reader, maxSize: 262144)
            case 2:
                // A key given twice is not one map entry.
                if session_key_held != nil { throw CodecError.cborDuplicateKey }
                session_key_held = try Cbor.readBytes(&reader, maxSize: 256)
            case 3:
                // A key given twice is not one map entry.
                if generation_held != nil { throw CodecError.cborDuplicateKey }
                generation_held = try Cbor.readBytesExact(&reader, length: 16)
            case 4:
                // A key given twice is not one map entry.
                if version_held != nil { throw CodecError.cborDuplicateKey }
                version_held = UInt64(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 18446744073709551615))
            case 5:
                // A key given twice is not one map entry.
                if after_held != nil { throw CodecError.cborDuplicateKey }
                after_held = try Cbor.readBytes(&reader, maxSize: 16777216)
            default:
                try Cbor.skip(&reader)
            }
        }
        var frame = ValueSubscribe()
        guard let number_value = number_held else { throw CodecError.cborRequiredKeyMissing }
        frame.number = number_value
        frame.value = value_held
        frame.session_key = session_key_held
        frame.generation = generation_held
        frame.version = version_held
        frame.after = after_held
        cursor = reader
        return frame
    }

    /// Writes the map to `sink` in one write: a value that breaks the bound its entry declares (an
    /// exact length, a maximum size) is refused and nothing is written, and a bounded sink that cannot
    /// hold all of it answers `bufferOverflow` and holds none of it.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        var count: UInt64 = 1
        if self.value != nil { count += 1 }
        if self.session_key != nil { count += 1 }
        if self.generation != nil { count += 1 }
        if self.version != nil { count += 1 }
        if self.after != nil { count += 1 }
        Cbor.writeMapHead(count, to: &frame)
        do {
            let value = self.number
            Cbor.writeUint(0, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        if let value = self.value {
            Cbor.writeUint(1, to: &frame)
            if value.utf8.count > 262144 { throw CodecError.cborOutOfRange }
            Cbor.writeText(value, to: &frame)
        }
        if let value = self.session_key {
            Cbor.writeUint(2, to: &frame)
            if value.count > 256 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        if let value = self.generation {
            Cbor.writeUint(3, to: &frame)
            if value.count != 16 { throw CodecError.cborWrongLength }
            Cbor.writeBytes(value, to: &frame)
        }
        if let value = self.version {
            Cbor.writeUint(4, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        if let value = self.after {
            Cbor.writeUint(5, to: &frame)
            if value.count > 16777216 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        try sink.writeBytes(frame)
    }
}
