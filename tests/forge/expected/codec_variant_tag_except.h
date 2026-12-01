// SCE-MAP: codec_variant_tag_except:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#pragma once
#ifndef SCE_FORGE_CODEC_VARIANT_TAG_EXCEPT_H
#define SCE_FORGE_CODEC_VARIANT_TAG_EXCEPT_H

#include <cstdint>
#include <cstring>
#include <optional>
#include <vector>
#include <variant>
#include <type_traits>
#include <utility>

#include "sce/forge/codec.h"
#include "codec_variant_tag_except_qos.h"
#include "codec_variant_tag_except_timestamp.h"
#include "codec_variant_tag_except_node_id.h"
#include "codec_variant_tag_except_by_enc.h"
#include "codec_variant_tag_except_unit.h"

namespace SCE::Generated::CodecVariantTagExcept {

// RFC §synth-5-B variant primitive: discriminated-union body for the
// codec's tag-field suffix. `std::variant` carries one of N arm bodies
// (each an imported codec type); the optional Default arm is a small
// struct that bundles the runtime tag value with the catch-all body.
/// The default arm of `CodecVariantTagExcept`: a tag no arm names and the body it
/// holds, whose arm is chosen by the bits of `header.enc` inside the
/// tag (docs/adr/0100 §1.2). A pair is made by `make`, which refuses a tag
/// the default arm does not hold and a body whose arm is not the one those
/// bits name, so no value holds a tag and a body that disagree.
template <class B>
class CodecVariantTagExceptDefaultArm {
public:
    /// `tag` and `body` as the default arm's value, or `std::nullopt` where an
    /// arm names `tag`, it sets a bit the tag leaves out, or the arm `body`
    /// holds is not the one the bits of `tag` name.
    [[nodiscard]] static std::optional<CodecVariantTagExceptDefaultArm> make(uint8_t tag, B body) {
        if ((static_cast<std::uint64_t>(tag) & 0x80ull) != 0) return std::nullopt;
        switch (tag) {
            case 0x4:
            case 0x21:
            case 0x33:
            case 0x42:
                return std::nullopt;
            default:
                break;
        }
        std::uint64_t _named = 0;
        {
            const auto& _v = ::SCE::Generated::CodecVariantTagExceptByEnc::source::body(body);
            switch (_v.index()) {
                case 0: _named |= 0x0ull; break;
                case 1: _named |= 0x1ull; break;
                case 2: _named |= 0x2ull; break;
                case 3: _named |= static_cast<std::uint64_t>(std::get_if<3>(&_v)->tag) & 0x3ull; break;
                default: break;
            }
        }
        if (_named != ((static_cast<std::uint64_t>(tag) >> 5) & 0x3ull)) return std::nullopt;
        return CodecVariantTagExceptDefaultArm(tag, std::move(body));
    }

    /// The tag the arm holds.
    [[nodiscard]] uint8_t tag() const noexcept { return tag_; }
    /// The body the arm holds.
    [[nodiscard]] const B& body() const noexcept { return body_; }

private:
    // The codec's decode makes the pair it read: a tag no arm names,
    // read with the bits the tag leaves out cleared, and the body decoded
    // under the bits it names.
    friend struct CodecVariantTagExcept;

    CodecVariantTagExceptDefaultArm(uint8_t tag, B body) : tag_(tag), body_(std::move(body)) {}

