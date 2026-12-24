// SCE-MAP: codec_zenoh_decl_ext_keyexpr_inner:65 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_ZENOH_DECL_EXT_KEYEXPR_INNER_H
#define SCE_FORGE_CODEC_ZENOH_DECL_EXT_KEYEXPR_INNER_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"

namespace SCE::Generated::CodecZenohDeclExtKeyexprInner {

/// The elements a value of `CodecZenohDeclExtKeyexprInner` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_inner_header {
void inner_header() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.inner_header())) -> decltype(s.inner_header()) {
    return s.inner_header();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(inner_header(s))) -> decltype(inner_header(s)) {
    return inner_header(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_inner_header
/// The `inner_header` element of a source.
inline constexpr detail_inner_header::Read inner_header{};
namespace detail_id {
void id() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.id())) -> decltype(s.id()) {
    return s.id();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(id(s))) -> decltype(id(s)) {
    return id(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_id
/// The `id` element of a source.
inline constexpr detail_id::Read id{};
namespace detail_suffix {
void suffix() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.suffix())) -> decltype(s.suffix()) {
    return s.suffix();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(suffix(s))) -> decltype(suffix(s)) {
    return suffix(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_suffix
/// The `suffix` element of a source.
inline constexpr detail_suffix::Read suffix{};
}  // namespace source

/// Whether `S` presents every element of `CodecZenohDeclExtKeyexprInner`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::inner_header(std::declval<const S&>())), decltype(source::id(std::declval<const S&>())), decltype(source::suffix(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::inner_header(std::declval<const S&>())), uint8_t>, std::is_convertible<decltype(source::id(std::declval<const S&>())), uint64_t>, std::is_convertible<decltype(source::suffix(std::declval<const S&>())), std::optional<::SCE::Forge::Bytes<65535>>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::inner_header(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<uint64_t>(source::id(std::declval<const S&>()))) && noexcept(::SCE::Forge::Detail::converts_to<std::optional<::SCE::Forge::Bytes<65535>>>(source::suffix(std::declval<const S&>())))> {};

/// One-bit flags of `CodecZenohDeclExtKeyexprInner` a parent may set in place of the ones a value
/// presents, such as the flag a chain whose entries are `CodecZenohDeclExtKeyexprInner` ends them
/// on, which the chain derives from where each entry stands.
struct Overrides {
    /// The `M` flag of `inner_header`, where a parent sets it.
    std::optional<bool> inner_header_m;
};

/// The encode of `CodecZenohDeclExtKeyexprInner` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w, const Overrides& overrides = Overrides{}) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecZenohDeclExtKeyexprInner: inner_header, id, suffix");
        const auto& _r_suffix = source::suffix(src);
        const std::optional<::SCE::Forge::Bytes<65535>> _e_suffix = _r_suffix;
        std::uint64_t _f_inner_header = static_cast<std::uint64_t>(source::inner_header(src));
        _f_inner_header = (_f_inner_header & ~0x1ull) | static_cast<std::uint64_t>(_e_suffix.has_value());
        if (overrides.inner_header_m.has_value()) {
            _f_inner_header = (_f_inner_header & ~0x2ull) | (static_cast<std::uint64_t>(*overrides.inner_header_m) << 1);
        }
        const uint8_t _c_inner_header = static_cast<uint8_t>(_f_inner_header);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(_c_inner_header)); _e) return _e;
        if (auto _e = w.write_vle_u64(static_cast<std::uint64_t>(source::id(src))); _e) return _e;
        if (_e_suffix) {
            if (auto _e = w.write_bytes(_e_suffix->data(), _e_suffix->size()); _e) return _e;
        }
        return std::nullopt;
    }
};

