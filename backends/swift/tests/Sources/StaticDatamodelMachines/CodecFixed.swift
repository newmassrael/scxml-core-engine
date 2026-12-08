// SCE-GENERATED — DO NOT EDIT
// source-hash: e17412aa28b94e114cf7f5e6a0009376d80b5ea4be1269cd612cef555f58ed88
// source: codec_fixed.scxml
// SCE-MAP: codec_fixed.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecFixed` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecFixed.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecFixed`, which conforms itself.
public protocol CodecFixedSource {
    var header: UInt8 { get }
    var payload: UInt8 { get }
}

/// The frame this codec lays on the wire: 3 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecFixed: Equatable, Sendable, CodecFixedSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 3

    /// The field at byte 0, big-endian.
    public var header: UInt8 = 0x14

    /// Bit 5 of `header` (flag `ack`).
    public var ack: Bool {
        get { (header & 0x20) != 0 }
        set { header = newValue ? (header | 0x20) : (header & ~0x20) }
    }

    /// The field at byte 2, big-endian.
    public var payload: UInt8 = 0

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(header: UInt8, payload: UInt8) {
        self.header = header
        self.payload = payload
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecFixed {
        var reader = cursor
        let header = try reader.readInteger(UInt8.self, .big)
        if (header & 0x1F) != 0x14 { throw CodecError.fixedValueMismatch }
        let version = try reader.readVle(UInt16.self)
        if version != 0x12C { throw CodecError.fixedValueMismatch }
        let payload = try reader.readInteger(UInt8.self, .big)
        cursor = reader
        return CodecFixed(header: header, payload: payload)
    }

    /// One-bit flags a parent may set in place of the ones a value presents, such as the flag a
    /// chain whose entries are `CodecFixed` ends them on, which the chain derives from where
    /// each entry stands. A flag left `nil` is the value's own.
    public struct Overrides: Equatable, Sendable {
        /// The `ack` flag of `header`, where a parent sets it.
        public var headerAck: Bool?

        public init(headerAck: Bool? = nil) {
            self.headerAck = headerAck
        }
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecFixedSource` is written,
    /// with no copy into `CodecFixed`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecFixedSource, Sink: SceSink>(_ source: Source, into sink: inout Sink, overrides: Overrides = Overrides()) throws(CodecError) {
        var header_folded = source.header
        header_folded = (header_folded & ~0x1) | ((UInt8(truncatingIfNeeded: 0x0) & 0x1) << 0)
        header_folded = (header_folded & ~0x1E) | ((UInt8(truncatingIfNeeded: 0xA) & 0xF) << 1)
        let version_derived: UInt16 = 0x12C
        if let set = overrides.headerAck { header_folded = set ? (header_folded | 0x20) : (header_folded & ~0x20) }
        var frame: [UInt8] = []
        appendInteger(header_folded, to: &frame, .big)
        appendVle(version_derived, to: &frame)
        appendInteger(source.payload, to: &frame, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
