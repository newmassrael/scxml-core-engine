// SCE-MAP: codec_length_ref_dotted_basic:27 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_LENGTH_REF_DOTTED_BASIC_H
#define SCE_FORGE_CODEC_LENGTH_REF_DOTTED_BASIC_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"

namespace SCE::Generated::CodecLengthRefDottedBasic {

/// The elements a value of `CodecLengthRefDottedBasic` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_carrier {
void carrier() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.carrier())) -> decltype(s.carrier()) {
    return s.carrier();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(carrier(s))) -> decltype(carrier(s)) {
    return carrier(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_carrier
/// The `carrier` element of a source.
inline constexpr detail_carrier::Read carrier{};
namespace detail_payload {
void payload() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.payload())) -> decltype(s.payload()) {
    return s.payload();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(payload(s))) -> decltype(payload(s)) {
    return payload(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_payload
/// The `payload` element of a source.
inline constexpr detail_payload::Read payload{};
}  // namespace source

/// Whether `S` presents every element of `CodecLengthRefDottedBasic`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::carrier(std::declval<const S&>())), decltype(source::payload(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::carrier(std::declval<const S&>())), uint8_t>, std::is_convertible<decltype(source::payload(std::declval<const S&>())), ::SCE::Forge::Bytes<15>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::carrier(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<::SCE::Forge::Bytes<15>>(source::payload(std::declval<const S&>())))> {};

/// The encode of `CodecLengthRefDottedBasic` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecLengthRefDottedBasic: carrier, payload");
        const auto& _r_payload = source::payload(src);
        const ::SCE::Forge::Bytes<15> _e_payload = _r_payload;
        std::uint64_t _f_carrier = static_cast<std::uint64_t>(source::carrier(src));
        _f_carrier = (_f_carrier & ~0xF0ull) | (static_cast<std::uint64_t>(_e_payload.size()) << 4);
        const uint8_t _c_carrier = static_cast<uint8_t>(_f_carrier);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(_c_carrier)); _e) return _e;
        if (auto _e = w.write_bytes(_e_payload.data(), _e_payload.size()); _e) return _e;
        return std::nullopt;
    }
};

