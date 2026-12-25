// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The cursor, the sink and the typed errors of code generated from `sce:kind="codec"` documents.
// Siblings: `codec.SceCursor`, `codec.SceSink` (Go, `backends/go/forge-runtime/codec/codec.go`) and
// `SceCursor`, `SceSink`, `CodecError` (Rust, `backends/rust/forge-runtime/src/codec.rs`). The
// contract is RFC §synth-5-B: a decode of a truncated input never aborts, it answers
// "need more bytes" and leaves the cursor where it was, and an encode into a bounded sink that is
// too small answers "buffer overflow" and writes nothing.
//
// Every kind a decode is refused with is declared, under the name `CodecFailure::runtime_name` of
// `sce-build/src/forge/codec_failure.rs` spells for Swift, so that every runtime holds one
// vocabulary of them (docs/adr/0099, amendment of 2026-11-16); a kind this runtime never raises
// (`capacityExceeded`) says so where it is declared. An encode-side error is added with the feature
// that raises it (a bounded sink, a presence condition), so that none of those is one nothing can
// return.

/// What a generated codec refuses to do, as a value a caller can match.
public enum CodecError: Error, Equatable, Sendable {
    /// A decode found fewer bytes than the frame needs. The caller resumes after appending more.
    case needMoreBytes
    /// An encode would write past the capacity of a bounded sink.
    case bufferOverflow
    /// A variable-length integer's continuation chain names a value wider than the type that holds
    /// it (`codec/vle-width-overflow`).
    case vleWidthOverflow
    /// A byte string's length is outside the bound its field declares (`sce:max-size`, and what
    /// its length field can say after its `sce:length-arith`): on a decode, the length the frame
    /// says, judged before the frame's own length so that such a frame is refused and never waited
    /// on; on an encode, the length of the value, refused before the first byte is written.
    case lengthOutOfRange
    /// A list's count is past the bound its field declares (`sce:max-count`): on a decode, the
    /// count the frame says, or an entry past it in a list read to the end of the frame, refused
    /// before that entry is read; on an encode, the entries of the value, refused before the
    /// first byte is written.
    case tooManyElements
    /// The bytes a text field holds are not well-formed UTF-8: a decode refuses the frame and
    /// consumes nothing.
    case invalidUtf8
    /// A field typed by a closed enum holds a number none of the enum's variants declares: the
    /// number is not a value of that type, so a decode refuses the frame and consumes nothing. An
    /// open enum holds every number its carrier does and never answers this.
    case undeclaredEnumValue
    /// A value inside its field's bound and past the capacity a deployment gave the container that
    /// stores it (docs/adr/0077 §7). A Swift array grows, so no decode of this runtime throws it: it
    /// is declared so that every runtime holds one vocabulary of the kinds a decode is refused with
    /// (docs/adr/0099, amendment of 2026-11-16).
    case capacityExceeded
    /// A variant's tag names an arm this build leaves out (`<sce:arm feature=>`, docs/adr/0072):
    /// the document knows the body, and this build does not take it, so the frame is refused and is
    /// not read as another arm.
    case variantArmNotBuilt
    /// A frame holds another value than the one its document fixes (`fixed` on a flag,
    /// `sce:fixed` on a field; docs/adr/0100 §3): it is no frame of the codec. The decode throws it
    /// where it reads the element; no value holds the element, and the encode writes the fixed value
    /// whatever its source presents.
    case fixedValueMismatch
    /// An encode was handed a field that is present where the flag input that gates it says it is not,
    /// or absent where the input says it is: the value and the input contradict each other, so no
    /// frame is written.
    case presentIfMismatch
    /// Two things a value says of one number disagree: two fields that each say one flag of a
    /// carrier, one present and the other absent, or two byte strings that share one length and
    /// differ in it. No frame says both, so no frame is written (docs/adr/0065 §2).
    case inconsistentSource
    /// A CBOR codec read an item that is not well-formed (RFC 8949 Appendix F: a reserved head, a
    /// break code where an item stands, a two-byte simple value below 32), or one of indefinite
    /// length, which the codec's profile of definite lengths does not hold (`Cbor`, docs/adr/0101
    /// §3.1).
    case cborMalformed
    /// A CBOR codec read an item of a major type, a simple value or a tag the type at that place
    /// does not take: a text where a number stands, a negative integer where an unsigned type
    /// stands, `null` where no list's optional element stands, a tagged item, a top-level key that
    /// is not an unsigned integer, a record's or a union's key that is not a text.
    case cborWrongType
    /// A CBOR map held one of its declared keys twice (RFC 8949 §5.6).
    case cborDuplicateKey
    /// A CBOR union's one key names none of its cases.
    case cborUnknownVariant
    /// A CBOR union's map held no entry, or more than one.
    case cborUnionEntries
    /// The map lacks an entry of a bare type, one that is not `optional<T>`.
    case cborRequiredKeyMissing
    /// A byte string is not its entry's exact `sce:length`: on a decode, the length the map says; on
    /// an encode, the length of the value.
    case cborWrongLength
    /// The value of a key the codec does not declare nests deeper than `Cbor.maxSkipDepth`.
    case cborTooDeep
    /// A value does not fit its entry's type or `sce:max-size`: on a decode, the number or the length
    /// the map says; on an encode, the value, refused before the first byte is written.
    case cborOutOfRange
    /// A `sce:encoding="content-line"` codec (SCE_FORGE.md §4.6.4) read a line, a parameter or an
    /// `END:` the grammar does not admit.
    case lineMalformed
    /// A content-line component lacked a property or parameter of a bare type, one that is not
    /// `optional<T>`; on an encode, a parameter was given without the property it belongs to.
    case lineRequiredMissing
    /// A content-line property that holds one value occurred twice, a parameter was given twice in
    /// one line, or a list passed its `sce:max-count`.
    case lineTooMany
    /// A content-line value passed its `sce:max-size`.
    case lineTooLong
    /// A content-line TEXT carried an escape other than `\\`, `\;`, `\,`, `\n` and `\N`.
    case lineBadEscape
    /// A content-line value its entry cannot hold: a control character, invalid UTF-8, an integer or
    /// `bool` out of its type, a parameter of more values than one, a `"` in a parameter value.
    case lineBadValue
    /// A participant's read refused an entry of a chain that states which entries it admits
    /// (docs/adr/0229): the entry, and why, is the admission's `refused` (`Admission.swift`).
    case chainEntryRefused
    /// A body or an entry an encode holds reads to the end of the frame where another read follows
    /// it in the value (docs/adr/0102, amendment of 2026-12-22): the decode of such a frame would
    /// read another value, or none, so the encode refuses before the first byte is written.
    case readToEndNotLast
    /// A value an encode is handed presents a number that the bits of its field do not hold, the
    /// field having fewer of them than its type (docs/adr/0095, amendment of 2026-12-25): the low
    /// bits of it are another number, so the encode refuses before the first byte is written. A
    /// decode reads exactly those bits, so none throws it.
    case valueOutOfRange
}

