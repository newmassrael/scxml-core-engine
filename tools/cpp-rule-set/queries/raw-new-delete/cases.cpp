#include <cstdint>
#include <memory>

namespace cases {

std::uint32_t *made() {
    return new std::uint32_t(1U);  // finds
}

void ended(std::uint32_t *held) {
    delete held;  // finds
}

std::unique_ptr<std::uint32_t> owned() {
    return std::make_unique<std::uint32_t>(1U);
}

}  // namespace cases
