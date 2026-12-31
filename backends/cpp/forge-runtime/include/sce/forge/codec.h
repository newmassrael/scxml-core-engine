// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

// sce_forge_runtime — codec cursor + sink + typed error contract.
//
// Mirrors `backends/rust/forge-runtime/src/codec.rs`. RFC §synth-5-B pins
// the per-language cursor + need-more-bytes contract on decode so a
// truncated input never aborts. RFC §synth-5-B extends the contract to the
// write side: `SceSink` is the abstract base that codec `encode`
// bodies emit into; `VectorSink` (heap-backed, infallible) and
// `SpanSink` (caller-owned `uint8_t*` + cap, raises `BufferOverflow`
// at the cap) are the two concrete impls. Caller owns the destination
// storage, mirroring the borrow contract on the decode cursor side.

#ifndef SCE_CPP_SCE_FORGE_CODEC_H
#define SCE_CPP_SCE_FORGE_CODEC_H

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <optional>
#include <string_view>
#include <type_traits>
#include <variant>
#include <vector>

#include "sce/forge/bounded.h"
#include "sce/forge/law.h"
#include "sce/forge/membership.h"
#include "sce/forge/utf8.h"

namespace SCE::Forge {

/// Typed codec error. A decode answers it inside its `Decoded<T>`, the kind
/// that refused the frame (docs/adr/0099, amendment of 2026-11-16); an encode
/// answers `std::optional<CodecError>`, `std::nullopt` on success. The kinds a
/// decode answers are one vocabulary across every runtime
/// (`sce-build/src/forge/codec_failure.rs`).
///
/// The variant primitive intentionally does NOT need a typed
/// `UnknownVariantTag` — RFC §synth-5-B requires `<sce:default>` when arms
/// don't exhaust the tag domain (build-time `codec/variant-arm-unreachable`
/// otherwise), so the default arm catches every unmatched tag at runtime.
/// A tag the document names whose arm this build leaves out is another fact,
/// refused as `VariantArmNotBuilt` (docs/adr/0072).
///
/// The TLV chain primitive emits on cpp
/// (it was originally MCU-only as a conservative scope choice; Zenoh
/// extension envelopes need server-class peers too). A chain past its
/// depth is refused as `TooManyElements`, as a list past its count is.
enum class CodecError : std::uint8_t {
    NeedMoreBytes = 1,
    /// A `vle_u<N>` field's continuation chain implies a value wider
    /// than the declared type. RFC §synth-5-B `codec/vle-width-overflow`.
    VleWidthOverflow = 2,
    /// RFC §synth-5-B encode-side counterpart to `NeedMoreBytes`: the
    /// destination sink reported insufficient remaining capacity for
    /// the next write. Only the bounded `SpanSink` (caller-owned
    /// `uint8_t*` + cap) can raise this; the heap-backed `VectorSink`
    /// grows on demand and is effectively infallible. Codec authors
    /// decide per call site whether the destination is bounded; a
    /// fixed-frame on-wire codec driving a DMA bounce buffer will run
    /// on `SpanSink` and surface overflow as a typed error rather
    /// than aborting.
    BufferOverflow = 3,
    /// An `sce:encoding="cbor"` codec's value past its entry's declared
    /// bound — a text or byte string longer than `sce:max-size`, an enum
    /// whose number does not fit the wire (SCE_FORGE.md §4.6.1). Encode
    /// refuses it rather than writing it; decode refuses the same wire with
    /// it.
    CborOutOfRange = 4,
    /// An `sce:encoding="cbor"` codec's byte string that is not its entry's
    /// exact `sce:length`, on decode or on encode.
    CborWrongLength = 5,
    /// Encode-side: a field gated by a `sce:present-if` the codec cannot
    /// derive (a chain-membership test, a flag input the caller gives, a
    /// disjunction, a flag wider than one bit) was given when the predicate
    /// says it does not belong on the wire, or left out when it does. The
    /// predicate and the field contradict each other, and `encode` refuses
    /// before writing the first byte, so the sink is untouched.
    PresentIfMismatch = 6,
    /// A `sce:encoding="content-line"` codec (SCE_FORGE.md §4.6.4) read a line,
    /// a parameter or an `END:` the grammar does not admit.
    LineMalformed = 7,
    /// A content-line component lacked a property or parameter of a bare type,
    /// one that is not `optional<T>`; on encode, a parameter was given without the
    /// property it belongs to.
    LineRequiredMissing = 8,
    /// A content-line property that holds one value occurred twice, a parameter
    /// was given twice in one line, or a list passed its `sce:max-count`.
    LineTooMany = 9,
    /// A content-line value passed its `sce:max-size`.
    LineTooLong = 10,
    /// A content-line TEXT carried an escape other than `\\`, `\;`, `\,`, `\n`
    /// and `\N`.
    LineBadEscape = 11,
    /// A content-line value its entry cannot hold: a control character, invalid
    /// UTF-8, an integer or `bool` out of its type, a parameter of more values
    /// than one, a `"` in a parameter value.
    LineBadValue = 12,
    /// Decode-side (docs/adr/0072): the frame's variant tag names an arm the
    /// document declares under a build feature this build leaves out
    /// (`<sce:arm feature="<name>">`, whose `SCE_FEATURE_<NAME>` macro is 0).
    /// The arm's alternative is not in the variant, so the frame is refused
    /// rather than read as another arm's body. Mirrors `SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT = 20` of C and the typed
    /// `CodecError::VariantArmNotBuilt` of Rust.
    VariantArmNotBuilt = 13,
    /// On decode, a byte string's or a text's length outside its bound: the
    /// declared `sce:max-size` intersected with what its length field can say
    /// after its `sce:length-arith` (docs/adr/0077 §1). Judged before the
    /// frame's own length, so such a frame is refused and never waited on.
    /// Mirrors `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE = 19` of C and the typed
    /// `CodecError::LengthOutOfRange` of Rust.
    LengthOutOfRange = 14,
    /// On decode, a list's count past its declared `max-count`, or an entry
    /// past it in a list read to the end of the frame, refused before that
    /// entry is read (docs/adr/0077 §2). Mirrors
    /// `SCE_FORGE_CODEC_TOO_MANY_ELEMENTS = 21` of C and the typed
    /// `CodecError::TooManyElements` of Rust.
    TooManyElements = 15,
    /// On decode, a field of a closed enum (`sce:strict-variants`, the
    /// default) whose carrier holds a value no variant declares: not a value
    /// of the type, so the frame is refused rather than waited on. Mirrors
    /// `SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE = 6` of C and the typed
    /// `CodecError::UndeclaredEnumValue` of Rust.
    UndeclaredEnumValue = 16,
    /// Encode-side (docs/adr/0058): two things a source says of one number the
    /// codec derives disagree: two fields that share one length or one count,
    /// or a length the value states beside content that says another. The wire
    /// has room for one number, so no frame says both. Refused before the first
    /// byte is written, so the sink is untouched. Mirrors the typed
    /// `CodecError::InconsistentSource` of Rust. Its value follows the last
    /// one given, as every enumerator's here does, so no value moves.
    InconsistentSource = 17,
    /// On decode, the bytes of a `sce:type="string"` field are not well-formed
    /// UTF-8 (RFC 3629). Mirrors `SCE_FORGE_CODEC_INVALID_UTF8` of C and the
    /// typed `CodecError::InvalidUtf8` of Rust.
    InvalidUtf8 = 18,
    /// An `sce:encoding="cbor"` codec (SCE_FORGE.md §4.6.1) read an item that
    /// is not well-formed CBOR (reserved additional information, a break code,
    /// a simple value in the two-byte form below 32), or one outside the
    /// definite-length profile it reads: an indefinite-length array, map, text
    /// or byte string, at any depth (docs/adr/0101 section 3.1).
    CborMalformed = 19,
    /// A CBOR codec's map lacked an entry of a bare type, one that is not
    /// `optional<T>`.
    CborRequiredKeyMissing = 20,
    /// A CBOR codec skipped an unknown entry nested deeper than
    /// `Cbor::kMaxSkipDepth`.
    CborTooDeep = 21,
    /// A value inside its field's bound and past the capacity a deployment gave
    /// the container that stores it (docs/adr/0077 §7). A C++ codec holds a
    /// list and bytes in containers that grow, so no decode of this runtime
    /// refuses with it: it is declared so that every runtime holds one
    /// vocabulary of the kinds a decode is refused with (docs/adr/0099,
    /// amendment of 2026-11-16).
    CapacityExceeded = 22,
    /// A CBOR codec read an item of a major type, a simple value or a tag the
    /// type at its place does not take: a text where a number stands, a
    /// negative integer where an unsigned type stands, `null` where the place
    /// is not a list's optional element, a tagged item, or a key of the wrong
    /// major type (docs/adr/0101 section 3.3).
    CborWrongType = 23,
    /// A CBOR map held one of the keys it declares twice, at any depth.
    CborDuplicateKey = 24,
    /// A union's one-entry CBOR map was keyed by a name no case declares.
    CborUnknownVariant = 25,
    /// A union's CBOR map held no entry, or more than one.
    CborUnionEntries = 26,
    /// On decode, the frame holds another value than the one its codec's
    /// document fixes, whole in a field (`sce:fixed`) or in a flag of a carrier
    /// (`fixed`): it is not a frame of the codec (docs/adr/0100 §3). The encode
    /// writes the value from the declaration whatever its source presents, so
    /// no value of the codec encodes to such a frame, and the value presents no
    /// element of a field fixed whole. Mirrors the typed
    /// `CodecError::FixedValueMismatch` of Rust.
    FixedValueMismatch = 27,
    /// Decode-side (docs/adr/0229): a participant's read refused an entry of a
    /// chain that states which entries it admits; the read names the entry in the
    /// `RefusedEntry` its caller handed it. Mirrors
    /// `SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED` of C and the typed
    /// `CodecError::ChainEntryRefused` of Rust.
    ChainEntryRefused = 28,
    /// Encode-side (docs/adr/0102, amendment of 2026-12-22): the value places
    /// a body or an entry of a list whose read ends only at the end of the
    /// frame before another read: an entry of a list or a chain but its last,
    /// or a body or a list a read follows. Its octets would decode to another
    /// value, so no frame carries it. Refused before the first byte is
    /// written, so the sink is untouched. Mirrors the typed
    /// `CodecError::ReadToEndNotLast` of Rust.
    ReadToEndNotLast = 29,
    /// Encode-side (docs/adr/0095, amendment of 2026-12-25): the value presents
    /// a number that the bits of its field do not hold, the field having fewer
    /// of them than its type (`sce:bit-size` below the width of `sce:type`).
    /// The low bits of it are another number, so no frame carries it. Refused
    /// before the first byte is written, so the sink is untouched. A decode
    /// reads exactly those bits, so none answers it. Mirrors the typed
    /// `CodecError::ValueOutOfRange` of Rust.
    ValueOutOfRange = 30,
};

/// What a decode answers (docs/adr/0099, amendment of 2026-11-16): the value
/// it read, or the kind of rejection that refused the frame. A rejection is no
/// value of `T` and no sentinel stands for it, so a caller tells a frame cut
/// short (`CodecError::NeedMoreBytes`, resumed by appending bytes) from one no
/// more bytes make whole by the kind it holds.
///
/// It is the C++17 spelling of `std::expected<T, CodecError>` (C++23, P0323),
/// with that type's names for what it offers — `has_value`, `operator bool`,
/// `operator*`, `operator->`, `error` — so a move to the standard type is a
/// rename. It is built from either side implicitly, so a generated decode
/// writes `return value;` and `return CodecError::NeedMoreBytes;` alike, and a
/// nested refusal is passed on as `return inner.error();`. Reading the value of
/// a refusal or the error of a value is a precondition violation, as it is of
/// `std::expected`; this runtime builds without exceptions, so no accessor
/// throws.
template <typename T> class [[nodiscard]] Decoded {
    static_assert(!std::is_same_v<T, CodecError>, "a decode answers a value, not a CodecError");

public:
    /// The value a decode read. Two overloads rather than one by value, so that
    /// `return value;` of a local moves it (C++17 moves a returned local only
    /// into a constructor that takes it by rvalue reference).
    constexpr Decoded(const T &value) noexcept(
        std::is_nothrow_copy_constructible_v<T>)  // NOLINT(google-explicit-constructor)
        : state_(std::in_place_index<0>, value) {}

    constexpr Decoded(T &&value) noexcept(
        std::is_nothrow_move_constructible_v<T>)  // NOLINT(google-explicit-constructor)
        : state_(std::in_place_index<0>, std::move(value)) {}

    /// The kind of rejection that refused the frame.
    constexpr Decoded(CodecError error) noexcept  // NOLINT(google-explicit-constructor)
        : state_(std::in_place_index<1>, error) {}

    /// Whether the decode read a value.
    [[nodiscard]] constexpr bool has_value() const noexcept {
        return state_.index() == 0;
    }

    constexpr explicit operator bool() const noexcept {
        return has_value();
    }

    /// The value; `has_value()` is the precondition.
    [[nodiscard]] constexpr T &operator*() & noexcept {
        return *std::get_if<0>(&state_);
    }

    [[nodiscard]] constexpr const T &operator*() const & noexcept {
        return *std::get_if<0>(&state_);
    }

    [[nodiscard]] constexpr T &&operator*() && noexcept {
        return std::move(*std::get_if<0>(&state_));
    }

    [[nodiscard]] constexpr T *operator->() noexcept {
        return std::get_if<0>(&state_);
    }

    [[nodiscard]] constexpr const T *operator->() const noexcept {
        return std::get_if<0>(&state_);
    }

    /// The kind of rejection; `!has_value()` is the precondition.
    [[nodiscard]] constexpr CodecError error() const noexcept {
        return *std::get_if<1>(&state_);
    }

private:
    std::variant<T, CodecError> state_;
};

/// Whether `len` is at most `bound`. A generated decode asks it of a host
/// length it holds to a bound, the bytes it has left before it cuts them
/// (docs/adr/0077 §2), as the C runtime's `sce_forge_length_within_bound` is
/// asked. A function rather than a comparison written at the call site: a
/// `std::size_t` is as wide as the target makes it, and a comparison its type
/// already decides (`len > 4294967295ULL` where it is 32 bits) is a warning
/// under -Wtype-limits. The bound is a `std::uint64_t`, so one past
/// `SIZE_MAX` keeps its value.
[[nodiscard]] constexpr bool length_within_bound(std::size_t len, std::uint64_t bound) noexcept {
    return static_cast<std::uint64_t>(len) <= bound;
}

struct Admission;

/// Read-only cursor over a borrowed input buffer. Decode bodies use
/// `peek_slice` to bounds-check + read fixed-offset bytes positionally,
/// then `advance` after the construction succeeds.
///
/// A cursor carries the admission of a participant's read (docs/adr/0229),
/// `nullptr` for an observer's, which a codec's `decode_admitting` sets for
/// the one read; a cursor over a part of the frame a decode reads is made by
/// `part` and carries the same.
class SceCursor {
public:
    constexpr SceCursor(const std::uint8_t *data, std::size_t len) noexcept : data_(data), len_(len), pos_(0) {}

