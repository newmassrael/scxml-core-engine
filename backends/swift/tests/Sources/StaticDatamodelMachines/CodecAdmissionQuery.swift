// SCE-GENERATED — DO NOT EDIT
// source-hash: a00626e307333f09fe83fa11040122c123f8b70425784676323df1b2e73ae3b5
// source: codec_admission_query.scxml
// SCE-MAP: codec_admission_query.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The elements a value of `CodecAdmissionQuery` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecAdmissionQuery.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecAdmissionQuery`, which conforms itself.
public protocol CodecAdmissionQuerySource {
    /// What each entry of `exts` is presented as: a source of `CodecZenohValueEntry`, written by its encode.
    associatedtype Exts_Entry: CodecZenohValueEntrySource
    var kind: UInt8 { get }
    var exts: Lawful<BoundedList<Exts_Entry, CodecAdmissionQuery.ExtsBound>, CodecAdmissionQuery.ExtsLaw<Exts_Entry>> { get }
    var trailer: UInt8 { get }
}

/// The frame this codec lays on the wire: 3 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecAdmissionQuery: Equatable, Sendable, CodecAdmissionQuerySource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 2

    /// How many entries `exts` holds on the wire, as the document bounds it (docs/adr/0065 §6
    /// R2, R7): its type is held to it where a value of it is made.
    public enum ExtsBound: SceCountBound {
        public static let least = 1
        public static let most: Int? = 4
    }

    /// For the law of `exts` (docs/adr/0065 §6 R8): what each entry says of `after_shm`, read off any source of its codec.
    public enum ExtsAfterShmSaid<Entry: CodecZenohValueEntrySource>: SceSaid {
        public static func says(_ entry: Entry) -> Bool? {
            CodecZenohValueEntry.inputAfterShm(entry).map { $0 != 0 }
        }
    }

    /// For the law of `exts` (docs/adr/0065 §6 R8): whether an entry is of the kind 0x4, after which the next says `after_shm` set, read off any source of its codec.
    public enum ExtsAfterShmKind<Entry: CodecZenohValueEntrySource>: SceKind {
        public static func matches(_ entry: Entry) -> Bool {
            (chainIdentifier(entry.header) & 0x7F) == 0x4
        }
    }

    /// The law the entries of `exts` say the inputs it hands them by (docs/adr/0065 §6 R8),
    /// over any source of their codec: its type holds every entry to it where a value of it is made.
    public typealias ExtsLaw<Entry: CodecZenohValueEntrySource> = SceAfterKey<ExtsAfterShmSaid<Entry>, ExtsAfterShmKind<Entry>>

    /// The value presents each entry of `exts` as a value of its own codec.
    public typealias Exts_Entry = CodecZenohValueEntry

    /// The field at byte 0, big-endian.
    public var kind: UInt8 = 0

    /// Entries of `CodecZenohValueEntry`, one after another, at most 4: until one says it is the last. A frame
    /// with more is refused with `tooManyElements`, and a value with more is no value of its type.
    public var exts: Lawful<BoundedList<CodecZenohValueEntry, CodecAdmissionQuery.ExtsBound>, CodecAdmissionQuery.ExtsLaw<CodecZenohValueEntry>> = .init(defaultOf: .fewest(of: CodecZenohValueEntry()))

    /// The field at byte 2, big-endian.
    public var trailer: UInt8 = 0

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(kind: UInt8, exts: Lawful<BoundedList<Exts_Entry, CodecAdmissionQuery.ExtsBound>, CodecAdmissionQuery.ExtsLaw<Exts_Entry>>, trailer: UInt8) {
        self.kind = kind
        self.exts = exts
        self.trailer = trailer
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecAdmissionQuery {
        var reader = cursor
        let kind = try reader.readInteger(UInt8.self, .big)
        var _prev_exts_after_shm: UInt8 = 0
        var _walk = ChainWalk()
        var exts_items: [CodecZenohValueEntry] = []
        var exts_more = false
        for _ in 0..<4 {
            let _from = reader.position
            let entry = try CodecZenohValueEntry.decode(&reader, after_shm: _prev_exts_after_shm)
            try cursorAdmit(reader, Self.chainRulesExts, chainIdentifier(entry.header), from: _from, &_walk)
            exts_more = entry.Z
            exts_items.append(entry)
            _prev_exts_after_shm = ((chainIdentifier(entry.header) & 127) == 4) ? 1 : 0
            if !exts_more { break }
        }
        if exts_more && reader.remaining == 0 {
            throw CodecError.needMoreBytes
        }
        if exts_more {
            throw CodecError.tooManyElements
        }
        let exts = try Lawful<BoundedList<CodecZenohValueEntry, CodecAdmissionQuery.ExtsBound>, CodecAdmissionQuery.ExtsLaw<CodecZenohValueEntry>>(decoding: try BoundedList<CodecZenohValueEntry, CodecAdmissionQuery.ExtsBound>(decoding: exts_items), start: SceFixedStart())
        let trailer = try reader.readInteger(UInt8.self, .big)
        cursor = reader
        return CodecAdmissionQuery(kind: kind, exts: exts, trailer: trailer)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecAdmissionQuerySource` is written,
    /// with no copy into `CodecAdmissionQuery`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecAdmissionQuerySource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        appendInteger(source.kind, to: &frame, .big)
        var exts_entries = BytesSink()
        var exts_left = source.exts.count
        for entry in source.exts {
            exts_left -= 1
            try CodecZenohValueEntry.encodeSource(entry, into: &exts_entries, overrides: CodecZenohValueEntry.Overrides(headerZ: exts_left != 0))
        }
        frame += exts_entries.bytes
        appendInteger(source.trailer, to: &frame, .big)
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }

    /// The rules of the chain `exts` (docs/adr/0199): the identities it
    /// knows, whole and ascending, each the read of its body where a codec of
    /// the document reads it; the range of the carrier `header` an identity
    /// is read off, the bit that marks an entry mandatory, the value it
    /// reserves and the byte a body starts at.
    public static let chainRulesExts: ChainRules = {
        var known: [KnownIdentity] = []
        known.append(KnownIdentity(id: 0x4, refuseRepeat: false, body: nil))
        known.append(KnownIdentity(id: 0x43, refuseRepeat: true, body: nil))
        return ChainRules(
            site: ChainSite("codec_admission_query", "exts"), known: known, idShift: 0, idMask: 0x7f,
            mandatoryMask: 0x10, reservedMask: 0x0,
            reservedBits: 0x0, bodyAt: 1)
    }()

    /// A participant's read of a frame (docs/adr/0173 decision 5,
    /// docs/adr/0229): the decode, each chain that states which entries it
    /// admits judged by `admissionSet`, the document's rules where it is
    /// `nil`, a chain of a body it holds among them. An entry the set refuses
    /// ends the read with `CodecError.chainEntryRefused`, and is
    /// `refusedEntry`, which is `nil` where the read refused none.
    public static func decodeAdmitting(_ cursor: inout SceCursor, admissionSet: AdmissionSet?, refusedEntry: inout RefusedEntry?) throws(CodecError) -> CodecAdmissionQuery {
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
    /// `exts`: an identity this build of the chain knows (docs/adr/0199, D3).
    public static func chainShowsExts(_ entry: CodecZenohValueEntry) -> Bool {
        chainKnows(chainRulesExts, chainIdentity(chainRulesExts, chainIdentifier(entry.header)))
    }

    /// The entries of the chain `exts` the value holds, in the order the
    /// frame holds them.
    public func chainEntriesExts() -> [CodecZenohValueEntry] {
        Array(exts)
    }

    /// The entry the value keeps in `shm` (docs/adr/0180, D6): the last
    /// entry of the identity 0x4 the chain `exts` holds, `nil` where it
    /// holds none or where this build of the chain does not know the identity.
    public func keptShm() -> CodecZenohValueEntry? {
        guard chainKnows(Self.chainRulesExts, 0x4) else { return nil }
        return chainEntriesExts().last(where: { chainIdentity(Self.chainRulesExts, chainIdentifier($0.header)) == 0x4 })
    }

    /// The entry the value keeps in `value` (docs/adr/0180, D6): the last
    /// entry of the identity 0x43 the chain `exts` holds, `nil` where it
    /// holds none or where this build of the chain does not know the identity.
    public func keptValue() -> CodecZenohValueEntry? {
        guard chainKnows(Self.chainRulesExts, 0x43) else { return nil }
        return chainEntriesExts().last(where: { chainIdentity(Self.chainRulesExts, chainIdentifier($0.header)) == 0x43 })
    }
}
