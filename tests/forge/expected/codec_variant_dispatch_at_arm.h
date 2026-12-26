// SCE-MAP: codec_variant_dispatch_at_arm:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_CODEC_VARIANT_DISPATCH_AT_ARM_H
#define SCE_FORGE_CODEC_VARIANT_DISPATCH_AT_ARM_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <variant>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"
#include "codec_variant_tag_except_qos.h"
#include "codec_variant_tag_except_by_enc.h"

namespace SCE::Generated::CodecVariantDispatchAtArm {

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. `std::variant` carries one of N arm bodies
// (each an imported codec type); the optional Default arm is a small
// struct that bundles the runtime tag value with the catch-all body.
struct CodecVariantDispatchAtArmDefault {
    uint8_t tag;
    ::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc body;
};
using CodecVariantDispatchAtArmVariant = std::variant<
    ::SCE::Generated::CodecVariantTagExceptQos::CodecVariantTagExceptQos,
    ::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc,
    CodecVariantDispatchAtArmDefault
>;

/// The elements a value of `CodecVariantDispatchAtArm` presents, each read by name: the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares (docs/adr/0081, step 4).
namespace source {
namespace detail_header {
void header() = delete;
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.header())) -> decltype(s.header()) {
    return s.header();
}
template <class S>
constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept(header(s))) -> decltype(header(s)) {
    return header(s);
}
struct Read {
    template <class S>
    constexpr auto operator()(const S& s) const
        noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{})))
        -> decltype(read(s, ::SCE::Forge::PreferMember{})) {
        return read(s, ::SCE::Forge::PreferMember{});
    }
};
}  // namespace detail_header
/// The `header` element of a source.
inline constexpr detail_header::Read header{};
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

/// Whether `D` is the catch-all arm of a source's body: the tag it holds,
/// and its body, a source of the catch-all's codec.
template <class D, class = void>
struct is_default_arm : std::false_type {};
template <class D>
struct is_default_arm<D, std::void_t<decltype(std::declval<const D&>().tag), decltype(std::declval<const D&>().body)>>
    : std::conjunction<std::is_convertible<decltype(std::declval<const D&>().tag), std::uint64_t>,
                       ::SCE::Generated::CodecVariantTagExceptByEnc::is_source<std::decay_t<decltype(std::declval<const D&>().body)>>> {};

/// Whether `R` is a body a source may present: the arm it holds, of a
/// `std::variant` of a source of each arm's codec in turn.
template <class R, class = void>
struct is_body : std::false_type {};
template <class R>
struct is_body<R, std::enable_if_t<::SCE::Forge::Detail::IsVariantOf<R, 3>::value>>
    : std::conjunction<::SCE::Generated::CodecVariantTagExceptQos::is_source<std::variant_alternative_t<0, R>>, ::SCE::Generated::CodecVariantTagExceptByEnc::is_source<std::variant_alternative_t<1, R>>, is_default_arm<std::variant_alternative_t<2, R>>> {};

/// Whether `S` presents every element of `CodecVariantDispatchAtArm`, each convertible to
/// its type (a C++17 trait, ADR 0059 §3).
template <class S, class = void>
struct is_source : std::false_type {};
template <class S>
struct is_source<S, std::void_t<decltype(source::header(std::declval<const S&>())), decltype(source::body(std::declval<const S&>()))>>
    : std::conjunction<std::is_convertible<decltype(source::header(std::declval<const S&>())), uint8_t>, is_body<std::decay_t<decltype(source::body(std::declval<const S&>()))>>> {};

/// Whether reading every element of a source `S` throws nothing.
template <class S, class = void>
struct is_nothrow_source : std::false_type {};
template <class S>
struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::header(std::declval<const S&>()))) && noexcept(source::body(std::declval<const S&>())) && ::SCE::Generated::CodecVariantTagExceptQos::is_nothrow_source<std::variant_alternative_t<0, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptByEnc::is_nothrow_source<std::variant_alternative_t<1, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptByEnc::is_nothrow_source<std::decay_t<decltype(std::declval<const std::variant_alternative_t<2, std::decay_t<decltype(source::body(std::declval<const S&>()))>>&>().body)>>::value> {};

/// One-bit flags of `CodecVariantDispatchAtArm` a parent may set in place of the ones a value
/// presents, such as the flag a chain whose entries are `CodecVariantDispatchAtArm` ends them
/// on, which the chain derives from where each entry stands.
struct Overrides {
    /// The `more` flag of `header`, where a parent sets it.
    std::optional<bool> header_more;
};