    /// A cursor over the `len` bytes at `data`, a part of this cursor's frame
    /// a decode reads by itself (an embedded body, an entry's own bytes), that
    /// carries this cursor's admission.
    [[nodiscard]] constexpr SceCursor part(const std::uint8_t *data, std::size_t len) const noexcept {
        SceCursor inner(data, len);
        inner.admission_ = admission_;
        return inner;
    }

    /// The bytes of the frame the cursor reads, from its start.
    [[nodiscard]] constexpr const std::uint8_t *data() const noexcept {
        return data_;
    }

    /// How many bytes of the frame the cursor has read.
    [[nodiscard]] constexpr std::size_t position() const noexcept {
        return pos_;
    }

    /// The admission of a participant's read, `nullptr` for an observer's.
    [[nodiscard]] constexpr Admission *admission() const noexcept {
        return admission_;
    }

    /// Make the read of this cursor a participant's judged by `admission`, or
    /// an observer's where it is `nullptr`.
    constexpr void set_admission(Admission *admission) noexcept {
        admission_ = admission;
    }

    [[nodiscard]] constexpr std::size_t remaining() const noexcept {
        return len_ - pos_;
    }

    /// The most entries a list that claims `count` can hold in what is left
    /// of the frame, for its decode to reserve. An entry takes a byte at
    /// least, so what a decode reserves answers to the frame's own length and
    /// never to a number the frame only states (docs/adr/0077 §7). A list
    /// that is really longer grows as its entries are read.
    template <typename Count> [[nodiscard]] constexpr std::size_t entries_backed(Count count) const noexcept {
        const auto claimed = static_cast<std::uint64_t>(count);
        const std::size_t left = remaining();
        return claimed < left ? static_cast<std::size_t>(claimed) : left;
    }

