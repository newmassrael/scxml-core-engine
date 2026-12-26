#include <cstdint>

namespace cases {

std::uint32_t sum(std::uint32_t a, std::uint32_t b, std::uint32_t c) {
    return a + b * c;  // finds
}

std::uint32_t grouped(std::uint32_t a, std::uint32_t b, std::uint32_t c) {
    return a + (b * c);
}

std::uint32_t alike(std::uint32_t a, std::uint32_t b, std::uint32_t c) {
    return a + b + c;
}

}  // namespace cases
