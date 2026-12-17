/* SCE Forge: Auto-generated test-vector sidecar (RFC §synth-5-B B2) */
/* Companion to algorithm_crc16.h — do not edit; regenerate from the source SCXML. */

#ifndef SCE_FORGE_ALGORITHM_CRC16_TEST_H
#define SCE_FORGE_ALGORITHM_CRC16_TEST_H

#include <array>
#include <cstdint>
#include <sce/forge/span.h>
#include "algorithm_crc16.h"

namespace SCE::Generated::TestVectors {

// The rows of algorithm_crc16's `<sce:test-vector>`s: each that fails is handed to
// `report`, and the count of those is returned.
template <typename Report> std::uint32_t algorithm_crc16(Report &report) {
    std::uint32_t failures = 0U;
    {
        constexpr std::array<std::uint8_t, 9U> arg0{{0x31U, 0x32U, 0x33U, 0x34U, 0x35U, 0x36U, 0x37U, 0x38U, 0x39U}};
        const uint16_t actual = ::SCE::Generated::AlgorithmCrc16::algorithm_crc16(SCE::Forge::Span<const std::uint8_t>{arg0});
        const uint16_t expected = static_cast<uint16_t>(0x29b1U);
        if (static_cast<std::uint32_t>(actual) != static_cast<std::uint32_t>(expected)) {
            report.differs(47U, actual, expected);
            ++failures;
        }
    }
    return failures;
}

}  // namespace SCE::Generated::TestVectors

#endif  /* SCE_FORGE_ALGORITHM_CRC16_TEST_H */