    /// Borrow the next `n` bytes without advancing. Returns `nullptr`
    /// when the cursor's tail is shorter than `n`. Pair the returned
    /// pointer with the requested length — the cursor does not surface
    /// a slice abstraction at this size class.
    [[nodiscard]] constexpr const std::uint8_t *peek_slice(std::size_t n) const noexcept {
        if (remaining() < n) {
            return nullptr;
        }
        return data_ + pos_;
    }

    /// Advance the cursor by `n` bytes. Returns `false` if `n` would
    /// overrun the buffer.
    constexpr bool advance(std::size_t n) noexcept {
        if (remaining() < n) {
            return false;
        }
        pos_ += n;
        return true;
    }

    /// Read a `vle_u<N>` field: one ZInt, the canonical Zenoh
    /// variable-length integer (RFC §synth-5-B Appendix B), read as
    /// `zenoh` and `zenoh-pico` read every one of them, an unsigned 64-bit
    /// value of 1-9 wire bytes LSB-first, and then the value held to the
    /// field's width. The wire of every width is the same ZInt64 and the
    /// type bounds the value, not the encoding: a narrow field accepts every
    /// encoding of a value it holds, the padded ones included, and refuses a
    /// value past its width, never a longer encoding. A buffer that ends
    /// inside the chain is refused as `NeedMoreBytes`, a value past the width
    /// as `VleWidthOverflow`.
    Decoded<std::uint64_t> read_vle_u16() noexcept {
        return read_vle_inner(16);
    }

