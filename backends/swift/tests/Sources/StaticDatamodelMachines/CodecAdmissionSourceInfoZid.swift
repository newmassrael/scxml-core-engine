// SCE-GENERATED — DO NOT EDIT
// source-hash: b365c2e0f6dba788fd7c0bffe2e23a9a7a69bce22a3db39ecc5751d8d4a35600
// source: codec_admission_source_info_zid.scxml
// SCE-MAP: codec_admission_source_info_zid.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecAdmissionSourceInfoZid` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecAdmissionSourceInfoZid.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecAdmissionSourceInfoZid`, which conforms itself.
public protocol CodecAdmissionSourceInfoZidSource {
    var ext_size: UInt64 { get }
    var zid: UInt8 { get }
}

/// The frame this codec lays on the wire: 2 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecAdmissionSourceInfoZid: Equatable, Sendable, CodecAdmissionSourceInfoZidSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 2

    /// A variable-length integer: base-128, the least significant group first, at most as many
    /// bytes as its type needs.
    public var ext_size: UInt64 = 0

    /// The field at byte 1, big-endian.
    public var zid: UInt8 = 0

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(ext_size: UInt64, zid: UInt8) {
        self.ext_size = ext_size
        self.zid = zid
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecAdmissionSourceInfoZid {
        var reader = cursor
        let ext_size = try reader.readVle(UInt64.self)
        let zid = try reader.readInteger(UInt8.self, .big)
        cursor = reader
        return CodecAdmissionSourceInfoZid(ext_size: ext_size, zid: zid)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecAdmissionSourceInfoZidSource` is written,
    /// with no copy into `CodecAdmissionSourceInfoZid`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecAdmissionSourceInfoZidSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        appendVle(source.ext_size, to: &frame)
        appendInteger(source.zid, to: &frame, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
