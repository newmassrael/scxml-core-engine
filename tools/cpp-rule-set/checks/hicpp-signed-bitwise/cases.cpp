#include <cstdint>

namespace cases {

std::int32_t masked(std::int32_t bits, std::int32_t mask) {
    return bits & mask;  // finds
}

std::uint32_t unsignedMask(std::uint32_t bits, std::uint32_t mask) {
    return bits & mask;
}

}  // namespace cases
