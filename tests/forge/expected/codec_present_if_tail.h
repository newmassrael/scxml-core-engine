// SCE-MAP: codec_present_if_tail:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_PRESENT_IF_TAIL_H
#define SCE_FORGE_CODEC_PRESENT_IF_TAIL_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"

namespace SCE::Generated::CodecPresentIfTail {

/// The elements a value of `CodecPresentIfTail` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_flags {
void flags() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.flags())) -> decltype(s.flags()) {
    return s.flags();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(flags(s))) -> decltype(flags(s)) {
    return flags(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_flags
/// The `flags` element of a source.
inline constexpr detail_flags::Read flags{};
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

/// Whether `S` presents every element of `CodecPresentIfTail`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::flags(std::declval<const S&>())), decltype(source::payload(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::flags(std::declval<const S&>())), uint8_t>, std::is_convertible<decltype(source::payload(std::declval<const S&>())), std::optional<::SCE::Forge::Bytes<64>>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::flags(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<std::optional<::SCE::Forge::Bytes<64>>>(source::payload(std::declval<const S&>())))> {};

/// The encode of `CodecPresentIfTail` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecPresentIfTail: flags, payload");
        const auto& _r_payload = source::payload(src);
        const std::optional<::SCE::Forge::Bytes<64>> _e_payload = _r_payload;
        std::uint64_t _f_flags = static_cast<std::uint64_t>(source::flags(src));
        _f_flags = (_f_flags & ~0x1ull) | static_cast<std::uint64_t>(_e_payload.has_value());
        const uint8_t _c_flags = static_cast<uint8_t>(_f_flags);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(_c_flags)); _e) return _e;
        if (_e_payload) {
            if (auto _e = w.write_bytes(_e_payload->data(), _e_payload->size()); _e) return _e;
        }
        return std::nullopt;
    }
};

/// Whether the frame a source of `CodecPresentIfTail` encodes to ends with a read to
/// the end of the frame, which a codec that holds the value before another
/// read refuses (docs/adr/0102, amendment of 2026-12-22).
template <class S>
[[nodiscard]] bool reads_to_end(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecPresentIfTail");
    (void)src;
    return static_cast<std::optional<::SCE::Forge::Bytes<64>>>(source::payload(src)).has_value();
}

struct CodecPresentIfTail {
    CodecPresentIfTail() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecPresentIfTail(uint8_t flags, std::optional<::SCE::Forge::Bytes<64>> payload)
        : flags_(flags), payload_(payload) {}
    /// The `flags` element.
    [[nodiscard]] constexpr uint8_t flags() const noexcept { return flags_; }
    /// The `payload` element, where a gate leaves it in.
    [[nodiscard]] std::optional<::SCE::Forge::Bytes<64>> payload() const noexcept { if (!payload_) { return std::nullopt; } return ::SCE::Forge::Bytes<64>(*payload_); }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecPresentIfTail> decode(::SCE::Forge::SceCursor& cursor) {
        // Streaming cursor decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the cursor and
        // advances past exactly what it consumed. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`.
        uint8_t flags;
        {
            const std::uint8_t* raw = cursor.peek_slice(1);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            flags = static_cast<uint8_t>(raw[0]);
            if (!cursor.advance(1)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        std::optional<std::vector<uint8_t>> payload;
        if ((flags & 0x01) != 0) {
            std::size_t _n = cursor.remaining();
            if (!::SCE::Forge::length_within_bound(_n, 64)) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
            const std::uint8_t* raw = cursor.peek_slice(_n);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            payload.emplace(raw, raw + _n);
            if (!cursor.advance(_n)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        std::optional<::SCE::Forge::Bytes<64>> _b_payload;
        if (payload) {
            _b_payload = ::SCE::Forge::Bytes<64>::make(*payload);
            if (!_b_payload) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
        }
        CodecPresentIfTail _decoded{
            /*flags=*/flags,
            /*payload=*/_b_payload,
        };
        return _decoded;
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors.
    // Single-bit (width=1) reads as bool; multi-bit (width>=2) reads as
    // the smallest unsigned integer type that fits the range. Setters
    // mask + shift on the way in so out-of-range callers can't corrupt
    // sibling bits. Wire layout is unchanged.
    bool has_payload() const noexcept {
        return (this->flags_ & 0x01) != 0;
    }

    void set_has_payload(bool v) noexcept {
        if (v) {
            this->flags_ = static_cast<uint8_t>(this->flags_ | 0x01);
        } else {
            this->flags_ = static_cast<uint8_t>(this->flags_ & static_cast<uint8_t>(~0x01));
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SpanSink` that holds every frame.
    static constexpr std::size_t MAX_ENCODED_BYTES = 65;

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
    uint8_t flags_{};
    std::optional<::SCE::Forge::Bounded<std::vector<std::uint8_t>, 64>> payload_{};
};

}  // namespace SCE::Generated::CodecPresentIfTail

#endif  // SCE_FORGE_CODEC_PRESENT_IF_TAIL_H
