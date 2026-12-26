#include <cstdint>

namespace cases {

std::uint32_t down(std::uint32_t depth) {  // finds
    return depth == 0U ? 0U : down(depth - 1U);
}

std::uint32_t loop(std::uint32_t depth) {
    std::uint32_t left = depth;
    while (left > 0U) {
        --left;
    }
    return left;
}

}  // namespace cases