/// The byte order of one field on the wire.
public enum SceByteOrder: Sendable {
    case big
    case little
}

/// A read-only cursor over borrowed input. A decode peeks the bytes of the frame, builds the value,
/// and only then advances, so a failed decode has consumed nothing.
public struct SceCursor: Sendable {
    private let buffer: [UInt8]
    /// The byte of the input the cursor stands at, counted from its first.
    public private(set) var position: Int
    /// The admission of a participant's read (docs/adr/0229), `nil` for an observer's: every chain
    /// that states which entries it admits the read reaches judges its entries by it.
    public var admission: Admission?

    /// Wraps `buffer` with the cursor at its first byte, for an observer's read.
    public init(_ buffer: [UInt8]) {
        self.buffer = buffer
        self.position = 0
        self.admission = nil
    }

    /// A cursor over `bytes`, a part of the frame this cursor reads that a decode reads through a
    /// cursor of its own (a body bounded by a length), which holds this cursor's admission: one read
    /// judges every chain it reaches by the one set its reader named.
    public func part(_ bytes: [UInt8]) -> SceCursor {
        var part = SceCursor(bytes)
        part.admission = admission
        return part
    }

    /// The bytes from the byte `from` of the input to where the cursor stands.
    func since(_ from: Int) -> [UInt8] {
        Array(buffer[from..<position])
    }

