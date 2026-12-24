// SCE-MAP: codec_zenoh_fragment:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_ZENOH_FRAGMENT_H
#define SCE_FORGE_CODEC_ZENOH_FRAGMENT_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"

namespace SCE::Generated::CodecZenohFragment {

/// The elements a value of `CodecZenohFragment` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_sn {
void sn() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.sn())) -> decltype(s.sn()) {
    return s.sn();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(sn(s))) -> decltype(sn(s)) {
    return sn(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_sn
/// The `sn` element of a source.
inline constexpr detail_sn::Read sn{};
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

/// Whether `S` presents every element of `CodecZenohFragment`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::sn(std::declval<const S&>())), decltype(source::payload(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::sn(std::declval<const S&>())), uint64_t>, std::is_convertible<decltype(source::payload(std::declval<const S&>())), ::SCE::Forge::Bytes<65536>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint64_t>(source::sn(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<::SCE::Forge::Bytes<65536>>(source::payload(std::declval<const S&>())))> {};

/// The encode of `CodecZenohFragment` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecZenohFragment: sn, payload");
        const auto& _r_payload = source::payload(src);
        const ::SCE::Forge::Bytes<65536> _e_payload = _r_payload;
        if (auto _e = w.write_vle_u64(static_cast<std::uint64_t>(source::sn(src))); _e) return _e;
        if (auto _e = w.write_bytes(_e_payload.data(), _e_payload.size()); _e) return _e;
        return std::nullopt;
    }
};

/// Whether the frame a source of `CodecZenohFragment` encodes to ends with a read to
/// the end of the frame, which a codec that holds the value before another
/// read refuses (docs/adr/0102, amendment of 2026-12-22).
template <class S>
[[nodiscard]] bool reads_to_end(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecZenohFragment");
    (void)src;
    return true;
}

struct CodecZenohFragment {
    CodecZenohFragment() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecZenohFragment(uint64_t sn, ::SCE::Forge::Bytes<65536> payload)
        : sn_(sn), payload_(payload) {}
    /// The `sn` element.
    [[nodiscard]] constexpr uint64_t sn() const noexcept { return sn_; }
    /// The `payload` element.
    [[nodiscard]] ::SCE::Forge::Bytes<65536> payload() const noexcept { return payload_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecZenohFragment> decode(::SCE::Forge::SceCursor& cursor) {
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
        auto sn_read = cursor.read_vle_u64();
        if (!sn_read.has_value()) return sn_read.error();
        auto sn = static_cast<std::uint64_t>(*sn_read);
        std::vector<uint8_t> payload;
        {
            std::size_t _n = cursor.remaining();
            if (!::SCE::Forge::length_within_bound(_n, 65536)) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
            const std::uint8_t* raw = cursor.peek_slice(_n);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            payload.assign(raw, raw + _n);
            if (!cursor.advance(_n)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        const auto _b_payload = ::SCE::Forge::Bytes<65536>::make(payload);
        if (!_b_payload) {
            return ::SCE::Forge::CodecError::LengthOutOfRange;
        }
        CodecZenohFragment _decoded{
            /*sn=*/sn,
            /*payload=*/*_b_payload,
        };
        return _decoded;
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SpanSink` that holds every frame.
    static constexpr std::size_t MAX_ENCODED_BYTES = 65545;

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
    uint64_t sn_{};
    ::SCE::Forge::Bounded<std::vector<std::uint8_t>, 65536> payload_{};
};

}  // namespace SCE::Generated::CodecZenohFragment

#endif  // SCE_FORGE_CODEC_ZENOH_FRAGMENT_H