    uint8_t tag_;
    B body_;
};
using CodecVariantTagExceptVariant = std::variant<
    ::SCE::Generated::CodecVariantTagExceptQos::CodecVariantTagExceptQos,
    ::SCE::Generated::CodecVariantTagExceptTimestamp::CodecVariantTagExceptTimestamp,
    ::SCE::Generated::CodecVariantTagExceptNodeId::CodecVariantTagExceptNodeId,
    ::SCE::Generated::CodecVariantTagExceptUnit::CodecVariantTagExceptUnit,
    CodecVariantTagExceptDefaultArm<::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc>
>;

/// The elements a value of `CodecVariantTagExcept` presents, each read by name: the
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

/// Whether `D` is the catch-all arm of a source's body: the pair of the
/// tag it holds and its body, a source of the catch-all's codec.
template <class D>
struct is_default_arm : std::false_type {};
template <class B>
struct is_default_arm<CodecVariantTagExceptDefaultArm<B>> : ::SCE::Generated::CodecVariantTagExceptByEnc::is_source<B> {};

/// Whether `R` is a body a source may present: the arm it holds, of a
/// `std::variant` of a source of each arm's codec in turn.
template <class R, class = void>
struct is_body : std::false_type {};
template <class R>
struct is_body<R, std::enable_if_t<::SCE::Forge::Detail::IsVariantOf<R, 5>::value>>
    : std::conjunction<::SCE::Generated::CodecVariantTagExceptQos::is_source<std::variant_alternative_t<0, R>>, ::SCE::Generated::CodecVariantTagExceptTimestamp::is_source<std::variant_alternative_t<1, R>>, ::SCE::Generated::CodecVariantTagExceptNodeId::is_source<std::variant_alternative_t<2, R>>, ::SCE::Generated::CodecVariantTagExceptUnit::is_source<std::variant_alternative_t<3, R>>, is_default_arm<std::variant_alternative_t<4, R>>> {};

/// Whether `S` presents every element of `CodecVariantTagExcept`, each convertible to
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
    : std::bool_constant<noexcept(::SCE::Forge::Detail::converts_to<uint8_t>(source::header(std::declval<const S&>()))) && noexcept(source::body(std::declval<const S&>())) && ::SCE::Generated::CodecVariantTagExceptQos::is_nothrow_source<std::variant_alternative_t<0, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptTimestamp::is_nothrow_source<std::variant_alternative_t<1, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptNodeId::is_nothrow_source<std::variant_alternative_t<2, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptUnit::is_nothrow_source<std::variant_alternative_t<3, std::decay_t<decltype(source::body(std::declval<const S&>()))>>>::value && ::SCE::Generated::CodecVariantTagExceptByEnc::is_nothrow_source<std::decay_t<decltype(std::declval<const std::variant_alternative_t<4, std::decay_t<decltype(source::body(std::declval<const S&>()))>>&>().body())>>::value> {};

/// One-bit flags of `CodecVariantTagExcept` a parent may set in place of the ones a value
/// presents, such as the flag a chain whose entries are `CodecVariantTagExcept` ends them
/// on, which the chain derives from where each entry stands.
struct Overrides {
    /// The `Z` flag of `header`, where a parent sets it.
    std::optional<bool> header_z;
};

/// The encode of `CodecVariantTagExcept` over any source of it: each element read
/// through `source`, written as the plan lays it out (docs/adr/0081). It
/// refuses nothing; what it returns is the sink's own failure, and it
/// throws only what a read of `src` throws.
struct Wire {
    template <class S>
    [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w, const Overrides& overrides = Overrides{}) noexcept(is_nothrow_source<S>::value) {
        static_assert(is_source<S>::value, "S presents every element of CodecVariantTagExcept: header, body");
        const auto& _r_body = source::body(src);
        std::uint64_t _t_body = 0;
        switch (_r_body.index()) {
            case 0: _t_body = 33ull; break;
            case 1: _t_body = 66ull; break;
            case 2: _t_body = 51ull; break;
            case 3: _t_body = 4ull; break;
            case 4: _t_body = static_cast<std::uint64_t>(std::get_if<4>(&_r_body)->tag()); break;
            default: break;
        }
        std::uint64_t _f_header = static_cast<std::uint64_t>(source::header(src));
        _f_header = (_f_header & ~0x7Full) | (_t_body & 0x7Full);
        if (overrides.header_z.has_value()) {
            _f_header = (_f_header & ~0x80ull) | (static_cast<std::uint64_t>(*overrides.header_z) << 7);
        }
        const uint8_t _c_header = static_cast<uint8_t>(_f_header);
        if (auto _e = w.write_u8(static_cast<std::uint8_t>(_c_header)); _e) return _e;
        switch (_r_body.index()) {
            case 0:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptQos::Wire::encode_source(*std::get_if<0>(&_r_body), w); _e) return _e;
                break;
            case 1:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptTimestamp::Wire::encode_source(*std::get_if<1>(&_r_body), w); _e) return _e;
                break;
            case 2:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptNodeId::Wire::encode_source(*std::get_if<2>(&_r_body), w); _e) return _e;
                break;
            case 3:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptUnit::Wire::encode_source(*std::get_if<3>(&_r_body), w); _e) return _e;
                break;
            case 4:
                if (auto _e = ::SCE::Generated::CodecVariantTagExceptByEnc::Wire::encode_source(std::get_if<4>(&_r_body)->body(), w); _e) return _e;
                break;
            default: break;
        }
        return std::nullopt;
    }
};

