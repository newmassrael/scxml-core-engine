#include <cstdint>

namespace cases {

const std::uint8_t *bytes(const char *text) {
    return (const std::uint8_t *)text;  // finds
}

std::uint32_t wider(std::uint8_t narrow) {
    return static_cast<std::uint32_t>(narrow);
}

}  // namespace cases
