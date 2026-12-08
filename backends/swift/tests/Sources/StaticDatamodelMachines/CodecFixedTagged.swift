// SCE-GENERATED — DO NOT EDIT
// source-hash: e2896829e8c660a659106a646ebb415f9b867eccf75058cb6bd113b6a1467141
// source: codec_fixed_tagged.scxml
// SCE-MAP: codec_fixed_tagged.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The arm of `CodecFixedTagged`'s variant a value holds, each arm's body a source of the arm's
/// codec (docs/adr/0058 §1): a host's type is written with no copy into the arm's own value. The
/// tag is no member: the encode derives it from the arm, and the catch-all holds the tag no arm
/// names.
public enum CodecFixedTaggedArms<A0: CodecVariantSessionOpenSource, A1: CodecVariantSessionCloseSource, D: CodecVariantSessionCloseSource> {
    case codecVariantSessionOpen(A0)
    case codecVariantSessionClose(A1)
    case `default`(tag: CodecFixedTaggedUnknownTag, body: D)

    /// The tag of the arm this is: the one the document gives a named arm, and the one the
    /// catch-all holds. It is the tag the encode writes, or the one a caller hands the decode of a
    /// variant whose frame carries none.
    public var tag: UInt8 {
        switch self {
        case .codecVariantSessionOpen: return 0x1
        case .codecVariantSessionClose: return 0x2
        case .default(let tag, _): return tag.value
        }
    }
}

extension CodecFixedTaggedArms: Equatable where A0: Equatable, A1: Equatable, D: Equatable {}

extension CodecFixedTaggedArms: Sendable where A0: Sendable, A1: Sendable, D: Sendable {}

/// The arm a value of `CodecFixedTagged` holds, each arm the value of its own codec.
public typealias CodecFixedTaggedVariant = CodecFixedTaggedArms<CodecVariantSessionOpen, CodecVariantSessionClose, CodecVariantSessionClose>

/// The tag the catch-all arm of `CodecFixedTagged` holds (docs/adr/0065 §6 R3): one no arm names. The failable initializer is the one door, so a
/// catch-all written is read back as the catch-all, and its encode refuses nothing.
public struct CodecFixedTaggedUnknownTag: Equatable, Hashable, Sendable {
    /// The tag.
    public let value: UInt8

    /// The tag `value`, or `nil` where an arm names it.
    public init?(_ value: UInt8) {
        guard Self.admits(value) else { return nil }
        self.value = value
    }

    /// A tag the decode read where no arm names one, or the least one the catch-all admits.
    fileprivate init(admitted value: UInt8) {
        self.value = value
    }

    /// Whether the catch-all may hold `value`.
    public static func admits(_ value: UInt8) -> Bool {
        switch value {
        case 0x1...0x2: return false
        default: return true
        }
    }
}

/// The elements a value of `CodecFixedTagged` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecFixedTagged.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecFixedTagged`, which conforms itself.
public protocol CodecFixedTaggedSource {
    /// What the body of the arm `codecVariantSessionOpen` is presented as: a source of `CodecVariantSessionOpen`, written by its encode.
    associatedtype CodecVariantSessionOpen_Arm: CodecVariantSessionOpenSource
    /// What the body of the arm `codecVariantSessionClose` is presented as: a source of `CodecVariantSessionClose`, written by its encode.
    associatedtype CodecVariantSessionClose_Arm: CodecVariantSessionCloseSource
    /// What the body of the arm `codecVariantSessionClose` is presented as: a source of `CodecVariantSessionClose`, written by its encode.
    associatedtype Default_Arm: CodecVariantSessionCloseSource
    var body: CodecFixedTaggedArms<CodecVariantSessionOpen_Arm, CodecVariantSessionClose_Arm, Default_Arm> { get }
}

/// The frame this codec lays on the wire: 3 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecFixedTagged: Equatable, Sendable, CodecFixedTaggedSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = 2 + Swift.min(CodecVariantSessionOpen.frameLength, CodecVariantSessionClose.frameLength)

    /// The value presents the body of the arm `codecVariantSessionOpen` as a value of its own codec.
    public typealias CodecVariantSessionOpen_Arm = CodecVariantSessionOpen

    /// The value presents the body of the arm `codecVariantSessionClose` as a value of its own codec.
    public typealias CodecVariantSessionClose_Arm = CodecVariantSessionClose

    /// The value presents the body of the arm `codecVariantSessionClose` as a value of its own codec.
    public typealias Default_Arm = CodecVariantSessionClose

    /// The arm the tag selects, whose struct holds the rest of the frame. The tag is the field it was
    /// read from; an encode writes that field as it stands, and the arm after it, so the two are
    /// kept in step by whoever holds the value.
    public var body: CodecFixedTaggedVariant = .codecVariantSessionClose(CodecVariantSessionClose())

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(body: CodecFixedTaggedArms<CodecVariantSessionOpen_Arm, CodecVariantSessionClose_Arm, Default_Arm>) {
        self.body = body
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecFixedTagged {
        var reader = cursor
        let epoch = try reader.readVle(UInt16.self)
        if epoch != 0x12C { throw CodecError.fixedValueMismatch }
        let kind = try reader.readInteger(UInt8.self, .big)
        let body: CodecFixedTaggedVariant
        let body_tag = kind
        switch body_tag {
        case 0x1:
            body = .codecVariantSessionOpen(try CodecVariantSessionOpen.decode(&reader))
        case 0x2:
            body = .codecVariantSessionClose(try CodecVariantSessionClose.decode(&reader))
        default:
            body = .default(tag: CodecFixedTaggedUnknownTag(admitted: body_tag), body: try CodecVariantSessionClose.decode(&reader))
        }
        cursor = reader
        return CodecFixedTagged(body: body)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecFixedTaggedSource` is written,
    /// with no copy into `CodecFixedTagged`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecFixedTaggedSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        let kind_derived: UInt8 = UInt8(truncatingIfNeeded: source.body.tag)
        let epoch_derived: UInt16 = 0x12C
        var frame: [UInt8] = []
        appendVle(epoch_derived, to: &frame)
        appendInteger(kind_derived, to: &frame, .big)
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
