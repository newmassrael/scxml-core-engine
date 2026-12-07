// SCE-GENERATED — DO NOT EDIT
// source-hash: 0d960174dbd17481985e597c84544e775bfe073b920715ad706ad53c4576af69
// source: codec_quic_varint_positions.scxml
// SCE-MAP: codec_quic_varint_positions.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The arm of `CodecQuicVarintPositions`'s variant a value holds, each arm's body a source of the arm's
/// codec (docs/adr/0058 §1): a host's type is written with no copy into the arm's own value. The
/// tag is no member: the encode derives it from the arm, and the catch-all holds the tag no arm
/// names.
public enum CodecQuicVarintPositionsArms<A0: CodecVariantSessionOpenSource, A1: CodecVariantSessionCloseSource, D: CodecVariantSessionCloseSource> {
    case codecVariantSessionOpen(A0)
    case codecVariantSessionClose(A1)
    case `default`(tag: CodecQuicVarintPositionsUnknownTag, body: D)

    /// The tag of the arm this is: the one the document gives a named arm, and the one the
    /// catch-all holds. It is the tag the encode writes, or the one a caller hands the decode of a
    /// variant whose frame carries none.
    public var tag: UInt32 {
        switch self {
        case .codecVariantSessionOpen: return 0x1
        case .codecVariantSessionClose: return 0x4000
        case .default(let tag, _): return tag.value
        }
    }
}

extension CodecQuicVarintPositionsArms: Equatable where A0: Equatable, A1: Equatable, D: Equatable {}

extension CodecQuicVarintPositionsArms: Sendable where A0: Sendable, A1: Sendable, D: Sendable {}

/// The arm a value of `CodecQuicVarintPositions` holds, each arm the value of its own codec.
public typealias CodecQuicVarintPositionsVariant = CodecQuicVarintPositionsArms<CodecVariantSessionOpen, CodecVariantSessionClose, CodecVariantSessionClose>

/// The tag the catch-all arm of `CodecQuicVarintPositions` holds (docs/adr/0065 §6 R3): one no arm names. The failable initializer is the one door, so a
/// catch-all written is read back as the catch-all, and its encode refuses nothing.
public struct CodecQuicVarintPositionsUnknownTag: Equatable, Hashable, Sendable {
    /// The tag.
    public let value: UInt32

    /// The tag `value`, or `nil` where an arm names it.
    public init?(_ value: UInt32) {
        guard Self.admits(value) else { return nil }
        self.value = value
    }

    /// A tag the decode read where no arm names one, or the least one the catch-all admits.
    fileprivate init(admitted value: UInt32) {
        self.value = value
    }

    /// Whether the catch-all may hold `value`.
    public static func admits(_ value: UInt32) -> Bool {
        switch value {
        case 0x1, 0x4000: return false
        default: return true
        }
    }
}

/// The elements a value of `CodecQuicVarintPositions` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecQuicVarintPositions.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecQuicVarintPositions`, which conforms itself.
public protocol CodecQuicVarintPositionsSource {
    /// What `inner` is presented as: a source of `CodecRepeatElem`, written by its encode.
    associatedtype Inner_Source: CodecRepeatElemSource
    /// What each entry of `items` is presented as: a source of `CodecRepeatElem`, written by its encode.
    associatedtype Items_Entry: CodecRepeatElemSource
    /// What the body of the arm `codecVariantSessionOpen` is presented as: a source of `CodecVariantSessionOpen`, written by its encode.
    associatedtype CodecVariantSessionOpen_Arm: CodecVariantSessionOpenSource
    /// What the body of the arm `codecVariantSessionClose` is presented as: a source of `CodecVariantSessionClose`, written by its encode.
    associatedtype CodecVariantSessionClose_Arm: CodecVariantSessionCloseSource
    /// What the body of the arm `codecVariantSessionClose` is presented as: a source of `CodecVariantSessionClose`, written by its encode.
    associatedtype Default_Arm: CodecVariantSessionCloseSource
    var offset: UInt64 { get }
    var payload: BoundedBytes<CodecQuicVarintPositions.PayloadBound> { get }
    var items: BoundedList<Items_Entry, CodecQuicVarintPositions.ItemsBound> { get }
    var inner: Inner_Source { get }
    var body: CodecQuicVarintPositionsArms<CodecVariantSessionOpen_Arm, CodecVariantSessionClose_Arm, Default_Arm> { get }
}

