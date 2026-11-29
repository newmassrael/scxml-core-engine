// SCE-GENERATED — DO NOT EDIT
// source-hash: 48a848b2d2f9c646cec60c2e8b8b7c2b7ac07ff7938e1b6a5793ed04b05f3864
// source: sce:std/mesh/link_frame.scxml
// SCE-MAP: link_frame.scxml:34 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec" sce:encoding="cbor")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// One CBOR map (SCE_FORGE.md §4.6.1). Decode takes the keys in any order and skips one this codec
/// does not declare; encode writes the entries present in ascending key order, every head in its
/// shortest form. A required entry starts at its type's zero and an optional one absent (`nil`), so
/// `LinkFrame()` is the infallible initializer every codec offers.
public struct LinkFrame: Equatable, Sendable {
    /// Map key 0, required.
    public var version: LinkVersion = LinkVersion.bare

    /// Map key 1, required.
    public var envelope: [UInt8] = []

    /// Map key 2.
    public var member: String? = nil

    public init() {}

    public init(version: LinkVersion, envelope: [UInt8], member: String?) {
        self.version = version
        self.envelope = envelope
        self.member = member
    }

    /// Decodes one map at the cursor and moves the cursor past it. The map is read through a copy of
    /// the cursor, which replaces it only when the whole map was read: a map that is short answers
    /// `needMoreBytes`, one that is not a map this codec reads the kind that refused it
    /// (`cborMalformed`, `cborWrongType`, `cborDuplicateKey`, ...), and either leaves the cursor where
    /// it was.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> LinkFrame {
        var reader = cursor
        let count = try Cbor.readMapLen(&reader)
        var version_held: LinkVersion? = nil
        var envelope_held: [UInt8]? = nil
        var member_held: String? = nil
        var index: UInt64 = 0
        while index < count {
            index += 1
            switch try Cbor.readUint(&reader) {
            case 0:
                // A key given twice is not one map entry.
                if version_held != nil { throw CodecError.cborDuplicateKey }
                // A closed enum holds only the numbers it declares.
                guard let declared = LinkVersion.fromUnderlying(UInt8(truncatingIfNeeded: try Cbor.readUintUpto(&reader, 255))) else {
                    throw CodecError.cborOutOfRange
                }
                version_held = declared
            case 1:
                // A key given twice is not one map entry.
                if envelope_held != nil { throw CodecError.cborDuplicateKey }
                envelope_held = try Cbor.readBytes(&reader, maxSize: 33554432)
            case 2:
                // A key given twice is not one map entry.
                if member_held != nil { throw CodecError.cborDuplicateKey }
                member_held = try Cbor.readText(&reader, maxSize: 262144)
            default:
                try Cbor.skip(&reader)
            }
        }
        var frame = LinkFrame()
        guard let version_value = version_held else { throw CodecError.cborRequiredKeyMissing }
        frame.version = version_value
        guard let envelope_value = envelope_held else { throw CodecError.cborRequiredKeyMissing }
        frame.envelope = envelope_value
        frame.member = member_held
        cursor = reader
        return frame
    }

    /// Writes the map to `sink` in one write: a value that breaks the bound its entry declares (an
    /// exact length, a maximum size) is refused and nothing is written, and a bounded sink that cannot
    /// hold all of it answers `bufferOverflow` and holds none of it.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        var count: UInt64 = 2
        if self.member != nil { count += 1 }
        Cbor.writeMapHead(count, to: &frame)
        do {
            let value = self.version
            Cbor.writeUint(0, to: &frame)
            Cbor.writeUint(UInt64(LinkVersion.toUnderlying(value)), to: &frame)
        }
        do {
            let value = self.envelope
            Cbor.writeUint(1, to: &frame)
            if value.count > 33554432 { throw CodecError.cborOutOfRange }
            Cbor.writeBytes(value, to: &frame)
        }
        if let value = self.member {
            Cbor.writeUint(2, to: &frame)
            if value.utf8.count > 262144 { throw CodecError.cborOutOfRange }
            Cbor.writeText(value, to: &frame)
        }
        try sink.writeBytes(frame)
    }
}