/// Whether the frame a source of `CodecZenohDeclExtKeyexprInner` encodes to ends with a read to
/// the end of the frame, which a codec that holds the value before another
/// read refuses (docs/adr/0102, amendment of 2026-12-22).
template <class S>
[[nodiscard]] bool reads_to_end(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecZenohDeclExtKeyexprInner");
    (void)src;
    return static_cast<std::optional<::SCE::Forge::Bytes<65535>>>(source::suffix(src)).has_value();
}

struct CodecZenohDeclExtKeyexprInner {
    CodecZenohDeclExtKeyexprInner() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecZenohDeclExtKeyexprInner(uint8_t inner_header, uint64_t id, std::optional<::SCE::Forge::Bytes<65535>> suffix)
        : inner_header_(inner_header), id_(id), suffix_(suffix) {}
    /// The `inner_header` element.
    [[nodiscard]] constexpr uint8_t inner_header() const noexcept { return inner_header_; }
    /// The `id` element.
    [[nodiscard]] constexpr uint64_t id() const noexcept { return id_; }
    /// The `suffix` element, where a gate leaves it in.
    [[nodiscard]] std::optional<::SCE::Forge::Bytes<65535>> suffix() const noexcept { if (!suffix_) { return std::nullopt; } return ::SCE::Forge::Bytes<65535>(*suffix_); }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecZenohDeclExtKeyexprInner> decode(::SCE::Forge::SceCursor& cursor) {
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
        uint8_t inner_header;
        {
            const std::uint8_t* raw = cursor.peek_slice(1);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            inner_header = static_cast<uint8_t>(raw[0]);
            if (!cursor.advance(1)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        auto id_read = cursor.read_vle_u64();
        if (!id_read.has_value()) return id_read.error();
        auto id = static_cast<std::uint64_t>(*id_read);
        std::optional<std::vector<uint8_t>> suffix;
        if ((inner_header & 0x01) != 0) {
            std::size_t _n = cursor.remaining();
            if (!::SCE::Forge::length_within_bound(_n, 65535)) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
            const std::uint8_t* raw = cursor.peek_slice(_n);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            suffix.emplace(raw, raw + _n);
            if (!cursor.advance(_n)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        std::optional<::SCE::Forge::Bytes<65535>> _b_suffix;
        if (suffix) {
            _b_suffix = ::SCE::Forge::Bytes<65535>::make(*suffix);
            if (!_b_suffix) {
                return ::SCE::Forge::CodecError::LengthOutOfRange;
            }
        }
        CodecZenohDeclExtKeyexprInner _decoded{
            /*inner_header=*/inner_header,
            /*id=*/id,
            /*suffix=*/_b_suffix,
        };
        return _decoded;
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors.
    // Single-bit (width=1) reads as bool; multi-bit (width>=2) reads as
    // the smallest unsigned integer type that fits the range. Setters
    // mask + shift on the way in so out-of-range callers can't corrupt
    // sibling bits. Wire layout is unchanged.
    bool n() const noexcept {
        return (this->inner_header_ & 0x01) != 0;
    }

    void set_n(bool v) noexcept {
        if (v) {
            this->inner_header_ = static_cast<uint8_t>(this->inner_header_ | 0x01);
        } else {
            this->inner_header_ = static_cast<uint8_t>(this->inner_header_ & static_cast<uint8_t>(~0x01));
        }
    }

    bool m() const noexcept {
        return (this->inner_header_ & 0x02) != 0;
    }

    void set_m(bool v) noexcept {
        if (v) {
            this->inner_header_ = static_cast<uint8_t>(this->inner_header_ | 0x02);
        } else {
            this->inner_header_ = static_cast<uint8_t>(this->inner_header_ & static_cast<uint8_t>(~0x02));
        }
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
    uint8_t inner_header_{};
    uint64_t id_{};
    std::optional<::SCE::Forge::Bounded<std::vector<std::uint8_t>, 65535>> suffix_{};
};

}  // namespace SCE::Generated::CodecZenohDeclExtKeyexprInner

#endif  // SCE_FORGE_CODEC_ZENOH_DECL_EXT_KEYEXPR_INNER_H
