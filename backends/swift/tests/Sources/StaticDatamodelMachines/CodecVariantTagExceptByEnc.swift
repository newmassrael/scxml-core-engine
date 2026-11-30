// SCE-GENERATED — DO NOT EDIT
// source-hash: f596e16e2e22f3b220eef88c816a552fa4f32af949fc0eff8cc1fdcba99862e6
// source: codec_variant_tag_except_by_enc.scxml
// SCE-MAP: codec_variant_tag_except_by_enc.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The arm of `CodecVariantTagExceptByEnc`'s variant a value holds, each arm's body a source of the arm's
/// codec (docs/adr/0058 §1): a host's type is written with no copy into the arm's own value. The
/// tag is no member: the encode derives it from the arm, and the catch-all holds the tag no arm
/// names.
public enum CodecVariantTagExceptByEncArms<A0: CodecVariantTagExceptUnitSource, A1: CodecVariantTagExceptQosSource, A2: CodecVariantTagExceptTimestampSource, D: CodecVariantTagExceptUnitSource> {
    case codecVariantTagExceptUnit(A0)
    case codecVariantTagExceptQos(A1)
    case codecVariantTagExceptTimestamp(A2)
    case `default`(tag: CodecVariantTagExceptByEncUnknownTag, body: D)

    /// The tag of the arm this is: the one the document gives a named arm, and the one the
    /// catch-all holds. It is the tag the encode writes, or the one a caller hands the decode of a
    /// variant whose frame carries none.
    public var tag: UInt8 {
        switch self {
        case .codecVariantTagExceptUnit: return 0x0
        case .codecVariantTagExceptQos: return 0x1
        case .codecVariantTagExceptTimestamp: return 0x2
        case .default(let tag, _): return tag.value
        }
    }
}

extension CodecVariantTagExceptByEncArms: Equatable where A0: Equatable, A1: Equatable, A2: Equatable, D: Equatable {}

extension CodecVariantTagExceptByEncArms: Sendable where A0: Sendable, A1: Sendable, A2: Sendable, D: Sendable {}

/// The arm a value of `CodecVariantTagExceptByEnc` holds, each arm the value of its own codec.
public typealias CodecVariantTagExceptByEncVariant = CodecVariantTagExceptByEncArms<CodecVariantTagExceptUnit, CodecVariantTagExceptQos, CodecVariantTagExceptTimestamp, CodecVariantTagExceptUnit>

/// The tag the catch-all arm of `CodecVariantTagExceptByEnc` holds (docs/adr/0065 §6 R3): one no arm names. The failable initializer is the one door, so a
/// catch-all written is read back as the catch-all, and its encode refuses nothing.
public struct CodecVariantTagExceptByEncUnknownTag: Equatable, Hashable, Sendable {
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
        case 0x0...0x2: return false
        default: return true
        }
    }
}

/// The elements a value of `CodecVariantTagExceptByEnc` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecVariantTagExceptByEnc.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecVariantTagExceptByEnc`, which conforms itself.
public protocol CodecVariantTagExceptByEncSource {
    /// What the body of the arm `codecVariantTagExceptUnit` is presented as: a source of `CodecVariantTagExceptUnit`, written by its encode.
    associatedtype CodecVariantTagExceptUnit_Arm: CodecVariantTagExceptUnitSource
    /// What the body of the arm `codecVariantTagExceptQos` is presented as: a source of `CodecVariantTagExceptQos`, written by its encode.
    associatedtype CodecVariantTagExceptQos_Arm: CodecVariantTagExceptQosSource
    /// What the body of the arm `codecVariantTagExceptTimestamp` is presented as: a source of `CodecVariantTagExceptTimestamp`, written by its encode.
    associatedtype CodecVariantTagExceptTimestamp_Arm: CodecVariantTagExceptTimestampSource
    /// What the body of the arm `codecVariantTagExceptUnit` is presented as: a source of `CodecVariantTagExceptUnit`, written by its encode.
    associatedtype Default_Arm: CodecVariantTagExceptUnitSource
    var body: CodecVariantTagExceptByEncArms<CodecVariantTagExceptUnit_Arm, CodecVariantTagExceptQos_Arm, CodecVariantTagExceptTimestamp_Arm, Default_Arm> { get }
}

