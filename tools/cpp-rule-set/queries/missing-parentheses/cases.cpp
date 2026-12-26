#include <cstdint>

namespace cases {

bool both(bool a, bool b);

bool logical(std::uint32_t point, bool held) {
    const bool left = point < 4U && held;             // finds
    const bool right = held || point > 7U;            // finds
    const bool mixed = held || (held && point > 7U);  // finds
    const bool whole = (point < 4U) && held;
    const bool chain = held && left && right && mixed;
    return whole || chain || both(held, left);
}

std::uint32_t bits(std::uint32_t value) {
    const std::uint32_t low = value >> 2U & 0x3FU;  // finds
    const std::uint32_t high = (value >> 8U) & 0x3FU;
    return low | high;
}

}  // namespace cases