    /// The number of bytes from the cursor to the end of the input.
    public var remaining: Int { buffer.count - position }

    /// Borrows the next `count` bytes without moving the cursor.
    public func peekSlice(_ count: Int) throws(CodecError) -> ArraySlice<UInt8> {
        guard count >= 0, remaining >= count else {
            throw .needMoreBytes
        }
        return buffer[position..<position + count]
    }

    /// Moves the cursor `count` bytes forward.
    public mutating func advance(_ count: Int) throws(CodecError) {
        guard count >= 0, remaining >= count else {
            throw .needMoreBytes
        }
        position += count
    }

    /// The integer of type `T` at the cursor, which moves past it. A frame whose layout depends on
    /// what it holds (a variable-length integer, a count a field states) is read field by field
    /// through a copy of the cursor, and the cursor is replaced by the copy only when the whole frame
    /// was read, so a frame that is refused has consumed nothing.
    public mutating func readInteger<T: FixedWidthInteger>(
        _ type: T.Type, _ order: SceByteOrder
    ) throws(CodecError) -> T {
        let value = try peekInteger(type, at: 0, order)
        position += T.bitWidth / 8
        return value
    }

    /// The integer of type `T` the next `count` bytes make in `order`, which the cursor moves past:
    /// a field of whole bytes fewer than its type has, in a frame read field by field (docs/adr/0095
    /// §1). Fewer bytes than `T` has leave its high bits zero, so the value is the unsigned number of
    /// those bytes, as `peekInteger(_:bytes:at:_:)` reads it.
    public mutating func readInteger<T: FixedWidthInteger>(
        _ type: T.Type, bytes count: Int, _ order: SceByteOrder
    ) throws(CodecError) -> T {
        let value = try peekInteger(type, bytes: count, at: 0, order)
        position += count
        return value
    }

    /// The next `count` bytes, which the cursor moves past.
    public mutating func readSlice(_ count: Int) throws(CodecError) -> ArraySlice<UInt8> {
        let slice = try peekSlice(count)
        position += count
        return slice
    }

    /// The next `count` bytes as text, which the cursor moves past. The bytes must be well-formed UTF-8
    /// and are not repaired: text that has lost bytes to a substitute is not the text that was sent,
    /// so bytes that are not UTF-8 answer `invalidUtf8`, as they do in every other backend, and a
    /// read that is refused has consumed nothing.
    public mutating func readString(_ count: Int) throws(CodecError) -> String {
        let bytes = try peekSlice(count)
        guard let text = String(validating: bytes, as: UTF8.self) else {
            throw .invalidUtf8
        }
        position += count
        return text
    }

    /// A variable-length unsigned integer of type `T` at the cursor, which moves past it: one ZInt,
    /// the canonical Zenoh variable-length integer (RFC §synth-5-B Appendix B), read as `zenoh` and
    /// `zenoh-pico` read every one of them, whatever `T` is. Base-128, least significant group first:
    /// each of the first eight bytes carries 7 data bits and a flag that another follows, and a ninth
    /// carries a full 8 data bits and no flag, so no chain is longer than 9 bytes. The wire of every
    /// width is the same ZInt64 and `T` bounds the value, not the encoding: every encoding of a value
    /// `T` holds is read, the padded ones included, and a value past `T.max` answers
    /// `vleWidthOverflow`, never a longer encoding. A chain that ends before it is complete answers
    /// `needMoreBytes`. Either refusal leaves the cursor where it was.
    public mutating func readVle<T: FixedWidthInteger & UnsignedInteger>(
        _ type: T.Type
    ) throws(CodecError) -> T {
        var value: UInt64 = 0
        var index = 0
        while true {
            guard position + index < buffer.count else {
                throw .needMoreBytes
            }
            let byte = UInt64(buffer[position + index])
            if index == SceCursor.zintFlaggedBytes {
                value |= byte << UInt64(7 * index)
                index += 1
                break
            }
            value |= (byte & 0x7F) << UInt64(7 * index)
            index += 1
            if byte & 0x80 == 0 {
                break
            }
        }
        guard T.bitWidth >= 64 || value >> UInt64(T.bitWidth) == 0 else {
            throw .vleWidthOverflow
        }
        position += index
        return T(truncatingIfNeeded: value)
    }

