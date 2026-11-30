// SCE-GENERATED — DO NOT EDIT
// source-hash: 85f4ad9a236dfd429987d41a78aed6eef77c3c1fde7cd2d1c2fa1def9f03d5e8
// source: rpc_status.scxml
// SCE-MAP: rpc_status.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#pragma once
#ifndef SCE_FORGE_RPC_STATUS_H
#define SCE_FORGE_RPC_STATUS_H

// The digest of the document this unit is generated from (docs/adr/0174): a unit
// that names this header by its path is held to it where the two are compiled.
#define SCE_DOCUMENT_DIGEST_RPC_STATUS 0x85f4ad9a236dfd42ULL

#include <cstdint>
#include <optional>

namespace SCE::Generated::RpcStatus {

enum class RpcStatus : uint8_t {
    Ok = 0,
    Cancelled = 1,
    InvalidArgument = 3,
    DeadlineExceeded = 4,
    NotFound = 5,
    Unimplemented = 12,
    InternalError = 13,
    Unavailable = 14,
};

/// The carrier value this holds.
constexpr uint8_t to_underlying(RpcStatus value) noexcept {
    return static_cast<uint8_t>(value);
}

/// The name the document declares for this value, or `nullptr` for a value
/// no variant names — one an `enum class` can hold whether or not its set is
/// open, since it holds every carrier value.
constexpr const char *declared_name(RpcStatus value) noexcept {
    switch (value) {
    case RpcStatus::Ok:
        return "ok";
    case RpcStatus::Cancelled:
        return "cancelled";
    case RpcStatus::InvalidArgument:
        return "invalidArgument";
    case RpcStatus::DeadlineExceeded:
        return "deadlineExceeded";
    case RpcStatus::NotFound:
        return "notFound";
    case RpcStatus::Unimplemented:
        return "unimplemented";
    case RpcStatus::InternalError:
        return "internalError";
    case RpcStatus::Unavailable:
        return "unavailable";
    }
    return nullptr;
}

/// The variant `raw` declares, or `std::nullopt` — the declared set is
/// closed, so a value outside it is not a value of this type.
constexpr std::optional<RpcStatus> from_underlying(uint8_t raw) noexcept {
    switch (raw) {
    case 0:
        return RpcStatus::Ok;
    case 1:
        return RpcStatus::Cancelled;
    case 3:
        return RpcStatus::InvalidArgument;
    case 4:
        return RpcStatus::DeadlineExceeded;
    case 5:
        return RpcStatus::NotFound;
    case 12:
        return RpcStatus::Unimplemented;
    case 13:
        return RpcStatus::InternalError;
    case 14:
        return RpcStatus::Unavailable;
    default:
        return std::nullopt;
    }
}

}  // namespace SCE::Generated::RpcStatus

#endif  // SCE_FORGE_RPC_STATUS_H