/// The encode of `CodecVariantDispatchAtArm` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). A value
/// the encoding cannot carry is refused before the first byte is written,
/// and it throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w, const Overrides& overrides = Overrides{}) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecVariantDispatchAtArm: header, body");
        const auto& _r_body = source::body(src);
        std::uint64_t _t_body = 0;
        switch (_r_body.index()) {
            case 0: _t_body = 1ull; break;
            case 1: _t_body = 2ull; break;
            case 2: _t_body = static_cast<std::uint64_t>(std::get_if<2>(&_r_body)->tag); break;
            default: break;
        }
        std::uint64_t _p_header_enc = 0;
        bool _p_header_enc_said = false;
        switch (_r_body.index()) {
            case 1: {
                const auto& _v = ::SCE::Generated::CodecVariantTagExceptByEnc::source::body(*std::get_if<1>(&_r_body));
                switch (_v.index()) {
                    case 0: _p_header_enc |= 0x0ull; break;
                    case 1: _p_header_enc |= 0x1ull; break;
                    case 2: _p_header_enc |= 0x2ull; break;
                    case 3: _p_header_enc |= static_cast<std::uint64_t>(std::get_if<3>(&_v)->tag); break;
                    default: break;
                }
                _p_header_enc_said = true;
                break;
            }
            case 2: {
                const auto& _v = ::SCE::Generated::CodecVariantTagExceptByEnc::source::body(std::get_if<2>(&_r_body)->body);
                switch (_v.index()) {
                    case 0: _p_header_enc |= 0x0ull; break;
                    case 1: _p_header_enc |= 0x1ull; break;
                    case 2: _p_header_enc |= 0x2ull; break;
                    case 3: _p_header_enc |= static_cast<std::uint64_t>(std::get_if<3>(&_v)->tag); break;
                    default: break;
                }
                _p_header_enc_said = true;
                break;
            }
            default: break;
        }
        std::uint64_t _f_header = static_cast<std::uint64_t>(source::header(src));
        _f_header = (_f_header & ~0x7ull) | (_t_body & 0x7ull);
        if (_p_header_enc_said) {
            if (_p_header_enc > 0x3ull) return ::SCE::Forge::CodecError::LengthOutOfRange;
            _f_header = (_f_header & ~0x30ull) | (_p_header_enc << 4);
        }
        if (overrides.header_more.has_value()) {
            _f_header = (_f_header & ~0x80ull) | (static_cast<std::uint64_t>(*overrides.header_more) << 7);
        }
        const uint8_t _c_header = static_cast<uint8_t>(_f_header);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(_c_header)); _e) return _e;
        switch (_r_body.index()) {
            case 0:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptQos::Wire::encode_source(*std::get_if<0>(&_r_body), w); _e) return _e;
                break;
            case 1:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptByEnc::Wire::encode_source(*std::get_if<1>(&_r_body), w); _e) return _e;
                break;
            case 2:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptByEnc::Wire::encode_source(std::get_if<2>(&_r_body)->body, w); _e) return _e;
                break;
            default: break;
        }
        return std::nullopt;
    }
};

struct CodecVariantDispatchAtArm {
    CodecVariantDispatchAtArm() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecVariantDispatchAtArm(uint8_t header, CodecVariantDispatchAtArmVariant body)
        : header_(header), body_(std::move(body)) {}
    /// The `header` element.
    [[nodiscard]] constexpr uint8_t header() const noexcept { return header_; }
    /// The arm the value holds, each arm's body the value of its codec.
    [[nodiscard]] const CodecVariantDispatchAtArmVariant& body() const noexcept { return body_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecVariantDispatchAtArm> decode(::SCE::Forge::SceCursor& cursor) {
        // Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
        const std::uint8_t* raw = cursor.peek_slice(1);
        if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
        uint8_t header = raw[0];
        if (!cursor.advance(1)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        // Dispatch on tag value into the matching arm body.
        CodecVariantDispatchAtArmVariant body;
        switch (static_cast<uint8_t>((header >> 0) & static_cast<uint8_t>(0x07))) {
            case 1: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptQos::CodecVariantTagExceptQos::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            case 2: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc::decode(cursor, static_cast<std::uint8_t>((header >> 4) & 0x3));
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            default: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc::decode(cursor, static_cast<std::uint8_t>((header >> 4) & 0x3));
                if (!_arm.has_value()) return _arm.error();
                body = CodecVariantDispatchAtArmDefault{
                    /*tag=*/static_cast<uint8_t>((header >> 0) & static_cast<uint8_t>(0x07)),
                    /*body=*/*_arm,
                };
                break;
            }
        }
        CodecVariantDispatchAtArm _decoded{
            /*header=*/header,
            /*body=*/std::move(body),
        };
        return _decoded;
    }

    // RFC §synth-5-B flags primitive: per-bit-range accessors.
    // Single-bit (width=1) reads as bool; multi-bit (width>=2) reads as
    // the smallest unsigned integer type that fits the range. Setters
    // mask + shift on the way in so out-of-range callers can't corrupt
    // sibling bits. Wire layout is unchanged.
    uint8_t kind() const noexcept {
        return static_cast<uint8_t>(
            (this->header_ >> 0) & static_cast<uint8_t>(0x07)
        );
    }

    void set_kind(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x07) << 0
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x07)) << 0
            );
        this->header_ = static_cast<uint8_t>(
            (this->header_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    uint8_t enc() const noexcept {
        return static_cast<uint8_t>(
            (this->header_ >> 4) & static_cast<uint8_t>(0x03)
        );
    }

    void set_enc(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x03) << 4
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x03)) << 4
            );
        this->header_ = static_cast<uint8_t>(
            (this->header_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    bool more() const noexcept {
        return (this->header_ & 0x80) != 0;
    }

    void set_more(bool v) noexcept {
        if (v) {
            this->header_ = static_cast<uint8_t>(this->header_ | 0x80);
        } else {
            this->header_ = static_cast<uint8_t>(this->header_ & static_cast<uint8_t>(~0x80));
        }
    }

    /// The largest frame of this codec: no value encodes to more bytes.
    /// What `encode_to_vec` reserves, and the size of a caller-owned
    /// `SpanSink` that holds every frame.
    static constexpr std::size_t MAX_ENCODED_BYTES = 26;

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
    uint8_t header_{};
    CodecVariantDispatchAtArmVariant body_{std::in_place_index_t<0>{}};
};

}  // namespace SCE::Generated::CodecVariantDispatchAtArm

#endif  // SCE_FORGE_CODEC_VARIANT_DISPATCH_AT_ARM_H
