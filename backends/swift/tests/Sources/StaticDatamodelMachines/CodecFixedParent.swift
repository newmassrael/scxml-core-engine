// SCE-GENERATED — DO NOT EDIT
// source-hash: 17b7d1a0c5357a4b171ad6dc446b37ccccb08dd7cb43a11b1c6e4064b0a9c551
// source: codec_fixed_parent.scxml
// SCE-MAP: codec_fixed_parent.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The arm of `CodecFixedParent`'s variant a value holds, each arm's body a source of the arm's
/// codec (docs/adr/0058 §1): a host's type is written with no copy into the arm's own value. The
/// tag is no member: the encode derives it from the arm, and the catch-all holds the tag no arm
/// names.
public enum CodecFixedParentArms<A0: CodecFixedSource, A1: CodecFixedOtherSource> {
    case codecFixed(A0)
    case codecFixedOther(A1)

    /// The tag of the arm this is: the one the document gives a named arm, and the one the
    /// catch-all holds. It is the tag the encode writes, or the one a caller hands the decode of a
    /// variant whose frame carries none.
    public var tag: UInt8 {
        switch self {
        case .codecFixed: return 0x0
        case .codecFixedOther: return 0x1
        }
    }
}

extension CodecFixedParentArms: Equatable where A0: Equatable, A1: Equatable {}

extension CodecFixedParentArms: Sendable where A0: Sendable, A1: Sendable {}

/// The arm a value of `CodecFixedParent` holds, each arm the value of its own codec.
public typealias CodecFixedParentVariant = CodecFixedParentArms<CodecFixed, CodecFixedOther>

/// The elements a value of `CodecFixedParent` presents, each a read-only property in the order the
/// document declares them (docs/adr/0058 §1, docs/adr/0081 §1): what
/// `CodecFixedParent.encodeSource(_:into:)` writes a frame from. A type of the host's own that
/// declares them is written with no copy into `CodecFixedParent`, which conforms itself.
public protocol CodecFixedParentSource {
    /// What the body of the arm `codecFixed` is presented as: a source of `CodecFixed`, written by its encode.
    associatedtype CodecFixed_Arm: CodecFixedSource
    /// What the body of the arm `codecFixedOther` is presented as: a source of `CodecFixedOther`, written by its encode.
    associatedtype CodecFixedOther_Arm: CodecFixedOtherSource
    var body: CodecFixedParentArms<CodecFixed_Arm, CodecFixedOther_Arm> { get }
}

/// What `CodecFixedParent.dispatch(_:_:)` hands the arm a frame's tag names to (docs/adr/0202):
/// one method per arm, handed the body its decode read whole. What the method answers is what the
/// dispatch answers.
public protocol CodecFixedParentVisitor {
    /// What each method answers.
    associatedtype Out
    /// The body of the arm `codecFixed`.
    mutating func visitCodecFixed(_ body: CodecFixed) -> Out
    /// The body of the arm `codecFixedOther`.
    mutating func visitCodecFixedOther(_ body: CodecFixedOther) -> Out
}

/// The frame this codec lays on the wire: 1 field(s) of integers, each at its
/// byte offset and in its byte order. A value, so a host that reads one holds a copy.
public struct CodecFixedParent: Equatable, Sendable, CodecFixedParentSource {
    /// The fewest bytes a frame can have: its frame is read field by field, and a variable-length
    /// integer or a field of bytes may take more.
    public static let frameLength = Swift.min(CodecFixed.frameLength, CodecFixedOther.frameLength)

    /// The value presents the body of the arm `codecFixed` as a value of its own codec.
    public typealias CodecFixed_Arm = CodecFixed

    /// The value presents the body of the arm `codecFixedOther` as a value of its own codec.
    public typealias CodecFixedOther_Arm = CodecFixedOther

    /// The arm the tag selects, whose struct holds the rest of the frame. The tag is the field it was
    /// read from; an encode writes that field as it stands, and the arm after it, so the two are
    /// kept in step by whoever holds the value.
    public var body: CodecFixedParentVariant = .codecFixed(CodecFixed())

    /// A frame of zeros, but for the bits a flag's `value` sets: what a holder that has read no
    /// frame yet holds, as a validator that composes this codec does until it is given one.
    public init() {}

    public init(body: CodecFixedParentArms<CodecFixed_Arm, CodecFixedOther_Arm>) {
        self.body = body
    }

    /// Decodes the frame at the cursor and moves the cursor past it. The frame is read field by
    /// field through a copy of the cursor, which replaces it only when the whole frame was read: a
    /// frame that is short, or says more than it holds, answers `needMoreBytes`, and a variable-
    /// length integer wider than its type `vleWidthOverflow`, and either leaves the cursor where
    /// it was. A count the wire states is clamped and then added to, so a huge one wraps negative
    /// and is refused like any other count past the end, and is no trap.
    public static func decode(_ cursor: inout SceCursor) throws(CodecError) -> CodecFixedParent {
        var reader = cursor
        let body: CodecFixedParentVariant
        let body_tag = try (reader.peekInteger(UInt8.self, at: 0, .big) >> 0) & 0x1
        switch body_tag {
        case 0x0:
            body = .codecFixed(try CodecFixed.decode(&reader))
        default:
            body = .codecFixedOther(try CodecFixedOther.decode(&reader))
        }
        cursor = reader
        return CodecFixedParent(body: body)
    }

    /// Reads the frame at the cursor as the arm its tag names and hands that arm's body to the
    /// arm's method of `visitor` (docs/adr/0202): what it answers is the answer. The cursor moves
    /// past the frame where the arm's body was decoded whole; a frame the arm's decode refuses
    /// throws the `CodecError` that refused it, no method is handed it, and the cursor stays where
    /// the frame starts.
    public static func dispatch<V: CodecFixedParentVisitor>(_ cursor: inout SceCursor, _ visitor: inout V) throws(CodecError) -> V.Out {
        let reader = cursor
        let body_tag = try (reader.peekInteger(UInt8.self, at: 0, .big) >> 0) & 0x1
        switch body_tag {
        case 0x0:
            return visitor.visitCodecFixed(try CodecFixed.decode(&cursor))
        default:
            return visitor.visitCodecFixedOther(try CodecFixedOther.decode(&cursor))
        }
    }

    /// Writes the frame of `source` to `sink` in one write, printed from the codec's encode plan
    /// (docs/adr/0081): any type that presents the elements of `CodecFixedParentSource` is written,
    /// with no copy into `CodecFixedParent`, and every other element of the frame is derived from
    /// them. It refuses
    /// nothing. A bounded sink that cannot hold all of the frame answers
    /// `bufferOverflow` and holds none of it.
    public static func encodeSource<Source: CodecFixedParentSource, Sink: SceSink>(_ source: Source, into sink: inout Sink) throws(CodecError) {
        var frame: [UInt8] = []
        var body_arm = BytesSink()
        switch source.body {
        case .codecFixed(let arm):
            try CodecFixed.encodeSource(arm, into: &body_arm)
        case .codecFixedOther(let arm):
            try CodecFixedOther.encodeSource(arm, into: &body_arm)
        }
        frame += body_arm.bytes
        try sink.writeBytes(frame)
    }

    /// Writes the frame of this value to `sink`: `encodeSource` of itself.
    public func encode<Sink: SceSink>(into sink: inout Sink) throws(CodecError) {
        try Self.encodeSource(self, into: &sink)
    }
}
