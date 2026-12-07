// SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#pragma once
#ifndef SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H
#define SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <variant>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"
#include "codec_repeat_elem.h"
#include "codec_variant_session_open.h"
#include "codec_variant_session_close.h"

namespace SCE::Generated::CodecQuicVarintPositions {

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. `std::variant` carries one of N arm bodies
// (each an imported codec type); the optional Default arm is a small
// struct that bundles the runtime tag value with the catch-all body.
struct CodecQuicVarintPositionsDefault {
    uint32_t tag;
    ::SCE::Generated::CodecVariantSessionClose::CodecVariantSessionClose body;
};
using CodecQuicVarintPositionsVariant = std::variant<
    ::SCE::Generated::CodecVariantSessionOpen::CodecVariantSessionOpen,
    ::SCE::Generated::CodecVariantSessionClose::CodecVariantSessionClose,
    CodecQuicVarintPositionsDefault
>;

/// The elements a value of `CodecQuicVarintPositions` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_offset {
void offset() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.offset())) -> decltype(s.offset()) {
    return s.offset();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(offset(s))) -> decltype(offset(s)) {
    return offset(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_offset
/// The `offset` element of a source.
inline constexpr detail_offset::Read offset{};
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
namespace detail_items {
void items() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.items())) -> decltype(s.items()) {
    return s.items();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(items(s))) -> decltype(items(s)) {
    return items(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_items
/// The `items` element of a source.
inline constexpr detail_items::Read items{};
namespace detail_inner {
void inner() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.inner())) -> decltype(s.inner()) {
    return s.inner();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(inner(s))) -> decltype(inner(s)) {
    return inner(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_inner
/// The `inner` element of a source.
inline constexpr detail_inner::Read inner{};
namespace detail_body {
void body() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.body())) -> decltype(s.body()) {
    return s.body();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(body(s))) -> decltype(body(s)) {
    return body(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_body
/// The `body` element of a source.
inline constexpr detail_body::Read body{};
}  // namespace source

/// Whether `R` is a list a source may present for `items`: held to bounds
/// within its own, of any type, each entry a source of the entry codec.
template <class R, class = void>
struct is_items_list : std::false_type {};
template <class R>
struct is_items_list<R, std::enable_if_t<::SCE::Forge::Detail::IsBoundedWithin<R, 4>::value>>
    : ::SCE::Generated::CodecRepeatElem::is_source<::SCE::Forge::Detail::ElementOf<R>> {};

/// Whether `D` is the catch-all arm of a source's body: the tag it holds,
/// and its body, a source of the catch-all's codec.
template <class D, class = void>
struct is_default_arm : std::false_type {};
template <class D>
struct is_default_arm<D, std::void_t<decltype(std::declval<const D&>().tag), decltype(std::declval<const D&>().body)>>
    : std::conjunction<std::is_convertible<decltype(std::declval<const D&>().tag), std::uint64_t>,
                       ::SCE::Generated::CodecVariantSessionClose::is_source<std::decay_t<decltype(std::declval<const D&>().body)>>> {};

/// Whether `R` is a body a source may present: the arm it holds, of a
/// `std::variant` of a source of each arm's codec in turn.
template <class R, class = void>
struct is_body : std::false_type {};
template <class R>
struct is_body<R, std::enable_if_t<::SCE::Forge::Detail::IsVariantOf<R, 3>::value>>
    : std::conjunction<::SCE::Generated::CodecVariantSessionOpen::is_source<std::variant_alternative_t<0, R>>, ::SCE::Generated::CodecVariantSessionClose::is_source<std::variant_alternative_t<1, R>>, is_default_arm<std::variant_alternative_t<2, R>>> {};

/// Whether `S` presents every element of `CodecQuicVarintPositions`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::offset(std::declval<const S&>())), decltype(source::payload(std::declval<const S&>())), decltype(source::items(std::declval<const S&>())), decltype(source::inner(std::declval<const S&>())), decltype(source::body(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::offset(std::declval<const S&>())), uint64_t>, std::is_convertible<decltype(source::payload(std::declval<const S&>())), ::SCE::Forge::Bytes<100>>, is_items_list<std::decay_t<decltype(source::items(std::declval<const S&>()))>>, ::SCE::Generated::CodecRepeatElem::is_source<std::decay_t<decltype(source::inner(std::declval<const S&>()))>>, is_body<std::decay_t<decltype(source::body(std::declval<const S&>()))>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint64_t>(source::offset(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<::SCE::Forge::Bytes<100>>(source::payload(std::declval<const S&>()))) && noexcept(source::items(std::declval<const S&>())) && ::SCE::Generated::CodecRepeatElem::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype(source::items(std::declval<const S&>()))>>>::value && noexcept(source::inner(std::declval<const S&>())) && ::SCE::Generated::CodecRepeatElem::is_nothrow_source<std::decay_t<decltype(source::inner(std::declval<const S&>()))>>::value && noexcept(source::body(std::declval<const S&>())) && ::SCE::Generated::CodecVariantSessionOpen::is_nothrow_source<std::variant_alternative_t<0, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantSessionClose::is_nothrow_source<std::variant_alternative_t<1, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantSessionClose::is_nothrow_source<std::decay_t<decltype(std::declval<const std::variant_alternative_t<2, std::decay_t<decltype(source::body(std::declval<const S&>()))>>&>().body)>>::value> {};

/// The encode of `CodecQuicVarintPositions` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). A value
/// the encoding cannot carry is refused before the first byte is written,
/// and it throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecQuicVarintPositions: offset, payload, items, inner, body");
        const auto& _r_body = source::body(src);
        const auto& _r_payload = source::payload(src);
        const ::SCE::Forge::Bytes<100> _e_payload = _r_payload;
        const auto& _r_items = source::items(src);
        const auto& _r_inner = source::inner(src);
        const uint16_t _d_payload_len = static_cast<uint16_t>(_e_payload.size());
        const uint8_t _d_count = static_cast<uint8_t>(_r_items.size());
        std::uint64_t _t_body = 0;
        switch (_r_body.index()) {
            case 0: _t_body = 1ull; break;
            case 1: _t_body = 16384ull; break;
            case 2: _t_body = static_cast<std::uint64_t>(std::get_if<2>(&_r_body)->tag); break;
            default: break;
        }
        const uint32_t _d_kind = static_cast<uint32_t>(_t_body);
        ::SCE::Forge::CountingSink _k_inner;
        (void)::SCE::Generated::CodecRepeatElem::Wire::encode_source(_r_inner, _k_inner);
        if (static_cast<std::uint64_t>(_k_inner.position()) > 0xFFFFFFFFull) return ::SCE::Forge::CodecError::LengthOutOfRange;
        const uint32_t _d_inner_len = static_cast<uint32_t>(_k_inner.position());
        if (static_cast<std::uint64_t>(source::offset(src)) > 0x3FFFFFFFFFFFFFFFull) return ::SCE::Forge::CodecError::VleWidthOverflow;
        if (auto _e = w.write_quic_varint_u64(static_cast<std::uint64_t>(source::offset(src))); _e) return _e;
        if (auto _e = w.write_quic_varint_u16(static_cast<std::uint16_t>(_d_payload_len)); _e) return _e;
        if (auto _e = w.write_bytes(_e_payload.data(), _e_payload.size()); _e) return _e;
        if (auto _e = w.write_quic_varint_u8(static_cast<std::uint8_t>(_d_count)); _e) return _e;
        for (const auto& _x : _r_items) {
            if (auto _e = ::SCE::Generated::CodecRepeatElem::Wire::encode_source(_x, w); _e) return _e;
        }
        if (auto _e = w.write_quic_varint_u32(static_cast<std::uint32_t>(_d_inner_len)); _e) return _e;
        if (auto _e = ::SCE::Generated::CodecRepeatElem::Wire::encode_source(_r_inner, w); _e) return _e;
        if (auto _e = w.write_quic_varint_u32(static_cast<std::uint32_t>(_d_kind)); _e) return _e;
        switch (_r_body.index()) {
            case 0:
                if (auto _e = ::SCE::Generated::CodecVariantSessionOpen::Wire::encode_source(*std::get_if<0>(&_r_body), w); _e) return _e;
                break;
            case 1:
                if (auto _e = ::SCE::Generated::CodecVariantSessionClose::Wire::encode_source(*std::get_if<1>(&_r_body), w); _e) return _e;
                break;
            case 2:
                if (auto _e = ::SCE::Generated::CodecVariantSessionClose::Wire::encode_source(std::get_if<2>(&_r_body)->body, w); _e) return _e;
                break;
            default: break;
        }
        return std::nullopt;
    }
};

/// The `payload_len` the frame of a source of `CodecQuicVarintPositions` carries, which its encode
/// derives from what it measures and no value holds (docs/adr/0081 §3).
template <class S>
[[nodiscard]] uint16_t wire_payload_len(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecQuicVarintPositions");
    const auto& _r_payload = source::payload(src);
    const ::SCE::Forge::Bytes<100> _e_payload = _r_payload;
    return static_cast<uint16_t>(_e_payload.size());
}

/// The `count` the frame of a source of `CodecQuicVarintPositions` carries, which its encode
/// derives from what it measures and no value holds (docs/adr/0081 §3).
template <class S>
[[nodiscard]] uint8_t wire_count(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecQuicVarintPositions");
    const auto& _r_items = source::items(src);
    return static_cast<uint8_t>(_r_items.size());
}

/// The `inner_len` the frame of a source of `CodecQuicVarintPositions` carries, which its encode
/// derives from what it measures and no value holds (docs/adr/0081 §3).
template <class S>
[[nodiscard]] uint32_t wire_inner_len(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecQuicVarintPositions");
    const auto& _r_inner = source::inner(src);
    ::SCE::Forge::CountingSink _k_inner;
    (void)::SCE::Generated::CodecRepeatElem::Wire::encode_source(_r_inner, _k_inner);
    return static_cast<uint32_t>(_k_inner.position());
}

/// The `kind` the frame of a source of `CodecQuicVarintPositions` carries, which its encode
/// derives from what it measures and no value holds (docs/adr/0081 §3).
template <class S>
[[nodiscard]] uint32_t wire_kind(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecQuicVarintPositions");
    const auto& _r_body = source::body(src);
    std::uint64_t _t_body = 0;
    switch (_r_body.index()) {
        case 0: _t_body = 1ull; break;
        case 1: _t_body = 16384ull; break;
        case 2: _t_body = static_cast<std::uint64_t>(std::get_if<2>(&_r_body)->tag); break;
        default: break;
    }
    return static_cast<uint32_t>(_t_body);
}

struct CodecQuicVarintPositions {
    CodecQuicVarintPositions() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecQuicVarintPositions(uint64_t offset, ::SCE::Forge::Bytes<100> payload, ::SCE::Forge::List<::SCE::Generated::CodecRepeatElem::CodecRepeatElem, 4> items, ::SCE::Generated::CodecRepeatElem::CodecRepeatElem inner, CodecQuicVarintPositionsVariant body)
        : offset_(offset), payload_(payload), items_(items), inner_(std::move(inner)), body_(std::move(body)) {}
    /// The `offset` element.
    [[nodiscard]] constexpr uint64_t offset() const noexcept { return offset_; }
    /// The `payload` element.
    [[nodiscard]] ::SCE::Forge::Bytes<100> payload() const noexcept { return payload_; }
    /// The `items` element, the entries it holds.
    [[nodiscard]] ::SCE::Forge::List<::SCE::Generated::CodecRepeatElem::CodecRepeatElem, 4> items() const noexcept { return items_; }
    /// The `inner` element, the body it holds.
    [[nodiscard]] const ::SCE::Generated::CodecRepeatElem::CodecRepeatElem& inner() const noexcept { return inner_; }
    /// The arm the value holds, each arm's body the value of its codec.
    [[nodiscard]] const CodecQuicVarintPositionsVariant& body() const noexcept { return body_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecQuicVarintPositions> decode(::SCE::Forge::SceCursor& cursor) {
        // RFC §synth-5-B peek-byte / streaming-prefix:
        // streaming prefix decode (variable-length fields supported via
        // per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        // mode additionally peeks the cursor's next byte for variant tag
        // without advancing — arm body decoder reads it as its own
        // header byte.
        auto offset_read = cursor.read_quic_varint_u64();
        if (!offset_read.has_value()) return offset_read.error();
        auto offset = static_cast<std::uint64_t>(*offset_read);
        auto payload_len_read = cursor.read_quic_varint_u16();
        if (!payload_len_read.has_value()) return payload_len_read.error();
        auto payload_len = static_cast<std::uint16_t>(*payload_len_read);
        std::vector<uint8_t> payload;
        {
            const auto _len = payload_len;
            if (_len > 100) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
            std::size_t _n = static_cast<std::size_t>(_len);
            const std::uint8_t* raw = cursor.peek_slice(_n);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            payload.assign(raw, raw + _n);
            if (!cursor.advance(_n)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        auto count_read = cursor.read_quic_varint_u8();
        if (!count_read.has_value()) return count_read.error();
        auto count = static_cast<std::uint8_t>(*count_read);
        std::vector<::SCE::Generated::CodecRepeatElem::CodecRepeatElem> items;
        if (count > 4) {
            return ::SCE::Forge::CodecError::TooManyElements;
        }
        items.reserve(cursor.entries_backed(count));
        for (auto _i = decltype(count){0}; _i < count; ++_i) {
            auto _elem = ::SCE::Generated::CodecRepeatElem::CodecRepeatElem::decode(cursor);
            if (!_elem.has_value()) return _elem.error();
            items.push_back(*_elem);
        }
        auto inner_len_read = cursor.read_quic_varint_u32();
        if (!inner_len_read.has_value()) return inner_len_read.error();
        auto inner_len = static_cast<std::uint32_t>(*inner_len_read);
        ::SCE::Generated::CodecRepeatElem::CodecRepeatElem inner;
        {
            std::size_t _len = static_cast<std::size_t>(inner_len);
            const std::uint8_t* _raw = cursor.peek_slice(_len);
            if (_raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            ::SCE::Forge::SceCursor _inner(_raw, _len);
            auto _emb = ::SCE::Generated::CodecRepeatElem::CodecRepeatElem::decode(_inner);
            if (!_emb.has_value()) return _emb.error();
            if (!cursor.advance(_len)) return ::SCE::Forge::CodecError::NeedMoreBytes;
            inner = std::move(*_emb);
        }
        auto kind_read = cursor.read_quic_varint_u32();
        if (!kind_read.has_value()) return kind_read.error();
        auto kind = static_cast<std::uint32_t>(*kind_read);
        // Dispatch on tag value into the matching arm body.
        CodecQuicVarintPositionsVariant body;
        switch (kind) {
            case 1: {
                auto _arm = ::SCE::Generated::CodecVariantSessionOpen::CodecVariantSessionOpen::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            case 16384: {
                auto _arm = ::SCE::Generated::CodecVariantSessionClose::CodecVariantSessionClose::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            default: {
                auto _arm = ::SCE::Generated::CodecVariantSessionClose::CodecVariantSessionClose::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = CodecQuicVarintPositionsDefault{
                    /*tag=*/kind,
                    /*body=*/*_arm,
                };
                break;
            }
        }
        const auto _b_items = ::SCE::Forge::List<::SCE::Generated::CodecRepeatElem::CodecRepeatElem, 4>::make(items);
        if (!_b_items) {
            return ::SCE::Forge::CodecError::TooManyElements;
        }
        const auto _b_payload = ::SCE::Forge::Bytes<100>::make(payload);
        if (!_b_payload) {
            return ::SCE::Forge::CodecError::LengthOutOfRange;
        }
        (void)payload_len;
        (void)count;
        (void)inner_len;
        (void)kind;
        CodecQuicVarintPositions _decoded{
            /*offset=*/offset,
            /*payload=*/*_b_payload,
            /*items=*/*_b_items,
            /*inner=*/std::move(inner),
            /*body=*/std::move(body),
        };
        return _decoded;
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VectorSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SpanSink` allocations.
    static constexpr std::size_t MAX_ENCODED_BYTES = 132;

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
    /// freshly-encoded byte vector, or `std::nullopt` when `encode`
    /// refuses the value before its first byte: a gated field and the
    /// `sce:present-if` that gates it contradict each other
    /// (`CodecError::PresentIfMismatch`), or a byte string, text or list
    /// lies outside its bound (`CodecError::LengthOutOfRange`,
    /// `CodecError::TooManyElements`). Callers that need the reason, and
    /// zero-alloc hot paths, call `encode` directly against a caller-owned
    /// sink.
    [[nodiscard]] std::optional<std::vector<std::uint8_t>> encode_to_vec() const {
        std::vector<std::uint8_t> _sce_v;
        _sce_v.reserve(MAX_ENCODED_BYTES);
        ::SCE::Forge::VectorSink _sce_sink(_sce_v);
        if (encode(_sce_sink)) {
            return std::nullopt;
        }
        return _sce_v;
    }

private:
    uint64_t offset_{};
    ::SCE::Forge::Bounded<std::vector<std::uint8_t>, 100> payload_{};
    ::SCE::Forge::Bounded<std::vector<::SCE::Generated::CodecRepeatElem::CodecRepeatElem>, 4> items_{};
    ::SCE::Generated::CodecRepeatElem::CodecRepeatElem inner_{};
    CodecQuicVarintPositionsVariant body_{std::in_place_index_t<1>{}};
};

}  // namespace SCE::Generated::CodecQuicVarintPositions

#endif  // SCE_FORGE_CODEC_QUIC_VARINT_POSITIONS_H