    /// The bytes of a ZInt that carry a continuation flag: a chain of this many flagged bytes ends
    /// with a ninth that holds a full 8 data bits, so no ZInt is longer than nine bytes, whatever
    /// the width of the field that reads it.
    static let zintFlaggedBytes = 8

    /// A QUIC variable-length integer of type `T` at the cursor, which moves past it (RFC 9000 §16,
    /// docs/adr/0198): the two highest bits of the first byte name a length of 1, 2, 4 or 8 bytes,
    /// and the remaining bits of those bytes hold the value, most significant first. Every length is
    /// read, a longer one than the value needs included, and `T` bounds the value: a value past
    /// `T.max` answers `vleWidthOverflow`. An integer the input ends inside answers
    /// `needMoreBytes`. Either refusal leaves the cursor where it was.
    public mutating func readQuicVarint<T: FixedWidthInteger & UnsignedInteger>(
        _ type: T.Type
    ) throws(CodecError) -> T {
        guard remaining >= 1 else {
            throw .needMoreBytes
        }
        let first = buffer[position]
        let length = 1 << Int(first >> 6)
        guard remaining >= length else {
            throw .needMoreBytes
        }
        var value = UInt64(first & 0x3F)
        for index in 1..<length {
            value = (value << 8) | UInt64(buffer[position + index])
        }
        guard T.bitWidth >= 64 || value >> UInt64(T.bitWidth) == 0 else {
            throw .vleWidthOverflow
        }
        position += length
        return T(truncatingIfNeeded: value)
    }

    /// The integer of type `T` that starts `offset` bytes after the cursor, read without moving it.
    /// A signed type is the two's-complement reading of the same bytes.
    public func peekInteger<T: FixedWidthInteger>(
        _ type: T.Type, at offset: Int, _ order: SceByteOrder
    ) throws(CodecError) -> T {
        try peekInteger(type, bytes: T.bitWidth / 8, at: offset, order)
    }

    /// The integer of type `T` that the `count` bytes starting `offset` bytes after the cursor
    /// make in `order`, read without moving it: the word of a field of bits that spans a number of
    /// bytes no integer type is as wide as (three, five, six or seven; docs/adr/0095 §1). `count`
    /// is at least one and at most the bytes of `T`; fewer than all of them leave its high bits
    /// zero, so the word is unsigned.
    public func peekInteger<T: FixedWidthInteger>(
        _ type: T.Type, bytes count: Int, at offset: Int, _ order: SceByteOrder
    ) throws(CodecError) -> T {
        precondition(
            count >= 1 && count <= T.bitWidth / 8,
            "a word of \(count) bytes is not read into an integer of \(T.bitWidth / 8)")
        guard offset >= 0, remaining - offset >= count else {
            throw .needMoreBytes
        }
        var value: T = 0
        for index in 0..<count {
            let byte = T(truncatingIfNeeded: buffer[position + offset + index])
            switch order {
            case .big:
                value = (value << 8) | byte
            case .little:
                value |= byte << T(index * 8)
            }
        }
        return value
    }
}

/// Writes `value` into `buffer`, `offset` bytes from its start, in `order`: the counterpart of
/// `SceCursor.peekInteger`, for an encode that lays a whole frame out and hands it to the sink in
/// one write. A signed type is written as its two's-complement bytes.
///
/// The frame is sized by the generated code from its own fields, so a value that does not fit is a
/// defect of the generator and not an input: it stops the program and does not corrupt a neighbour.
public func storeInteger<T: FixedWidthInteger>(
    _ value: T, into buffer: inout [UInt8], at offset: Int, _ order: SceByteOrder
) {
    let width = T.bitWidth / 8
    precondition(
        offset >= 0 && offset + width <= buffer.count,
        "a \(width)-byte integer at \(offset) does not fit a frame of \(buffer.count) bytes")
    for index in 0..<width {
        let byte = UInt8(truncatingIfNeeded: value >> T(index * 8))
        switch order {
        case .big:
            buffer[offset + width - 1 - index] = byte
        case .little:
            buffer[offset + index] = byte
        }
    }
}

