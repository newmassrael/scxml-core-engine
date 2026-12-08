// SCE-GENERATED — DO NOT EDIT
// source-hash: 5e5c56b7259bf23d3cceb4c1ce195c825ecf96b477c92e7bff567607f8f5f3c4
// source: codec_fixed_sync.scxml
// SCE-MAP: codec_fixed_sync.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecFixedSync` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecFixedSync.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecFixedSync`, which conforms itself.
public protocol CodecFixedSyncSource {
}

/// The frame this codec lays on the wire: 2 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecFixedSync: Equatable, Sendable, CodecFixedSyncSource {
    /// The bytes of one frame.
    public static let frameLength = 3

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}


    /// Decodes the frame at the cursor and moves the cursor past it. A cursor with fewer than
    /// `frameLength` bytes left answers `needMoreBytes` and is left where it was (RFC §synth-5-B).
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecFixedSync {
        _ = try cursor.peekSlice(frameLength)
        let sync = try cursor.peekInteger(UInt16.self, at: 0, .big)
        if sync != 0xA55A { throw CodecError.fixedValueMismatch }
        let mode = try cursor.peekInteger(UInt8.self, at: 2, .big)
        if mode != 0x2 { throw CodecError.fixedValueMismatch }
        let frame = CodecFixedSync(
        )
        try cursor.advance(frameLength)
        return frame
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecFixedSyncSource` is written,
    /// with no copy into `CodecFixedSync`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecFixedSyncSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        let sync_derived: UInt16 = 0xA55A
        let mode_derived: UInt8 = 0x2
        var frame = [UInt8](repeating: 0, count: Self.frameLength)
        storeInteger(sync_derived, into: &frame, at: 0, .big)
        storeInteger(mode_derived, into: &frame, at: 2, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
