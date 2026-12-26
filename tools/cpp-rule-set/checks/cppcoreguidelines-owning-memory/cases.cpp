#include <cstdint>
#include <memory>

namespace cases {

std::uint32_t owns() {
    std::uint32_t *raw = new std::uint32_t(1U);  // finds
    const std::uint32_t value = *raw;
    delete raw;  // finds
    return value;
}

std::uint32_t held() {
    const auto owned = std::make_unique<std::uint32_t>(1U);
    return *owned;
}

}  // namespace cases