/// The frame this codec lays on the wire: 9 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecQuicVarintPositions: Equatable, Sendable, CodecQuicVarintPositionsSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 5 + CodecRepeatElem.frameLength + Swift.min(CodecVariantSessionOpen.frameLength, CodecVariantSessionClose.frameLength)

    /// How many bytes `payload` holds on the wire, as the document bounds it (docs/adr/0065 §6
    /// R1): its type is held to it where a value of it is made.
    public enum PayloadBound: SceByteBound {
        public static let least = 0
        public static let most: Int? = 100
    }

    /// How many entries `items` holds on the wire, as the document bounds it (docs/adr/0065 §6
    /// R2, R7): its type is held to it where a value of it is made.
    public enum ItemsBound: SceCountBound {
        public static let least = 0
        public static let most: Int? = 4
    }

    /// The value presents `inner` as a value of its own codec.
    public typealias Inner_Source = CodecRepeatElem

    /// The value presents each entry of `items` as a value of its own codec.
    public typealias Items_Entry = CodecRepeatElem

    /// The value presents the body of the arm `codecVariantSessionOpen` as a value of its own codec.
    public typealias CodecVariantSessionOpen_Arm = CodecVariantSessionOpen

    /// The value presents the body of the arm `codecVariantSessionClose` as a value of its own codec.
    public typealias CodecVariantSessionClose_Arm = CodecVariantSessionClose

    /// The value presents the body of the arm `codecVariantSessionClose` as a value of its own codec.
    public typealias Default_Arm = CodecVariantSessionClose

    /// A QUIC variable-length integer (RFC 9000 §16): one, two, four or eight bytes, the length in
    /// the two highest bits of the first byte, written in the shortest that holds the value.
    public var offset: UInt64 = 0

    /// The bytes, as many as `payload_len` says, as many as the document's `max-size` admits: a frame that says
    /// more is refused with `lengthOutOfRange`, and a value with more is no value of its type; the encode derives what it says.
    public var payload: BoundedBytes<CodecQuicVarintPositions.PayloadBound> = .fewest

    /// As many entries as `count` says, each a `CodecRepeatElem`, as many as the document's
    /// `max-count` admits: a frame that says more is refused with `tooManyElements`, and a value
    /// with more is no value of its type; the encode derives the count.
    public var items: BoundedList<CodecRepeatElem, CodecQuicVarintPositions.ItemsBound> = .fewest(of: CodecRepeatElem())

    /// A `CodecRepeatElem` laid in place: it has no bytes of its own, the frame holds its fields
    /// where this field stands, read from as many bytes as the document says an earlier field gives it, of which it need not take all.
    public var inner: CodecRepeatElem = CodecRepeatElem()

    /// The arm the tag selects, whose struct holds the rest of the frame. The tag is the field it was
    /// read from; an encode writes that field as it stands, and the arm after it, so the two are
    /// kept in step by whoever holds the value.
    public var body: CodecQuicVarintPositionsVariant = .codecVariantSessionClose(CodecVariantSessionClose())

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(offset: UInt64, payload: BoundedBytes<CodecQuicVarintPositions.PayloadBound>, items: BoundedList<Items_Entry, CodecQuicVarintPositions.ItemsBound>, inner: Inner_Source, body: CodecQuicVarintPositionsArms<CodecVariantSessionOpen_Arm, CodecVariantSessionClose_Arm, Default_Arm>) {
        self.offset = offset
        self.payload = payload
        self.items = items
        self.inner = inner
        self.body = body
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecQuicVarintPositions {
        var reader = cursor
        let offset = try reader.readQuicVarint(UInt64.self)
        let payload_len = try reader.readQuicVarint(UInt16.self)
        if payload_len > 100 {
            throw CodecError.lengthOutOfRange
        }
        let payload = try BoundedBytes<CodecQuicVarintPositions.PayloadBound>(decoding: Array(try reader.readSlice(Int(clamping: payload_len))))
        let count = try reader.readQuicVarint(UInt8.self)
        if count > 4 {
            throw CodecError.tooManyElements
        }
        var items_items: [CodecRepeatElem] = []
        for _ in 0..<Int(clamping: count) {
            items_items.append(try CodecRepeatElem.decode(&reader))
        }
        let items = try BoundedList<CodecRepeatElem, CodecQuicVarintPositions.ItemsBound>(decoding: items_items)
        let inner_len = try reader.readQuicVarint(UInt32.self)
        let inner_inner_length = Int(clamping: inner_len)
        var inner_inner = SceCursor(Array(try reader.peekSlice(inner_inner_length)))
        let inner = try CodecRepeatElem.decode(&inner_inner)
        try reader.advance(inner_inner_length)
        let kind = try reader.readQuicVarint(UInt32.self)
        let body: CodecQuicVarintPositionsVariant
        let body_tag = kind
        switch body_tag {
        case 0x1:
            body = .codecVariantSessionOpen(try CodecVariantSessionOpen.decode(&reader))
        case 0x4000:
            body = .codecVariantSessionClose(try CodecVariantSessionClose.decode(&reader))
        default:
            body = .default(tag: CodecQuicVarintPositionsUnknownTag(admitted: body_tag), body: try CodecVariantSessionClose.decode(&reader))
        }
        cursor = reader
        return CodecQuicVarintPositions(offset: offset, payload: payload, items: items, inner: inner, body: body)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecQuicVarintPositionsSource` is written,
    /// with no copy into `CodecQuicVarintPositions`, and every other element of the frame is derived from
    /// them. A value the encoding cannot carry is refused before the first
    /// byte is written, with the `CodecError` the codec's totality names. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecQuicVarintPositionsSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        let payload_len_derived: UInt16 = UInt16(source.payload.byteCount)
        let count_derived: UInt8 = UInt8(source.items.count)
        let kind_derived: UInt32 = UInt32(truncatingIfNeeded: source.body.tag)
        var inner_piece = BytesSink()
        try CodecRepeatElem.encodeSource(source.inner, into: &inner_piece)
        let inner_bytes = inner_piece.bytes
        if inner_bytes.count > 0xFFFFFFFF { throw CodecError.lengthOutOfRange }
        let inner_len_derived: UInt32 = UInt32(inner_bytes.count)
        if source.offset > 0x3FFFFFFFFFFFFFFF { throw CodecError.vleWidthOverflow }
        var frame: [UInt8] = []
        try appendQuicVarint(source.offset, to: &frame)
        try appendQuicVarint(payload_len_derived, to: &frame)
        source.payload.append(to: &frame)
        try appendQuicVarint(count_derived, to: &frame)
        var items_entries = BytesSink()
        for entry in source.items {
            try CodecRepeatElem.encodeSource(entry, into: &items_entries)
        }
        frame += items_entries.bytes
        try appendQuicVarint(inner_len_derived, to: &frame)
        frame += inner_bytes
        try appendQuicVarint(kind_derived, to: &frame)
        var body_arm = BytesSink()
        switch source.body {
        case .codecVariantSessionOpen(let arm):
            try CodecVariantSessionOpen.encodeSource(arm, into: &body_arm)
        case .codecVariantSessionClose(let arm):
            try CodecVariantSessionClose.encodeSource(arm, into: &body_arm)
        case .default(_, let arm):
            try CodecVariantSessionClose.encodeSource(arm, into: &body_arm)
        }
        frame += body_arm.bytes
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
