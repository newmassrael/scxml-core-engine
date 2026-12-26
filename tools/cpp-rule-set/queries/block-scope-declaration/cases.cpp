#include <cstdint>

namespace cases {

std::uint32_t outside();

std::uint32_t declares() {
    std::uint32_t inside();  // finds
    const std::uint32_t held = outside();
    return held + inside();
}

}  // namespace cases
