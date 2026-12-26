#include <cstdint>

namespace cases {

std::uint32_t late(bool either) {
    std::uint32_t value;  // finds
    if (either) {
        value = 1U;
    } else {
        value = 2U;
    }
    return value;
}

std::uint32_t whole(bool either) {
    const std::uint32_t value = either ? 1U : 2U;
    return value;
}

}  // namespace cases
