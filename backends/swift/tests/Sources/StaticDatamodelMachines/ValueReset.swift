// SCE-GENERATED — DO NOT EDIT
// source-hash: 84d6e36f2e37b92e2ea9d7df9946442d0cc0052567e79ee26694c1dbfc2da682
// source: sce:std/mesh/value_reset.scxml
// SCE-MAP: value_reset.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and skips one this codec
/// does not declare; encode writes the entries present in ascending key order, every head in its
/// shortest form. A required entry starts at its type's zero and an optional one absent (`nil`), so
/// `ValueReset()` is the infallible initializer every codec offers.
public struct ValueReset: Equatable, Sendable {
    /// Map key 0, required.
    public var number: UInt64 = 0

    /// Map key 1, required.
    public var generation: [UInt8] = []

    /// Map key 2, required.
    public var version: UInt64 = 0

    /// Map key 3, required.
    public var first: UInt64 = 0

    /// Map key 4.
    public var after: [UInt8]? = nil

    /// Map key 5.
    public var through: [UInt8]? = nil

    /// Map key 6, required.
    public var rows: [UInt8] = []

    /// Map key 7, required.
    public var page: ValuePage = ValuePage.more

    public init() {}

    public init(number: UInt64, generation: [UInt8], version: UInt64, first: UInt64, after: [UInt8]?, through: [UInt8]?, rows: [UInt8], page: ValuePage) {
        self.number = number
        self.generation = generation
        self.version = version
        self.first = first
        self.after = after
        self.through = through
        self.rows = rows
        self.page = page
    }

    /// Decodes one map at the cursor and moves the cursor past it. The map is read through a copy of
    /// the cursor, which replaces it only when the whole map was read: a map that is short answers
    /// `needMoreBytes`, one that is not a map this codec reads the kind that refused it
    /// (`cborMalformed`, `cborWrongType`, `cborDuplicateKey`, ...), and either leaves the cursor where
    /// it was.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> ValueReset {
        var reader = cursor
        let count = try Cbor.readMapLen(&reader)
        var number_held: UInt64? = nil
        var generation_held: [UInt8]? = nil
        var version_held: UInt64? = nil
        var first_held: UInt64? = nil
        var after_held: [UInt8]? = nil
        var through_held: [UInt8]? = nil
        var rows_held: [UInt8]? = nil
        var page_held: ValuePage? = nil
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
                if generation_held != nil { throw CodecError.cborDuplicateKey }
                generation_held = try Cbor.readBytesExact(&reader, length: 16)
            case 2:
                // A key given twice is not one map entry.
                if version_held != nil { throw CodecError.cborDuplicateKey }
                version_held = UInt64(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 18446744073709551615))
            case 3:
                // A key given twice is not one map entry.
                if first_held != nil { throw CodecError.cborDuplicateKey }
                first_held = UInt64(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 18446744073709551615))
            case 4:
                // A key given twice is not one map entry.
                if after_held != nil { throw CodecError.cborDuplicateKey }
                after_held = try Cbor.readBytes(&reader, maxSize: 16777216)
            case 5:
                // A key given twice is not one map entry.
                if through_held != nil { throw CodecError.cborDuplicateKey }
                through_held = try Cbor.readBytes(&reader, maxSize: 16777216)
            case 6:
                // A key given twice is not one map entry.
                if rows_held != nil { throw CodecError.cborDuplicateKey }
                rows_held = try Cbor.readBytes(&reader, maxSize: 16777216)
            case 7:
                // A key given twice is not one map entry.
                if page_held != nil { throw CodecError.cborDuplicateKey }
                // A closed enum holds only the numbers it declares.
                guard let declared = ValuePage.fromUnderlying(UInt8(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 255))) else {
                    throw CodecError.cborOutOfRange
                }
                page_held = declared
            default:
                try Cbor.skip(&reader)
            }
        }
        var frame = ValueReset()
        guard let number_value = number_held else { throw CodecError.cborRequiredKeyMissing }
        frame.number = number_value
        guard let generation_value = generation_held else { throw CodecError.cborRequiredKeyMissing }
        frame.generation = generation_value
        guard let version_value = version_held else { throw CodecError.cborRequiredKeyMissing }
        frame.version = version_value
        guard let first_value = first_held else { throw CodecError.cborRequiredKeyMissing }
        frame.first = first_value
        frame.after = after_held
        frame.through = through_held
        guard let rows_value = rows_held else { throw CodecError.cborRequiredKeyMissing }
        frame.rows = rows_value
        guard let page_value = page_held else { throw CodecError.cborRequiredKeyMissing }
        frame.page = page_value
        cursor = reader
        return frame
    }

    /// Writes the map to `sink` in one write: a value that breaks the bound its entry declares (an
    /// exact length, a maximum size) is refused and nothing is written, and a bounded sink that cannot
    /// hold all of it answers `bufferOverflow` and holds none of it.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        var count: UInt64 = 6
        if self.after != nil { count += 1 }
        if self.through != nil { count += 1 }
        Cbor.writeMapHead(count, to: &frame)
        do {
            let value = self.number
            Cbor.writeUint(0, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        do {
            let value = self.generation
            Cbor.writeUint(1, to: &frame)
            if value.count != 16 { throw CodecError.cborWrongLength }
            Cbor.writeBytes(value, to: &frame)
        }
        do {
            let value = self.version
            Cbor.writeUint(2, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        do {
            let value = self.first
            Cbor.writeUint(3, to: &frame)
            Cbor.writeUint(UInt64(value), to: &frame)
        }
        if let value = self.after {
            Cbor.writeUint(4, to: &frame)
            if value.count > 16777216 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        if let value = self.through {
            Cbor.writeUint(5, to: &frame)
            if value.count > 16777216 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        do {
            let value = self.rows
            Cbor.writeUint(6, to: &frame)
            if value.count > 16777216 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        do {
            let value = self.page
            Cbor.writeUint(7, to: &frame)
            Cbor.writeUint(UInt64(ValuePage.toUnderlying(value)), to: &frame)
        }
        try sink.writeBytes(frame)
    }
}