    Decoded<std::uint64_t> read_vle_u32() noexcept {
        return read_vle_inner(32);
    }

    Decoded<std::uint64_t> read_vle_u64() noexcept {
        return read_vle_inner(64);
    }

    /// Read a `quic_varint_u<N>` field: one QUIC variable-length integer
    /// (RFC 9000 §16, docs/adr/0198), whose first byte's two highest bits
    /// name a length of 1, 2, 4 or 8 bytes and whose remaining bits hold the
    /// value, most significant first, and then the value held to the field's
    /// width. Every length is read, a longer one than the value needs
    /// included. A buffer that ends inside the integer is refused as
    /// `NeedMoreBytes` and the cursor stays where it was; a value past the
    /// width is refused as `VleWidthOverflow`, the cursor past the integer.
    Decoded<std::uint64_t> read_quic_varint_u8() noexcept {
        return read_quic_varint_inner(8);
    }

    Decoded<std::uint64_t> read_quic_varint_u16() noexcept {
        return read_quic_varint_inner(16);
    }

    Decoded<std::uint64_t> read_quic_varint_u32() noexcept {
        return read_quic_varint_inner(32);
    }

    Decoded<std::uint64_t> read_quic_varint_u64() noexcept {
        return read_quic_varint_inner(64);
    }

private:
    /// One QUIC integer whatever the width, then the value held to
    /// `max_bits`: past `2^max_bits - 1` it is refused as `VleWidthOverflow`.
    Decoded<std::uint64_t> read_quic_varint_inner(std::uint32_t max_bits) noexcept {
        const std::uint8_t *first = peek_slice(1);
        if (first == nullptr) {
            return CodecError::NeedMoreBytes;
        }
        const std::size_t len = std::size_t{1} << (*first >> 6);
        const std::uint8_t *bytes = peek_slice(len);
        if (bytes == nullptr) {
            return CodecError::NeedMoreBytes;
        }
        std::uint64_t value = static_cast<std::uint64_t>(bytes[0] & 0x3F);
        for (std::size_t i = 1; i < len; ++i) {
            value = (value << 8) | static_cast<std::uint64_t>(bytes[i]);
        }
        (void)advance(len);
        if (max_bits < 64 && (value >> max_bits) != 0) {
            return CodecError::VleWidthOverflow;
        }
        return value;
    }

    /// The bytes of a ZInt that carry a continuation flag: a chain of this
    /// many flagged bytes ends with a ninth that holds a full 8 data bits,
    /// so no ZInt is longer than nine bytes, whatever the width of the field
    /// that reads it (Appendix B of the protocol-synthesis RFC).
    static constexpr std::uint32_t kZintFlaggedBytes = 8;

    /// One ZInt: each of the first eight bytes carries 7 data bits in its
    /// low 7 and a continuation flag in bit 7; a ninth carries a full 8 data
    /// bits and has no flag, so bit 63 rides in its high bit and no chain is
    /// longer. `std::nullopt` when the buffer ends inside the chain.
    std::optional<std::uint64_t> read_zint() noexcept {
        std::uint64_t value = 0;
        for (std::uint32_t group = 0; group < kZintFlaggedBytes; ++group) {
            const std::uint8_t *p = peek_slice(1);
            if (p == nullptr) {
                return std::nullopt;
            }
            (void)advance(1);
            value |= static_cast<std::uint64_t>(*p & 0x7F) << (7 * group);
            if ((*p & 0x80) == 0) {
                return value;
            }
        }
        const std::uint8_t *last = peek_slice(1);
        if (last == nullptr) {
            return std::nullopt;
        }
        (void)advance(1);
        return value | (static_cast<std::uint64_t>(*last) << (7 * kZintFlaggedBytes));
    }

    /// One ZInt whatever the width, then the value held to `max_bits`: past
    /// `2^max_bits - 1` it is refused as `VleWidthOverflow`.
    Decoded<std::uint64_t> read_vle_inner(std::uint32_t max_bits) noexcept {
        const std::optional<std::uint64_t> value = read_zint();
        if (!value.has_value()) {
            return CodecError::NeedMoreBytes;
        }
        if (max_bits < 64 && (*value >> max_bits) != 0) {
            return CodecError::VleWidthOverflow;
        }
        return *value;
    }