/// Appends `value` to `buffer` in `order`: the counterpart of `SceCursor.readInteger`, for an encode
/// whose layout depends on what it holds and so cannot be laid out at fixed offsets
/// (`storeInteger`). A signed type is written as its two's-complement bytes.
public func appendInteger<T: FixedWidthInteger>(
    _ value: T, to buffer: inout [UInt8], _ order: SceByteOrder
) {
    appendInteger(value, bytes: T.bitWidth / 8, to: &buffer, order)
}

/// Appends the low `count` bytes of `value` to `buffer` in `order`: the counterpart of
/// `SceCursor.readInteger(_:bytes:_:)`, for a field of whole bytes fewer than its type has in a
/// frame written field by field (docs/adr/0095 §1). The bytes above them are not written, so a
/// value wider than the field is cut to it, as a field of bits is.
public func appendInteger<T: FixedWidthInteger>(
    _ value: T, bytes count: Int, to buffer: inout [UInt8], _ order: SceByteOrder
) {
    precondition(
        count >= 1 && count <= T.bitWidth / 8,
        "a field of \(count) bytes is not written from an integer of \(T.bitWidth / 8)")
    for index in 0..<count {
        let shift = order == .big ? (count - 1 - index) * 8 : index * 8
        buffer.append(UInt8(truncatingIfNeeded: value >> T(shift)))
    }
}

/// The value a closed enum's `fromUnderlying` found for a number a frame holds, or
/// `undeclaredEnumValue` where it found none: a number no variant declares is not a value of the
/// type, so the frame that holds it does not decode (docs/adr/0099: a refusal is not a value).
public func declaredEnumValue<T>(_ value: T?) throws(CodecError) -> T {
    guard let value else {
        throw .undeclaredEnumValue
    }
    return value
}

/// Appends `value` to `buffer` as a variable-length unsigned integer: the counterpart of
/// `SceCursor.readVle`, the ZInt of the value's minimal encoding. Every byte but the last carries 7
/// data bits and a flag that another follows, and a ninth carries a full 8 data bits, so the value
/// of a `T` takes the fewest bytes that hold it and a 64-bit one never more than 9 (the canonical
/// Zenoh ZInt). The bytes depend on the value alone and not on `T`: no 16- or 32-bit value
/// reaches the ninth byte, so those are the bytes every other backend writes for them, and a value
/// of 128 or more of an 8-bit `T` takes two bytes, as a ZInt does.
public func appendVle<T: FixedWidthInteger & UnsignedInteger>(
    _ value: T, to buffer: inout [UInt8]
) {
    let continuationMax = SceCursor.zintFlaggedBytes
    var rest = UInt64(truncatingIfNeeded: value)
    var written = 0
    while rest >= 0x80 && written < continuationMax {
        buffer.append(UInt8(truncatingIfNeeded: rest & 0x7F) | 0x80)
        rest >>= 7
        written += 1
    }
    buffer.append(UInt8(truncatingIfNeeded: rest))
}

/// The largest value a QUIC variable-length integer holds, `2^62 - 1` (RFC 9000 §16,
/// docs/adr/0198).
public let quicVarintMax: UInt64 = 0x3FFF_FFFF_FFFF_FFFF

/// Appends `value` to `buffer` as a QUIC variable-length integer of the shortest length that holds
/// it: the counterpart of `SceCursor.readQuicVarint`. One byte below 2^6, two below 2^14, four below
/// 2^30 and eight from there (RFC 9000 §16, docs/adr/0198). A value past `quicVarintMax`, which only
/// a 64-bit `T` holds, has no encoding: it answers `vleWidthOverflow` and nothing is appended.
public func appendQuicVarint<T: FixedWidthInteger & UnsignedInteger>(
    _ value: T, to buffer: inout [UInt8]
) throws(CodecError) {
    let held = UInt64(truncatingIfNeeded: value)
    guard held <= quicVarintMax else {
        throw .vleWidthOverflow
    }
    let length: Int
    let prefix: UInt8
    if held < 1 << 6 {
        (length, prefix) = (1, 0x00)
    } else if held < 1 << 14 {
        (length, prefix) = (2, 0x40)
    } else if held < 1 << 30 {
        (length, prefix) = (4, 0x80)
    } else {
        (length, prefix) = (8, 0xC0)
    }
    for index in 0..<length {
        let byte = UInt8(truncatingIfNeeded: held >> UInt64(8 * (length - 1 - index)))
        buffer.append(index == 0 ? byte | prefix : byte)
    }
}