struct CodecVariantTagExcept {
    CodecVariantTagExcept() = default;
    /// The value of each element it presents, in declaration order (ADR 0059 §5).
    CodecVariantTagExcept(uint8_t header, CodecVariantTagExceptVariant body)
        : header_(header), body_(std::move(body)) {}
    /// The `header` element.
    [[nodiscard]] constexpr uint8_t header() const noexcept { return header_; }
    /// The arm the value holds, each arm's body the value of its codec.
    [[nodiscard]] const CodecVariantTagExceptVariant& body() const noexcept { return body_; }

    /// Decode the next frame from `cursor`. On success the cursor
    /// advances past the consumed bytes and the value is answered; a
    /// refused frame answers the `CodecError` that refused it
    /// (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
    /// the cursor's tail is shorter than the frame (RFC
    /// §synth-5-B L494-519), which the caller resumes after appending
    /// bytes, and another kind for a frame no more bytes make whole.
    static ::SCE::Forge::Decoded<CodecVariantTagExcept> decode(::SCE::Forge::SceCursor& cursor) {
        // Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
        const std::uint8_t* raw = cursor.peek_slice(1);
        if (raw == nullptr) return ::SCE::Forge::CodecError::NeedMoreBytes;
        uint8_t header = raw[0];
        if (!cursor.advance(1)) return ::SCE::Forge::CodecError::NeedMoreBytes;
        // Dispatch on tag value into the matching arm body.
        CodecVariantTagExceptVariant body;
        switch (static_cast<uint8_t>(header & 0x7F)) {
            case 33: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptQos::CodecVariantTagExceptQos::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            case 66: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptTimestamp::CodecVariantTagExceptTimestamp::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            case 51: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptNodeId::CodecVariantTagExceptNodeId::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            case 4: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptUnit::CodecVariantTagExceptUnit::decode(cursor);
                if (!_arm.has_value()) return _arm.error();
                body = *_arm;
                break;
            }
            default: {
                auto _arm = ::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc::decode(cursor, static_cast<std::uint8_t>((header >> 5) & 0x3));
                if (!_arm.has_value()) return _arm.error();
                body = CodecVariantTagExceptDefaultArm<::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc>(static_cast<uint8_t>(header & 0x7F), std::move(*_arm));
                break;
            }
        }
        CodecVariantTagExcept _decoded{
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
    uint8_t ext_id() const noexcept {
        return static_cast<uint8_t>(
            (this->header_ >> 0) & static_cast<uint8_t>(0x0F)
        );
    }

    void set_ext_id(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x0F) << 0
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x0F)) << 0
            );
        this->header_ = static_cast<uint8_t>(
            (this->header_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    bool m() const noexcept {
        return (this->header_ & 0x10) != 0;
    }

    void set_m(bool v) noexcept {
        if (v) {
            this->header_ = static_cast<uint8_t>(this->header_ | 0x10);
        } else {
            this->header_ = static_cast<uint8_t>(this->header_ & static_cast<uint8_t>(~0x10));
        }
    }

    uint8_t enc() const noexcept {
        return static_cast<uint8_t>(
            (this->header_ >> 5) & static_cast<uint8_t>(0x03)
        );
    }

    void set_enc(uint8_t v) noexcept {
        const uint8_t _shifted_mask =
            static_cast<uint8_t>(
                static_cast<uint8_t>(0x03) << 5
            );
        const uint8_t _val =
            static_cast<uint8_t>(
                (static_cast<uint8_t>(v) & static_cast<uint8_t>(0x03)) << 5
            );
        this->header_ = static_cast<uint8_t>(
            (this->header_ & static_cast<uint8_t>(~_shifted_mask)) | _val
        );
    }

    bool z() const noexcept {
        return (this->header_ & 0x80) != 0;
    }

    void set_z(bool v) noexcept {
        if (v) {
            this->header_ = static_cast<uint8_t>(this->header_ | 0x80);
        } else {
            this->header_ = static_cast<uint8_t>(this->header_ & static_cast<uint8_t>(~0x80));
        }
    }

    /// Worst-case encoded byte count for this codec — the upper bound
    /// against which `VectorSink::new` reserves capacity in the
    /// `encode_to_vec` facade, and the natural reserve hint for
    /// caller-owned `SpanSink` allocations.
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
    uint8_t header_{};
    CodecVariantTagExceptVariant body_{std::in_place_index_t<0>{}};
};

}  // namespace SCE::Generated::CodecVariantTagExcept

#endif  // SCE_FORGE_CODEC_VARIANT_TAG_EXCEPT_H