    const std::uint8_t *data_;
    std::size_t len_;
    std::size_t pos_;
    Admission *admission_ = nullptr;
};

// ── Admission of a chain's entries (docs/adr/0229) ──────────────
//
// A chain that states which entries it admits (docs/adr/0173 decision 5,
// docs/adr/0199) is judged by a participant's read, entry by entry as the read
// reaches it, by the admission set the read names; an observer's read judges
// nothing. The read is a participant's where its cursor holds an admission
// (`SceCursor::admission`). Each chain's rules are a constant of its codec
// (`ChainRules`), each set a constant of the codec whose document names it
// (`AdmissionSet`), and one function judges every entry (`chain_admit`), as
// the C runtime's `sce_forge_chain_admit` and the Rust runtime's
// `ChainAdmit::admit` do.

/// The most identities a chain knows: one bit of a read's `seen` each.
inline constexpr std::size_t kKnownIdentities = 64;

/// Why an entry is refused (docs/adr/0199, D5). Mirrors `sce_forge_refusal_t`
/// of C.
enum class Refusal : std::uint8_t {
    /// An identity the chain does not know, marked mandatory, where the set
    /// refuses such an entry.
    UnknownMandatory = 1,
    /// The value the chain reserves of its carrier, where the set refuses it,
    /// or leaves it to the chain and the chain does (D2).
    Reserved = 2,
    /// A second entry of a known identity whose repeat the chain refuses.
    Repeated = 3,
    /// A known identity's body its codec refuses (D4); the codec's kind is the
    /// refused entry's `body_error`.
    MalformedBody = 4,
    /// The bytes a known identity's body leaves unread, where the set refuses
    /// them.
    UnreadBody = 5,
};

/// What a set says of an entry whose carrier holds the value its chain reserves
/// (docs/adr/0199, D2). Mirrors `sce_forge_reserved_rule_t` of C.
enum class ReservedRule : std::uint8_t {
    /// The entry is judged as if its chain reserved nothing.
    Read = 0,
    /// The entry refuses the frame.
    Refuse = 1,
    /// The entry does what the chain's own document says of it: it refuses the
    /// frame where the chain states `reserved="refuse"`, and is judged as if
    /// nothing were reserved where it does not. The rule of the set of the
    /// document's own rules, and of no set a document names.
    AsStated = 2,
};

/// The read of a known identity's body from a cursor over the bytes of its
/// entry after the identifier carrier (D4): the kind its codec refused the body
/// with, `std::nullopt` where it read it, the cursor left where it stopped.
using BodyRead = std::optional<CodecError> (*)(SceCursor &cursor);

/// The chain an entry belongs to: the number of the chain among the chains of
/// its document set (docs/adr/0225, D7, sixteenth amendment), which a caller
/// compares, or matches in a `switch`, with the constant the chain's codec
/// names it by, `chain_site_of_{field}`. It is a number of its set and of
/// nothing else: the generator refuses a set two of whose chains are one. It
/// holds no address, and the names it stands for are the codec's
/// `chain_site_name`'s to say.
enum class ChainSite : std::uint32_t {};

/// The names a chain's site stands for: the document name of the codec that
/// declares the chain, and the id of the chain's field.
struct ChainSiteName {
    std::string_view codec;
    std::string_view field;
};

/// One identity a chain knows, whole, its mark among its bits (docs/adr/0199,
/// amendment of 2026-12-10): whether a second entry of it refuses the frame,
/// and the read of its body where a codec of the document reads it.
struct KnownIdentity {
    std::uint64_t id;
    bool refuse_repeat;
    BodyRead body;
};

/// The rules of one chain: the identities it knows, ascending, in a table that
/// ends with an entry whose `id` is `UINT64_MAX` past its `known_len`, so a
/// table whose every identity a build leaves out (D3) is no empty array; the
/// range of the carrier an identity is read off, the bit that marks an entry
/// mandatory, the reserved value where the chain reserves one (`reserved_mask`
/// zero where it does not) and whether the chain's own document refuses it
/// (`refuse_reserved`), and the byte a body starts at. The shift and that rule
/// stand beside the site, which leaves no gap before an address.
struct ChainRules {
    ChainSite site;
    std::uint8_t id_shift;
    bool refuse_reserved;
    const KnownIdentity *known;
    std::size_t known_len;
    std::uint64_t id_mask;
    std::uint64_t mandatory_mask;
    std::uint64_t reserved_mask;
    std::uint64_t reserved_bits;
    std::size_t body_at;
};

/// A known identity whose body an admission set reads by a codec of its own
/// (docs/adr/0199, amendment of 2026-12-10).
struct SetBody {
    ChainSite site;
    std::uint64_t id;
    const char *codec;
    BodyRead read;
};

/// A set of rules a read judges the chains it reads by (D1).
struct AdmissionSet {
    bool refuse_unknown_mandatory;
    ReservedRule reserved;
    bool refuse_unread_body;
    const SetBody *bodies;
    std::size_t bodies_len;
};

/// The rules every document states where it names no set: an unknown
/// mandatory entry refused, the reserved value as each chain states it, a
/// body's unread bytes read past.
[[nodiscard]] inline const AdmissionSet &admission_document() noexcept {
    static constexpr AdmissionSet document{true, ReservedRule::AsStated, false, nullptr, 0};
    return document;
}

/// The entry an admission refused: its chain, its place among the chain's
/// entries, counted from zero, its identity, whole, whether it was marked
/// mandatory, why, and the kind its body's codec refused with where that is
/// why.
struct RefusedEntry {
    ChainSite site{};
    std::size_t entry = 0;
    std::uint64_t identity = 0;
    bool mandatory = false;
    Refusal why = Refusal::UnknownMandatory;
    std::optional<CodecError> body_error;
};

/// A participant's read: the set it judges by, the document's rules where it
/// is handed none, and the entry it refused once it refused one.
struct Admission {
    explicit Admission(const AdmissionSet *judged_by) noexcept
        : set(judged_by != nullptr ? judged_by : &admission_document()) {}

