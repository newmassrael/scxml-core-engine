// SCE-GENERATED — DO NOT EDIT
// source-hash: a1290ecf0966312c34a406fc57223585aaf38596527b56501d0cb14a5a2c3b3d
// source: codec_fixed_other.scxml
// SCE-MAP: codec_fixed_other.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecFixedOther` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecFixedOther.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecFixedOther`, which conforms itself.
public protocol CodecFixedOtherSource {
    var header: UInt8 { get }
    var code: UInt8 { get }
}

/// The frame this codec lays on the wire: 3 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecFixedOther: Equatable, Sendable, CodecFixedOtherSource {
    /// The bytes of one frame.
    public static let frameLength = 4

    /// The field at byte 0, big-endian.
    public var header: UInt8 = 0x1

    /// Bit 1 of `header` (flag `urgent`).
    public var urgent: Bool {
        get { (header & 0x2) != 0 }
        set { header = newValue ? (header | 0x2) : (header & ~0x2) }
    }

    /// The field at byte 3, big-endian.
    public var code: UInt8 = 0

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(header: UInt8, code: UInt8) {
        self.header = header
        self.code = code
    }

    /// Decodes the frame at the cursor and moves the cursor past it. A cursor with fewer than
    /// `frameLength` bytes left answers `needMoreBytes` and is left where it was (RFC §synth-5-B).
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecFixedOther {
        _ = try cursor.peekSlice(frameLength)
        let header = try cursor.peekInteger(UInt8.self, at: 0, .big)
        if (header & 0x1) != 0x1 { throw CodecError.fixedValueMismatch }
        let marker = try cursor.peekInteger(UInt16.self, at: 1, .big)
        if marker != 0xCAFE { throw CodecError.fixedValueMismatch }
        let frame = CodecFixedOther(
            header: header,
            code: try cursor.peekInteger(UInt8.self, at: 3, .big)
        )
        try cursor.advance(frameLength)
        return frame
    }

    /// One-bit flags a parent may set in place of the ones a value presents, such as the flag a
    /// chain whose entries are `CodecFixedOther` ends them on, which the chain derives from where
    /// each entry stands. A flag left `nil` is the value's own.
    public struct Overrides: Equatable, Sendable {
        /// The `urgent` flag of `header`, where a parent sets it.
        public var headerUrgent: Bool?

        public init(headerUrgent: Bool? = nil) {
            self.headerUrgent = headerUrgent
        }
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecFixedOtherSource` is written,
    /// with no copy into `CodecFixedOther`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecFixedOtherSource, Sink: SceSink>(_ source: Source, into sink: inout Sink, overrides: Overrides = Overrides()) throws(CodecError) {
        var header_folded = source.header
        header_folded = (header_folded & ~0x1) | ((UInt8(truncatingIfNeeded: 0x1) & 0x1) << 0)
        let marker_derived: UInt16 = 0xCAFE
        if let set = overrides.headerUrgent { header_folded = set ? (header_folded | 0x2) : (header_folded & ~0x2) }
        var frame = [UInt8](repeating: 0, count: Self.frameLength)
        storeInteger(header_folded, into: &frame, at: 0, .big)
        storeInteger(marker_derived, into: &frame, at: 1, .big)
        storeInteger(source.code, into: &frame, at: 3, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
