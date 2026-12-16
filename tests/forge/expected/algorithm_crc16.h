// SCE-MAP: algorithm_crc16:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: free function in `namespace SCE::Generated::<Name>`. No
// STL containers, no exceptions. `bytes` lowers to `SCE::Forge::Span<const
// std::uint8_t>` (RFC §synth-5-J-5 emitter table, docs/adr/0059).

#ifndef SCE_FORGE_ALGORITHM_CRC16_H
#define SCE_FORGE_ALGORITHM_CRC16_H

#include <cstddef>
#include <cstdint>
#include <sce/forge/span.h>
namespace SCE::Generated::AlgorithmCrc16 {

inline uint16_t algorithm_crc16(SCE::Forge::Span<const std::uint8_t> data) {
    uint16_t crc = 0xFFFFU;
    for (uint8_t b : data) {
        uint16_t hi = static_cast<std::uint16_t>(b);
        crc = static_cast<std::uint16_t>(static_cast<std::uint32_t>(crc) ^ static_cast<std::uint32_t>(static_cast<std::uint16_t>(static_cast<std::uint32_t>(hi) << 8U)));
        uint8_t i = 0U;
        while (static_cast<std::uint32_t>(i) < 8U) {
            if ((static_cast<std::uint32_t>(crc) & 0x8000U) != 0U) {
                crc = static_cast<std::uint16_t>(static_cast<std::uint32_t>(static_cast<std::uint16_t>(static_cast<std::uint32_t>(crc) << 1U)) ^ 0x1021U);
            } else {
                crc = static_cast<std::uint16_t>(static_cast<std::uint32_t>(crc) << 1U);
            }
            i = static_cast<std::uint8_t>(static_cast<std::uint32_t>(i) + 1U);
        }
    }
    return crc;
}

}  // namespace SCE::Generated::AlgorithmCrc16

#endif  // SCE_FORGE_ALGORITHM_CRC16_H