    const AdmissionSet *set;
    bool refused_any = false;
    RefusedEntry refused;
};

/// The identity, whole, of the entry whose identifier carrier is `carrier`.
[[nodiscard]] inline std::uint64_t chain_identity(const ChainRules &rules, std::uint64_t carrier) noexcept {
    return (rules.id_shift >= 64u ? 0u : (carrier >> rules.id_shift)) & rules.id_mask;
}

/// Whether this build of the chain knows the identity `id` (D3).
[[nodiscard]] inline bool chain_knows(const ChainRules &rules, std::uint64_t id) noexcept {
    for (std::size_t k = 0; k < rules.known_len; ++k) {
        if (rules.known[k].id == id) {
            return true;
        }
    }
    return false;
}

/// Whether `set` refuses the entry whose identifier carrier is `carrier` for
/// the value the chain `rules` states reserves (docs/adr/0199, D2).
[[nodiscard]] inline bool chain_refuses_reserved(const AdmissionSet &set, const ChainRules &rules,
                                                 std::uint64_t carrier) noexcept {
    bool refuses = false;
    switch (set.reserved) {
    case ReservedRule::Read:
        break;
    case ReservedRule::Refuse:
        refuses = true;
        break;
    case ReservedRule::AsStated:
        refuses = rules.refuse_reserved;
        break;
    }
    return refuses && rules.reserved_mask != 0u && (carrier & rules.reserved_mask) == rules.reserved_bits;
}

/// Judge the entry of the chain `rules` states whose identifier carrier is
/// `carrier`, which occupies the `len` bytes at `entry` and is the chain's
/// entry `place`, counted from zero, by the set of `admission`, `seen` holding
/// the known identities the chain has read before it, which this notes. The
/// order is fixed (docs/adr/0199, D5): the reserved value, where the set refuses
/// it or leaves it to the chain and the chain does (`chain_refuses_reserved`),
/// whatever the entry's mark; then the identity, whole, a known one by its
/// repeat and then its body, read by the codec the set names for it, else the
/// document's, an unknown one by its mark where the set refuses such an entry. A
/// body's codec that refuses for the capacity a deployment gives its value
/// (docs/adr/0077 §7) refuses no entry. Answers `std::nullopt`, or
/// `CodecError::ChainEntryRefused` with the entry recorded in
/// `admission.refused`.
[[nodiscard]] inline std::optional<CodecError> chain_admit(Admission &admission, const ChainRules &rules,
                                                           std::uint64_t carrier, const std::uint8_t *entry,
                                                           std::size_t len, std::size_t place,
                                                           std::uint64_t &seen) noexcept {
    const AdmissionSet &set = *admission.set;
    const std::uint64_t id = chain_identity(rules, carrier);
    Refusal why = Refusal::UnknownMandatory;
    std::optional<CodecError> body_error;
    bool refused = false;
    std::size_t at = rules.known_len;
    for (std::size_t k = 0; k < rules.known_len; ++k) {
        if (rules.known[k].id == id) {
            at = k;
            break;
        }
    }
    if (chain_refuses_reserved(set, rules, carrier)) {
        why = Refusal::Reserved;
        refused = true;
    } else if (at == rules.known_len) {
        if ((carrier & rules.mandatory_mask) != 0u && set.refuse_unknown_mandatory) {
            why = Refusal::UnknownMandatory;
            refused = true;
        }
    } else {
        const std::uint64_t bit = std::uint64_t{1} << at;
        const bool again = (seen & bit) != 0u;
        seen |= bit;
        if (again && rules.known[at].refuse_repeat) {
            why = Refusal::Repeated;
            refused = true;
        } else {
            BodyRead read = rules.known[at].body;
            for (std::size_t b = 0; b < set.bodies_len; ++b) {
                if (set.bodies[b].id == id && set.bodies[b].site == rules.site) {
                    read = set.bodies[b].read;
                    break;
                }
            }
            if (read != nullptr) {
                const std::size_t from = rules.body_at < len ? rules.body_at : len;
                SceCursor body(entry + from, len - from);
                const std::optional<CodecError> error = read(body);
                if (error.has_value() && *error != CodecError::CapacityExceeded) {
                    why = Refusal::MalformedBody;
                    body_error = error;
                    refused = true;
                } else if (set.refuse_unread_body && body.remaining() != 0) {
                    why = Refusal::UnreadBody;
                    refused = true;
                }
            }
        }
    }
    if (!refused) {
        return std::nullopt;
    }
    admission.refused_any = true;
    admission.refused.site = rules.site;
    admission.refused.entry = place;
    admission.refused.identity = id;
    admission.refused.mandatory = (carrier & rules.mandatory_mask) != 0u;
    admission.refused.why = why;
    admission.refused.body_error = body_error;
    return CodecError::ChainEntryRefused;
}

/// Judge the entry of the chain `rules` states that the read of `cursor` has
/// just read, from the byte `from` of the cursor's frame to where it stands,
/// whose identifier carrier is `carrier` and which is the chain's entry
/// `place` (`chain_admit`), where the read is a participant's. An observer's
/// read, whose cursor holds no admission, judges nothing and answers
/// `std::nullopt`. Each chain that states which entries it admits calls it
/// after each entry its walk reads (docs/adr/0229).
[[nodiscard]] inline std::optional<CodecError> cursor_admit(const SceCursor &cursor, const ChainRules &rules,
                                                            std::uint64_t carrier, std::size_t from, std::size_t place,
                                                            std::uint64_t &seen) noexcept {
    if (cursor.admission() == nullptr) {
        return std::nullopt;
    }
    return chain_admit(*cursor.admission(), rules, carrier, cursor.data() + from, cursor.position() - from, place,
                       seen);
}

// ── Reading an element of a source ───────────────────────────────

/// The priority tags a generated element reader dispatches on (docs/adr/0081,
/// step 4): an encode reads each element of its source through a
/// customization point, as `std::ranges::begin` reads a range (N4381). A
/// call made with `PreferMember{}` takes the overload that calls the type's
/// member function where it has one; otherwise the tag converts to
/// `PreferFree`, whose overload calls a function of that name the type's own
/// namespace declares, found by argument-dependent lookup. A consumer's type
/// presents a codec's elements either way, without opening an SCE namespace.
struct PreferFree {};

struct PreferMember : PreferFree {};

// ── Write-side sink ──────────────────────────────────────────────

/// Write-side cursor for codec emit. Object-oriented base class that
/// generated `encode` bodies accept by reference.
///
/// `SceSink` mirrors the read-side `SceCursor` borrow contract: callers
/// own the destination storage, and codec bodies append bytes to it
/// positionally without owning the buffer. The pure-virtual
/// `write_bytes` writes raw bytes; per-width helpers (`write_u8`,
/// `write_u16_le`, …) are provided as non-virtual default methods so
/// concrete sinks can override `write_bytes` once without re-stating
/// the per-width call surface.
///
/// Return-shape mirror: encode returns `std::optional<CodecError>` —
/// `std::nullopt` on success, populated variant on failure. This
/// mirrors decode's `std::optional<T>` (decode returns Optional<Value>;
/// encode returns Optional<Error>) and keeps the `CodecError` enum
/// pure (no `Ok` sentinel polluting the error type).
class SceSink {
public:
    virtual ~SceSink() = default;

