#include <cstdint>
#include <memory>

namespace cases {

std::unique_ptr<std::uint32_t> taken(std::uint32_t *held) {
    return std::unique_ptr<std::uint32_t>(held);  // finds
}

std::shared_ptr<std::uint32_t> made() {
    return std::make_shared<std::uint32_t>(1U);
}

std::unique_ptr<std::uint32_t> none() {
    return nullptr;
}

}  // namespace cases