struct CodecLengthRefDottedBasic {
    CodecLengthRefDottedBasic() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecLengthRefDottedBasic(uint8_t carrier, ::SCE::Forge::Bytes<15> payload)
        : carrier_(carrier), payload_(payload) {}
    /// The `carrier` element.
    [[nodiscard]] constexpr uint8_t carrier() const noexcept { return carrier_; }
    /// The `payload` element.
    [[nodiscard]] ::SCE::Forge::Bytes<15> payload() const noexcept { return payload_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecLengthRefDottedBasic> decode(::SCE::Forge::SceCursor& cursor) {
        std::size_t _frame_len = cursor.remaining();
        if (_frame_len < 1) return ::SCE::Forge::CodecError::NeedMoreBytes;
        const std::uint8_t* raw = cursor.peek_slice(_frame_len);
        if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
        uint8_t carrier = raw[0];
        if (_frame_len < static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF))) return ::SCE::Forge::CodecError::NeedMoreBytes;
        std::vector<uint8_t> payload = std::vector<uint8_t>(raw + 1, raw + 1 + ((carrier >> 4) & 0xF));
        const auto _b_payload = ::SCE::Forge::Bytes<15>::make(payload);
        if (!_b_payload) {
            return ::SCE::Forge::CodecError::LengthOutOfRange;
        }
        CodecLengthRefDottedBasic _decoded{
            /*carrier=*/carrier,
            /*payload=*/*_b_payload,
        };
        // The bytes it read and no more (RFC §synth-5-B B3, as the Rust decode does): the
        // end of the last length-ref field, at least the fixed fields' bytes, so that a
        // codec holding this one as a body, an entry or an arm decodes on after it.
        std::size_t _consumed = 1;
        if (static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF)) > _consumed) {
            _consumed = static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF));
        }
        if (!cursor.advance(_consumed)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        return _decoded;
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors.
    // Single-bit (width=1) reads as bool; multi-bit (width>=2) reads as
    // the smallest unsigned integer type that fits the range. Setters
    // mask + shift on the way in so out-of-range callers can't corrupt
    // sibling bits. Wire layout is unchanged.
    uint8_t hdr() const noexcept {
        return static_cast<uint8_t>(
            (this->carrier_ >> 0) & static_cast<uint8_t>(0x0F)
        );
    }

    void set_hdr(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x0F) << 0
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x0F)) << 0
            );
        this->carrier_ = static_cast<uint8_t>(
            (this->carrier_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    uint8_t payload_len() const noexcept {
        return static_cast<uint8_t>(
            (this->carrier_ >> 4) & static_cast<uint8_t>(0x0F)
        );
    }

    void set_payload_len(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x0F) << 4
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x0F)) << 4
            );
        this->carrier_ = static_cast<uint8_t>(
            (this->carrier_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SpanSink` that holds every frame.
    static constexpr std::size_t MAX_ENCODED_BYTES = 16;

    /// Encode `self` into the caller-owned sink. Returns
    /// `CodecError::BufferOverflow` from a bounded sink when the
    /// destination has insufficient remaining capacity; growable sinks
    /// (e.g. `VectorSink`) are effectively infallible.
    [[nodiscard]] std::optional<::SCE::Forge::CodecError> encode(::SCE::Forge::SceSink& w) const noexcept {
        // The encode over any source of the codec, this value one of them,
        // handed the inputs the caller hands this encode.
        return Wire::encode_source(*this, w);
    }

    /// Heap-backed convenience facade. Pre-reserves `MAX_ENCODED_BYTES`
    /// so the worst-case write path performs at most one allocation,
    /// then delegates to `encode` over a `VectorSink`. Returns the
    /// freshly-encoded byte vector. Callers targeting zero-alloc hot
    /// paths should call `encode` directly against a caller-owned sink.
    [[nodiscard]] std::vector<std::uint8_t> encode_to_vec() const {
        std::vector<std::uint8_t> _sce_v;
        _sce_v.reserve(MAX_ENCODED_BYTES);
        ::SCE::Forge::VectorSink _sce_sink(_sce_v);
        (void)encode(_sce_sink);
        return _sce_v;
    }

private:
    uint8_t carrier_{};
    ::SCE::Forge::Bounded<std::vector<std::uint8_t>, 15> payload_{};
};

/// A value of `CodecLengthRefDottedBasic` that owns no bytes (docs/adr/0233, D9 step 2): its
/// elements, presented by the same accessors, but the byte string is the view
/// of the bytes it was decoded from, where they lie, and no copy. It is good for
/// as long as those bytes stand, and is read, neither kept nor encoded:
/// `CodecLengthRefDottedBasic` is the value that owns its bytes.
struct CodecLengthRefDottedBasicBorrowed {
    CodecLengthRefDottedBasicBorrowed() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecLengthRefDottedBasicBorrowed(uint8_t carrier, ::SCE::Forge::Bytes<15> payload)
        : carrier_(carrier), payload_(payload) {}
    /// The `carrier` element.
    [[nodiscard]] constexpr uint8_t carrier() const noexcept { return carrier_; }
    /// The `payload` element.
    [[nodiscard]] ::SCE::Forge::Bytes<15> payload() const noexcept { return payload_; }

    /// Decode the next frame from `cursor` as `CodecLengthRefDottedBasic::decode` does,
    /// viewing the byte string where it lies in the frame and copying none of
    /// it: the same frames are refused, each with the same `CodecError`, and
    /// the cursor is moved by the same bytes.
    static ::SCE::Forge::Decoded<CodecLengthRefDottedBasicBorrowed> decode(::SCE::Forge::SceCursor& cursor) {
        std::size_t _frame_len = cursor.remaining();
        if (_frame_len < 1) return ::SCE::Forge::CodecError::NeedMoreBytes;
        const std::uint8_t* raw = cursor.peek_slice(_frame_len);
        if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
        uint8_t carrier = raw[0];
        if (_frame_len < static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF))) return ::SCE::Forge::CodecError::NeedMoreBytes;
        const ::SCE::Forge::Span<const std::uint8_t> payload = ::SCE::Forge::Span<const std::uint8_t>(raw + 1, static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF)) - 1);
        const auto _b_payload = ::SCE::Forge::Bytes<15>::make(payload);
        if (!_b_payload) {
            return ::SCE::Forge::CodecError::LengthOutOfRange;
        }
        CodecLengthRefDottedBasicBorrowed _decoded{
            /*carrier=*/carrier,
            /*payload=*/*_b_payload,
        };
        // The bytes it read and no more (RFC §synth-5-B B3, as the Rust decode does): the
        // end of the last length-ref field, at least the fixed fields' bytes, so that a
        // codec holding this one as a body, an entry or an arm decodes on after it.
        std::size_t _consumed = 1;
        if (static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF)) > _consumed) {
            _consumed = static_cast<std::size_t>(1 + ((carrier >> 4) & 0xF));
        }
        if (!cursor.advance(_consumed)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        return _decoded;
    }

private:
    uint8_t carrier_{};
    ::SCE::Forge::Bytes<15> payload_{};
};

}  // namespace SCE::Generated::CodecLengthRefDottedBasic

#endif  // SCE_FORGE_CODEC_LENGTH_REF_DOTTED_BASIC_H
