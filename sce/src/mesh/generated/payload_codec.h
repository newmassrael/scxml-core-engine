// SCE-GENERATED — DO NOT EDIT
// source-hash: cf8902a992935abbbe6589f8e46ad730f2283e0633cdbad045254ff84c763b5b
// source: payload_codec.scxml
// SCE-MAP: payload_codec.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#pragma once
#ifndef SCE_FORGE_PAYLOAD_CODEC_H
#define SCE_FORGE_PAYLOAD_CODEC_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_PAYLOAD_CODEC 0xcf8902a992935abbULL

#include <cstdint>
#include <optional>

namespace SCE::Generated::PayloadCodec {

enum class PayloadCodec : uint8_t {
    None = 0,
    Json = 1,
    Cbor = 2,
    Typed = 3,
    Raw = 4,
};

/// The carrier value this holds.
constexpr uint8_t to_underlying(PayloadCodec value) noexcept {
    return static_cast<uint8_t>(value);
}

/// The name the document declares for this value, or `nullptr` for a value
/// no variant names — one an `enum class` can hold whether or not its set is
/// open, since it holds every carrier value.
constexpr const char *declared_name(PayloadCodec value) noexcept {
    switch (value) {
    case PayloadCodec::None:
        return "none";
    case PayloadCodec::Json:
        return "json";
    case PayloadCodec::Cbor:
        return "cbor";
    case PayloadCodec::Typed:
        return "typed";
    case PayloadCodec::Raw:
        return "raw";
    }
    return nullptr;
}

/// The variant `raw` declares, or `std::nullopt` — the declared set is
/// closed, so a value outside it is not a value of this type.
constexpr std::optional<PayloadCodec> from_underlying(uint8_t raw) noexcept {
    switch (raw) {
    case 0:
        return PayloadCodec::None;
    case 1:
        return PayloadCodec::Json;
    case 2:
        return PayloadCodec::Cbor;
    case 3:
        return PayloadCodec::Typed;
    case 4:
        return PayloadCodec::Raw;
    default:
        return std::nullopt;
    }
}

}  // namespace SCE::Generated::PayloadCodec

#endif  // SCE_FORGE_PAYLOAD_CODEC_H