/// The frame this codec lays on the wire: 1 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecVariantTagExceptByEnc: Equatable, Sendable, CodecVariantTagExceptByEncSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = Swift.min(CodecVariantTagExceptUnit.frameLength, CodecVariantTagExceptQos.frameLength, CodecVariantTagExceptTimestamp.frameLength)

    /// The value presents the body of the arm `codecVariantTagExceptUnit` as a value of its own codec.
    public typealias CodecVariantTagExceptUnit_Arm = CodecVariantTagExceptUnit

    /// The value presents the body of the arm `codecVariantTagExceptQos` as a value of its own codec.
    public typealias CodecVariantTagExceptQos_Arm = CodecVariantTagExceptQos

    /// The value presents the body of the arm `codecVariantTagExceptTimestamp` as a value of its own codec.
    public typealias CodecVariantTagExceptTimestamp_Arm = CodecVariantTagExceptTimestamp

    /// The value presents the body of the arm `codecVariantTagExceptUnit` as a value of its own codec.
    public typealias Default_Arm = CodecVariantTagExceptUnit

    /// The arm the tag selects, whose struct holds the rest of the frame. The tag is the field it was
    /// read from; an encode writes that field as it stands, and the arm after it, so the two are
    /// kept in step by whoever holds the value.
    public var body: CodecVariantTagExceptByEncVariant = .codecVariantTagExceptUnit(CodecVariantTagExceptUnit())

    /// The tag of the arm this value holds: the one a decode is given to read it back, which a
    /// holder that stores the bytes (a broadcast log) stores beside them. A frame carries none, so
    /// the arm that is held is what says it.
    public var tag: UInt8 {
        switch body {
        case .codecVariantTagExceptUnit: return 0x0
        case .codecVariantTagExceptQos: return 0x1
        case .codecVariantTagExceptTimestamp: return 0x2
        case .default(let held, _): return held.value
        }
    }

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(body: CodecVariantTagExceptByEncArms<CodecVariantTagExceptUnit_Arm, CodecVariantTagExceptQos_Arm, CodecVariantTagExceptTimestamp_Arm, Default_Arm>) {
        self.body = body
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor, tag: UInt8) throws(CodecError) -> CodecVariantTagExceptByEnc {
        var reader = cursor
        let body: CodecVariantTagExceptByEncVariant
        let body_tag = tag
        switch body_tag {
        case 0x0:
            body = .codecVariantTagExceptUnit(try CodecVariantTagExceptUnit.decode(&reader))
        case 0x1:
            body = .codecVariantTagExceptQos(try CodecVariantTagExceptQos.decode(&reader))
        case 0x2:
            body = .codecVariantTagExceptTimestamp(try CodecVariantTagExceptTimestamp.decode(&reader))
        default:
            body = .default(tag: CodecVariantTagExceptByEncUnknownTag(admitted: body_tag), body: try CodecVariantTagExceptUnit.decode(&reader))
        }
        cursor = reader
        return CodecVariantTagExceptByEnc(body: body)
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecVariantTagExceptByEncSource` is written,
    /// with no copy into `CodecVariantTagExceptByEnc`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecVariantTagExceptByEncSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        var body_arm = BytesSink()
        switch source.body {
        case .codecVariantTagExceptUnit(let arm):
            try CodecVariantTagExceptUnit.encodeSource(arm, into: &body_arm)
        case .codecVariantTagExceptQos(let arm):
            try CodecVariantTagExceptQos.encodeSource(arm, into: &body_arm)
        case .codecVariantTagExceptTimestamp(let arm):
            try CodecVariantTagExceptTimestamp.encodeSource(arm, into: &body_arm)
        case .default(_, let arm):
            try CodecVariantTagExceptUnit.encodeSource(arm, into: &body_arm)
        }
        frame += body_arm.bytes
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
