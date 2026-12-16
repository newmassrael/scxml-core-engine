// SCE-MAP: transform_bitwise:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="transform")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

#ifndef SCE_FORGE_TRANSFORM_BITWISE_H
#define SCE_FORGE_TRANSFORM_BITWISE_H

#include <cstdint>
#include <string>

namespace SCE::Generated::TransformBitwise {

inline uint8_t computeHighNibble(uint8_t byte) {
    return static_cast<std::uint8_t>((static_cast<std::uint32_t>(byte) >> 4U) & 0x0FU);
}

inline uint8_t computeLowNibble(uint8_t byte) {
    return static_cast<std::uint8_t>(static_cast<std::uint32_t>(byte) & 0x0FU);
}

}  // namespace SCE::Generated::TransformBitwise

#endif  // SCE_FORGE_TRANSFORM_BITWISE_H
