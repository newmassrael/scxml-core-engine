// SCE-GENERATED — DO NOT EDIT
// source-hash: d0a2447f5590297b7f143ee5d56f340e365aa10d3cd4a1a55a96e89faa08fe02
// source: codec_admission_target.scxml
// SCE-MAP: codec_admission_target.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecAdmissionTarget` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecAdmissionTarget.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecAdmissionTarget`, which conforms itself.
public protocol CodecAdmissionTargetSource {
    var target: EnumAdmissionTarget { get }
}

/// The frame this codec lays on the wire: 1 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecAdmissionTarget: Equatable, Sendable, CodecAdmissionTargetSource {
    /// The bytes of one frame.
    public static let frameLength = 1

    /// The field at byte 0, big-endian.
    public var target: EnumAdmissionTarget = EnumAdmissionTarget.bestMatching

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(target: EnumAdmissionTarget) {
        self.target = target
    }

    /// Decodes the frame at the cursor and moves the cursor past it. A cursor with fewer than
    /// `frameLength` bytes left answers `needMoreBytes` and is left where it was (RFC §synth-5-B).
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecAdmissionTarget {
        _ = try cursor.peekSlice(frameLength)
        let frame = CodecAdmissionTarget(
            target: try declaredEnumValue(EnumAdmissionTarget.fromUnderlying(cursor.peekInteger(UInt8.self, at: 0, .big)))
        )
        try cursor.advance(frameLength)
        return frame
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecAdmissionTargetSource` is written,
    /// with no copy into `CodecAdmissionTarget`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecAdmissionTargetSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame = [UInt8](repeating: 0, count: Self.frameLength)
        storeInteger(EnumAdmissionTarget.toUnderlying(source.target), into: &frame, at: 0, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