    /// Append `n` bytes from `data` to the underlying storage.
    /// Concrete sinks raise `CodecError::BufferOverflow` when the
    /// destination has insufficient remaining capacity; growable sinks
    /// return `std::nullopt`.
    [[nodiscard]] virtual std::optional<CodecError> write_bytes(const std::uint8_t *data, std::size_t n) noexcept = 0;

    /// Bytes written by this sink instance since it wrapped the
    /// destination. Used by codec emit for offset-aware writes (DMA-
    /// aligned field padding, length-prefix back-patching). Distinct
    /// from "total bytes in destination" — a `VectorSink` over a
    /// `std::vector` that already had bytes returns the delta, not
    /// the absolute length, so codec emit positional math operates
    /// within its own encoding regardless of coalesced-send prefix
    /// state.
    [[nodiscard]] virtual std::size_t position() const noexcept = 0;

    /// Append a single byte. Default impl forwards to `write_bytes`.
    [[nodiscard]] std::optional<CodecError> write_u8(std::uint8_t v) noexcept {
        return write_bytes(&v, 1);
    }

    /// Append a little-endian `uint16_t` (2 bytes).
    [[nodiscard]] std::optional<CodecError> write_u16_le(std::uint16_t v) noexcept {
        std::uint8_t buf[2] = {
            static_cast<std::uint8_t>(v),
            static_cast<std::uint8_t>(v >> 8),
        };
        return write_bytes(buf, 2);
    }

    /// Append a big-endian `uint16_t` (2 bytes).
    [[nodiscard]] std::optional<CodecError> write_u16_be(std::uint16_t v) noexcept {
        std::uint8_t buf[2] = {
            static_cast<std::uint8_t>(v >> 8),
            static_cast<std::uint8_t>(v),
        };
        return write_bytes(buf, 2);
    }

    /// Append a little-endian `uint32_t` (4 bytes).
    [[nodiscard]] std::optional<CodecError> write_u32_le(std::uint32_t v) noexcept {
        std::uint8_t buf[4] = {
            static_cast<std::uint8_t>(v),
            static_cast<std::uint8_t>(v >> 8),
            static_cast<std::uint8_t>(v >> 16),
            static_cast<std::uint8_t>(v >> 24),
        };
        return write_bytes(buf, 4);
    }

    /// Append a big-endian `uint32_t` (4 bytes).
    [[nodiscard]] std::optional<CodecError> write_u32_be(std::uint32_t v) noexcept {
        std::uint8_t buf[4] = {
            static_cast<std::uint8_t>(v >> 24),
            static_cast<std::uint8_t>(v >> 16),
            static_cast<std::uint8_t>(v >> 8),
            static_cast<std::uint8_t>(v),
        };
        return write_bytes(buf, 4);
    }

    /// Append a little-endian `uint64_t` (8 bytes).
    [[nodiscard]] std::optional<CodecError> write_u64_le(std::uint64_t v) noexcept {
        std::uint8_t buf[8] = {
            static_cast<std::uint8_t>(v),       static_cast<std::uint8_t>(v >> 8),  static_cast<std::uint8_t>(v >> 16),
            static_cast<std::uint8_t>(v >> 24), static_cast<std::uint8_t>(v >> 32), static_cast<std::uint8_t>(v >> 40),
            static_cast<std::uint8_t>(v >> 48), static_cast<std::uint8_t>(v >> 56),
        };
        return write_bytes(buf, 8);
    }

    /// Append a big-endian `uint64_t` (8 bytes).
    [[nodiscard]] std::optional<CodecError> write_u64_be(std::uint64_t v) noexcept {
        std::uint8_t buf[8] = {
            static_cast<std::uint8_t>(v >> 56), static_cast<std::uint8_t>(v >> 48), static_cast<std::uint8_t>(v >> 40),
            static_cast<std::uint8_t>(v >> 32), static_cast<std::uint8_t>(v >> 24), static_cast<std::uint8_t>(v >> 16),
            static_cast<std::uint8_t>(v >> 8),  static_cast<std::uint8_t>(v),
        };
        return write_bytes(buf, 8);
    }

    /// Append `value` as a base-128 VLE of `max_bits` payload width. The
    /// write-side counterpart of SceCursor::read_vle_inner: leading
    /// bytes carry 7 data bits + a continuation flag; the final byte
    /// (after at most VLE_LEN-1 continuation bytes) carries a full 8 data
    /// bits with no flag, so a u64 caps at 9 bytes — canonical Zenoh
    /// ZInt (RFC §synth-5-B Appendix B). VLE_LEN = ceil((max_bits-1)/7).
    [[nodiscard]] std::optional<CodecError> write_vle_inner(std::uint64_t value, std::uint32_t max_bits) noexcept {
        const std::uint32_t cont_max = (max_bits - 1 + 6) / 7 - 1;
        std::uint64_t v = value;
        std::uint32_t n = 0;
        while (v >= 0x80 && n < cont_max) {
            if (auto _e = write_u8(static_cast<std::uint8_t>((v & 0x7F) | 0x80))) {
                return _e;
            }
            v >>= 7;
            ++n;
        }
        return write_u8(static_cast<std::uint8_t>(v));
    }

    [[nodiscard]] std::optional<CodecError> write_vle_u16(std::uint16_t v) noexcept {
        return write_vle_inner(v, 16);
    }

