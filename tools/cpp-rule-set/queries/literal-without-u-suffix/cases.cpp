#include <cstdint>

namespace cases {

constexpr std::uint32_t REVISION = 1;  // finds
constexpr std::uint32_t MARKED = 1U;
constexpr std::int32_t SIGNED = -1;

bool past(std::uint32_t value) {
    return value > 7;  // finds
}

std::uint8_t narrow() {
    return static_cast<std::uint8_t>(3);  // finds
}

std::uint8_t narrowed() {
    return static_cast<std::uint8_t>(3U);
}

}  // namespace cases
