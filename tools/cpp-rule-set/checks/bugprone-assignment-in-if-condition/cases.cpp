#include <cstdint>

namespace cases {

std::uint32_t next();

std::uint32_t inside() {
    std::uint32_t value = 0U;
    if ((value = next()) == 1U) {  // finds
        return 0U;
    }
    return value;
}

std::uint32_t apart() {
    const std::uint32_t value = next();
    if (value == 1U) {
        return 0U;
    }
    return value;
}

}  // namespace cases