    [[nodiscard]] std::optional<CodecError> write_vle_u32(std::uint32_t v) noexcept {
        return write_vle_inner(v, 32);
    }

    [[nodiscard]] std::optional<CodecError> write_vle_u64(std::uint64_t v) noexcept {
        return write_vle_inner(v, 64);
    }

    /// The largest value a QUIC variable-length integer holds, `2^62 - 1`
    /// (RFC 9000 §16, docs/adr/0198).
    static constexpr std::uint64_t kQuicVarintMax = 0x3FFFFFFFFFFFFFFFULL;

    /// Append `value` as a QUIC variable-length integer of the shortest
    /// length that holds it: one byte below 2^6, two below 2^14, four below
    /// 2^30, eight from there (RFC 9000 §16, docs/adr/0198). The write-side
    /// counterpart of SceCursor::read_quic_varint_inner. A value past
    /// `2^62 - 1` has no encoding and is refused as `VleWidthOverflow`,
    /// writing nothing; the integer is handed to `write_bytes` whole.
    [[nodiscard]] std::optional<CodecError> write_quic_varint_inner(std::uint64_t value) noexcept {
        if (value > kQuicVarintMax) {
            return CodecError::VleWidthOverflow;
        }
        std::size_t len = 8;
        std::uint8_t prefix = 0xC0;
        if (value < (std::uint64_t{1} << 6)) {
            len = 1;
            prefix = 0x00;
        } else if (value < (std::uint64_t{1} << 14)) {
            len = 2;
            prefix = 0x40;
        } else if (value < (std::uint64_t{1} << 30)) {
            len = 4;
            prefix = 0x80;
        }
        std::uint8_t buf[8] = {};
        for (std::size_t i = 0; i < len; ++i) {
            buf[i] = static_cast<std::uint8_t>(value >> (8 * (len - 1 - i)));
        }
        buf[0] = static_cast<std::uint8_t>(buf[0] | prefix);
        return write_bytes(buf, len);
    }

    [[nodiscard]] std::optional<CodecError> write_quic_varint_u8(std::uint8_t v) noexcept {
        return write_quic_varint_inner(v);
    }

    [[nodiscard]] std::optional<CodecError> write_quic_varint_u16(std::uint16_t v) noexcept {
        return write_quic_varint_inner(v);
    }

    [[nodiscard]] std::optional<CodecError> write_quic_varint_u32(std::uint32_t v) noexcept {
        return write_quic_varint_inner(v);
    }

    [[nodiscard]] std::optional<CodecError> write_quic_varint_u64(std::uint64_t v) noexcept {
        return write_quic_varint_inner(v);
    }
};

/// Heap-backed sink over a caller-owned `std::vector<uint8_t>&`. The
/// vector grows on demand, so `write_bytes` never returns
/// `BufferOverflow` — the implementation is effectively infallible.
/// The natural sink for std consumers and the engine behind the
/// generated `encode_to_vec()` facade.
class VectorSink final : public SceSink {
public:
    explicit VectorSink(std::vector<std::uint8_t> &dst) noexcept : dst_(dst), start_len_(dst.size()) {}

    [[nodiscard]] std::optional<CodecError> write_bytes(const std::uint8_t *data, std::size_t n) noexcept override {
        dst_.insert(dst_.end(), data, data + n);
        return std::nullopt;
    }

    [[nodiscard]] std::size_t position() const noexcept override {
        return dst_.size() - start_len_;
    }

private:
    std::vector<std::uint8_t> &dst_;
    std::size_t start_len_;
};

/// Bounded sink over a caller-owned raw byte buffer + capacity. Raises
/// `CodecError::BufferOverflow` when a write would exceed `cap`. The
/// natural sink for DMA / fixed-frame call sites where the destination
/// storage is owned by an upstream peripheral driver.
class SpanSink final : public SceSink {
public:
    SpanSink(std::uint8_t *buf, std::size_t cap) noexcept : buf_(buf), cap_(cap), pos_(0) {}

    [[nodiscard]] std::optional<CodecError> write_bytes(const std::uint8_t *data, std::size_t n) noexcept override {
        if (cap_ - pos_ < n) {
            return CodecError::BufferOverflow;
        }
        // An empty byte string may be viewed through a null pointer, which
        // `memcpy` must not be given even for no bytes.
        if (n == 0) {
            return std::nullopt;
        }
        std::memcpy(buf_ + pos_, data, n);
        pos_ += n;
        return std::nullopt;
    }

    [[nodiscard]] std::size_t position() const noexcept override {
        return pos_;
    }

    /// Remaining capacity from current position to end of buffer.
    [[nodiscard]] std::size_t remaining() const noexcept {
        return cap_ - pos_;
    }

private:
    std::uint8_t *buf_;
    std::size_t cap_;
    std::size_t pos_;
};

/// A sink that keeps no byte and counts each one written: what an encode runs
/// a part of the frame over first, where the frame states how many bytes that
/// part encodes to before the part itself (docs/adr/0058 §3, docs/adr/0081
/// §1). It never fails, and its position is the count.
class CountingSink final : public SceSink {
public:
    [[nodiscard]] std::optional<CodecError> write_bytes(const std::uint8_t *data, std::size_t n) noexcept override {
        (void)data;
        count_ += n;
        return std::nullopt;
    }

    [[nodiscard]] std::size_t position() const noexcept override {
        return count_;
    }

private:
    std::size_t count_ = 0;
};

namespace Detail {

/// Whether `T` is a `std::variant` of `N` alternatives: what a source presents
/// a variant codec's body as, its alternative `i` a source of the codec of the
/// variant's arm `i` (docs/adr/0081 step 4).
template <typename T, std::size_t N> struct IsVariantOf : std::false_type {};

template <typename... A, std::size_t N>
struct IsVariantOf<std::variant<A...>, N> : std::bool_constant<sizeof...(A) == N> {};

}  // namespace Detail

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_CODEC_H
