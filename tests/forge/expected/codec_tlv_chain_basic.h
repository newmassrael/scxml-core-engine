// SCE-MAP: codec_tlv_chain_basic:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_TLV_CHAIN_BASIC_H
#define SCE_FORGE_CODEC_TLV_CHAIN_BASIC_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"
#include "codec_tlv_entry.h"

namespace SCE::Generated::CodecTlvChainBasic {

/// The elements a value of `CodecTlvChainBasic` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_header_flags {
void header_flags() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.header_flags())) -> decltype(s.header_flags()) {
    return s.header_flags();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(header_flags(s))) -> decltype(header_flags(s)) {
    return header_flags(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_header_flags
/// The `header_flags` element of a source.
inline constexpr detail_header_flags::Read header_flags{};
namespace detail_extensions {
void extensions() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.extensions())) -> decltype(s.extensions()) {
    return s.extensions();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(extensions(s))) -> decltype(extensions(s)) {
    return extensions(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_extensions
/// The `extensions` element of a source.
inline constexpr detail_extensions::Read extensions{};
}  // namespace source

/// Whether `R` is a list a source may present for `extensions`: held to bounds
/// within its own, of any type, each entry a source of the entry codec.
template <class R, class = void>
struct is_extensions_list : std::false_type {};
template <class R>
struct is_extensions_list<R, std::enable_if_t<::SCE::Forge::Detail::IsBoundedWithin<R, 8>::value>>
    : ::SCE::Generated::CodecTlvEntry::is_source<::SCE::Forge::Detail::ElementOf<R>> {};

/// Whether `S` presents every element of `CodecTlvChainBasic`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::header_flags(std::declval<const S&>())), decltype(source::extensions(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::header_flags(std::declval<const S&>())), uint8_t>, is_extensions_list<std::decay_t<decltype(source::extensions(std::declval<const S&>()))>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::header_flags(std::declval<const S&>()))) && noexcept(source::extensions(std::declval<const S&>())) && ::SCE::Generated::CodecTlvEntry::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype(source::extensions(std::declval<const S&>()))>>>::value> {};

/// The encode of `CodecTlvChainBasic` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecTlvChainBasic: header_flags, extensions");
        const auto& _r_extensions = source::extensions(src);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(source::header_flags(src))); _e) return _e;
        for (const auto& _x : _r_extensions) {
            if (auto _e = ::SCE::Generated::CodecTlvEntry::Wire::encode_source(_x, w); _e) return _e;
        }
        return std::nullopt;
    }
};

/// Whether the frame a source of `CodecTlvChainBasic` encodes to ends with a read to
/// the end of the frame, which a codec that holds the value before another
/// read refuses (docs/adr/0102, amendment of 2026-12-22).
template <class S>
[[nodiscard]] bool reads_to_end(const S& src) noexcept(is_nothrow_source<S>::value) {
    static_assert(is_source<S>::value, "S presents every element of CodecTlvChainBasic");
    (void)src;
    return true;
}

struct CodecTlvChainBasic {
    CodecTlvChainBasic() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecTlvChainBasic(uint8_t header_flags, ::SCE::Forge::List<::SCE::Generated::CodecTlvEntry::CodecTlvEntry, 8> extensions)
        : header_flags_(header_flags), extensions_(extensions) {}
    /// The `header_flags` element.
    [[nodiscard]] constexpr uint8_t header_flags() const noexcept { return header_flags_; }
    /// The `extensions` element, the entries it holds.
    [[nodiscard]] ::SCE::Forge::List<::SCE::Generated::CodecTlvEntry::CodecTlvEntry, 8> extensions() const noexcept { return extensions_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecTlvChainBasic> decode(::SCE::Forge::SceCursor& cursor) {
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
        uint8_t header_flags;
        {
            const std::uint8_t* raw = cursor.peek_slice(1);
            if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
            header_flags = static_cast<uint8_t>(raw[0]);
            if (!cursor.advance(1)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        }
        std::vector<::SCE::Generated::CodecTlvEntry::CodecTlvEntry> extensions;
        extensions.reserve(8);
        for (std::size_t _i = 0; _i < 8; ++_i) {
            if (cursor.remaining() == 0) break;
            auto _elem = ::SCE::Generated::CodecTlvEntry::CodecTlvEntry::decode(cursor);
            if (!_elem.has_value()) return _elem.error();
            extensions.push_back(*_elem);
        }
        if (cursor.remaining() > 0) { return ::SCE::Forge::CodecError::TooManyElements; }
        const auto _b_extensions = ::SCE::Forge::List<::SCE::Generated::CodecTlvEntry::CodecTlvEntry, 8>::make(extensions);
        if (!_b_extensions) {
            return ::SCE::Forge::CodecError::TooManyElements;
        }
        CodecTlvChainBasic _decoded{
            /*header_flags=*/header_flags,
            /*extensions=*/*_b_extensions,
        };
        return _decoded;
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SpanSink` that holds every frame.
    static constexpr std::size_t MAX_ENCODED_BYTES = 273;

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
    uint8_t header_flags_{};
    ::SCE::Forge::Bounded<std::vector<::SCE::Generated::CodecTlvEntry::CodecTlvEntry>, 8> extensions_{};
};

}  // namespace SCE::Generated::CodecTlvChainBasic

#endif  // SCE_FORGE_CODEC_TLV_CHAIN_BASIC_H