/// An entry's identifier as the unsigned 64-bit value a chain compares, whatever type the property it
/// is read from has: a flag of one bit is a `Bool`, a wider flag or a field an integer. One literal
/// then compares against all of them, and the type alone picks which of the two reads it.
public func chainIdentifier(_ flag: Bool) -> UInt64 {
    flag ? 1 : 0
}

/// The integer form of [`chainIdentifier`]: the bits of the value, zero-extended.
public func chainIdentifier<T: FixedWidthInteger>(_ value: T) -> UInt64 {
    UInt64(truncatingIfNeeded: value)
}

/// The bytes `write` puts in a sink of their own, or `nil` when it refuses: what a holder of a codec
/// that is not itself a codec (a procedure) asks of the codec's `encode`, which writes into a sink
/// and throws, in a place that can do neither. The closure is a plain `throws` one: a closure that
/// is not annotated is inferred to throw `any Error`, whatever typed error the codec's own `encode`
/// throws, and the answer to every error is the same `nil`.
public func encodeToBytes(_ write: (inout BytesSink) throws -> Void) -> [UInt8]? {
    var sink = BytesSink()
    do {
        try write(&sink)
    } catch {
        return nil
    }
    return sink.bytes
}

/// The write-side of an encode: the destination of the bytes, owned by the caller.
public protocol SceSink {
    /// Appends `data`. A bounded sink answers `bufferOverflow` and writes nothing when `data` does
    /// not fit; a growable one never fails.
    mutating func writeBytes(_ data: [UInt8]) throws(CodecError)

    /// The bytes this sink has written since it was made.
    var position: Int { get }
}

extension SceSink {
    /// Appends `value` in `order`. A signed type is written as its two's-complement bytes.
    public mutating func writeInteger<T: FixedWidthInteger>(
        _ value: T, _ order: SceByteOrder
    ) throws(CodecError) {
        let width = T.bitWidth / 8
        var bytes = [UInt8](repeating: 0, count: width)
        for index in 0..<width {
            let byte = UInt8(truncatingIfNeeded: value >> T(index * 8))
            switch order {
            case .big:
                bytes[width - 1 - index] = byte
            case .little:
                bytes[index] = byte
            }
        }
        try writeBytes(bytes)
    }
}

/// A growable sink: every write succeeds, and the bytes are `bytes`.
public struct BytesSink: SceSink {
    /// What the sink holds, including any prefix it was made with.
    public private(set) var bytes: [UInt8]
    private let startLength: Int

    /// An empty sink, or one that continues after `prefix` (a frame packed behind another), whose
    /// bytes `position` does not count.
    public init(prefix: [UInt8] = []) {
        self.bytes = prefix
        self.startLength = prefix.count
    }

    public mutating func writeBytes(_ data: [UInt8]) throws(CodecError) {
        bytes.append(contentsOf: data)
    }

    public var position: Int { bytes.count - startLength }
}

/// A sink of fixed capacity, for a frame that has to fit a buffer the caller owns.
public struct BoundedSink: SceSink {
    private var storage: [UInt8]
    private var used = 0

    /// A sink that holds at most `capacity` bytes.
    public init(capacity: Int) {
        self.storage = [UInt8](repeating: 0, count: max(0, capacity))
    }

    public mutating func writeBytes(_ data: [UInt8]) throws(CodecError) {
        guard storage.count - used >= data.count else {
            throw .bufferOverflow
        }
        for (index, byte) in data.enumerated() {
            storage[used + index] = byte
        }
        used += data.count
    }

    public var position: Int { used }

    /// The bytes left in the sink.
    public var remaining: Int { storage.count - used }

    /// The bytes written so far.
    public var written: [UInt8] { Array(storage[0..<used]) }
}
