// SCE-GENERATED — DO NOT EDIT
// source-hash: bd5b6756225cb9c6cc01b06bd86a0cb13a3fb82ef33a8fd4363b9ff756a61df4
// source: codec_chain_admit.scxml
// SCE-MAP: codec_chain_admit.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecChainAdmit` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecChainAdmit.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecChainAdmit`, which conforms itself.
public protocol CodecChainAdmitSource {
    /// What each entry of `extensions` is presented as: a source of `CodecChainAdmitEntry`, written by its encode.
    associatedtype Extensions_Entry: CodecChainAdmitEntrySource
    var kind: UInt8 { get }
    var extensions: BoundedList<Extensions_Entry, CodecChainAdmit.ExtensionsBound> { get }
    var trailer: UInt8 { get }
}

/// The frame this codec lays on the wire: 3 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecChainAdmit: Equatable, Sendable, CodecChainAdmitSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 2

    /// How many entries `extensions` holds on the wire, as the document bounds it (docs/adr/0065 §6
    /// R2, R7): its type is held to it where a value of it is made.
    public enum ExtensionsBound: SceCountBound {
        public static let least = 1
        public static let most: Int? = 4
    }

    /// The value presents each entry of `extensions` as a value of its own codec.
    public typealias Extensions_Entry = CodecChainAdmitEntry

    /// The field at byte 0, big-endian.
    public var kind: UInt8 = 0

    /// Entries of `CodecChainAdmitEntry`, one after another, at most 4: until one says it is the last. A frame
    /// with more is refused with `tooManyElements`, and a value with more is no value of its type.
    public var extensions: BoundedList<CodecChainAdmitEntry, CodecChainAdmit.ExtensionsBound> = .fewest(of: CodecChainAdmitEntry())

    /// The field at byte 2, big-endian.
    public var trailer: UInt8 = 0

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(kind: UInt8, extensions: BoundedList<Extensions_Entry, CodecChainAdmit.ExtensionsBound>, trailer: UInt8) {
        self.kind = kind
        self.extensions = extensions
        self.trailer = trailer
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecChainAdmit {
        var reader = cursor
        let kind = try reader.readInteger(UInt8.self, .big)
        var _walk = ChainWalk()
        var extensions_items: [CodecChainAdmitEntry] = []
        var extensions_more = false
        for _ in 0..<4 {
            let _from = reader.position
            let entry = try CodecChainAdmitEntry.decode(&reader)
            try cursorAdmit(reader, Self.chainRulesExtensions, chainIdentifier(entry.header), from: _from, &_walk)
            extensions_more = entry.Z
            extensions_items.append(entry)
            if !extensions_more { break }
        }
        if extensions_more && reader.remaining == 0 {
            throw CodecError.needMoreBytes
        }
        if extensions_more {
            throw CodecError.tooManyElements
        }
        let extensions = try BoundedList<CodecChainAdmitEntry, CodecChainAdmit.ExtensionsBound>(decoding: extensions_items)
        let trailer = try reader.readInteger(UInt8.self, .big)
        cursor = reader
        return CodecChainAdmit(kind: kind, extensions: extensions, trailer: trailer)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecChainAdmitSource` is written,
    /// with no copy into `CodecChainAdmit`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecChainAdmitSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        appendInteger(source.kind, to: &frame, .big)
        var extensions_entries = BytesSink()
        var extensions_left = source.extensions.count
        for entry in source.extensions {
            extensions_left -= 1
            try CodecChainAdmitEntry.encodeSource(entry, into: &extensions_entries, overrides: CodecChainAdmitEntry.Overrides(headerZ: extensions_left != 0))
        }
        frame += extensions_entries.bytes
        appendInteger(source.trailer, to: &frame, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }

    /// The rules of the chain `extensions` (docs/adr/0199): the identities it
    /// knows, whole and ascending, each the read of its body where a codec of
    /// the document reads it; the range of the carrier `header` an identity
    /// is read off, the bit that marks an entry mandatory, the value it
    /// reserves and the byte a body starts at.
    public static let chainRulesExtensions: ChainRules = {
        var known: [KnownIdentity] = []
        known.append(KnownIdentity(id: 0x1, refuseRepeat: false, body: nil))
        known.append(KnownIdentity(id: 0x2, refuseRepeat: true, body: nil))
        return ChainRules(
            site: ChainSite("codec_chain_admit", "extensions"), known: known, idShift: 0, idMask: 0x7f,
            mandatoryMask: 0x10, reservedMask: 0x0,
            reservedBits: 0x0, bodyAt: 1)
    }()

    /// A participant's read of a frame (docs/adr/0173 decision 5,
    /// docs/adr/0229): the decode, each chain that states which entries it
    /// admits judged by `admissionSet`, the document's rules where it is
    /// `nil`, a chain of a body it holds among them. An entry the set refuses
    /// ends the read with `CodecError.chainEntryRefused`, and is
    /// `refusedEntry`, which is `nil` where the read refused none.
    public static func decodeAdmitting(_ cursor: inout SceCursor, admissionSet: AdmissionSet?, refusedEntry: inout RefusedEntry?) throws(CodecError) -> CodecChainAdmit {
        let _admission = Admission(admissionSet)
        let _held = cursor.admission
        cursor.admission = _admission
        defer {
            cursor.admission = _held
            refusedEntry = _admission.refused
        }
        return try decode(&cursor)
    }

    /// Whether a participant's read shows `entry`, an entry of the chain
    /// `extensions`: an identity this build of the chain knows (docs/adr/0199, D3).
    public static func chainShowsExtensions(_ entry: CodecChainAdmitEntry) -> Bool {
        chainKnows(chainRulesExtensions, chainIdentity(chainRulesExtensions, chainIdentifier(entry.header)))
    }

    /// The entries of the chain `extensions` the value holds, in the order the
    /// frame holds them.
    public func chainEntriesExtensions() -> [CodecChainAdmitEntry] {
        Array(extensions)
    }

    /// The entry the value keeps in `ext_one` (docs/adr/0180, D6): the last
    /// entry of the identity 0x1 the chain `extensions` holds, `nil` where it
    /// holds none or where this build of the chain does not know the identity.
    public func keptExtOne() -> CodecChainAdmitEntry? {
        guard chainKnows(Self.chainRulesExtensions, 0x1) else { return nil }
        return chainEntriesExtensions().last(where: { chainIdentity(Self.chainRulesExtensions, chainIdentifier($0.header)) == 0x1 })
    }

    /// The entry the value keeps in `ext_two` (docs/adr/0180, D6): the last
    /// entry of the identity 0x2 the chain `extensions` holds, `nil` where it
    /// holds none or where this build of the chain does not know the identity.
    public func keptExtTwo() -> CodecChainAdmitEntry? {
        guard chainKnows(Self.chainRulesExtensions, 0x2) else { return nil }
        return chainEntriesExtensions().last(where: { chainIdentity(Self.chainRulesExtensions, chainIdentifier($0.header)) == 0x2 })
    }
}
