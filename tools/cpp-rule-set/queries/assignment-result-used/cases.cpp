#include <cstdint>

namespace cases {

std::uint32_t assigns(std::uint32_t from) {
    std::uint32_t first = 0U;
    std::uint32_t second = 0U;
    first = second = from;       // finds
    if ((first = from) != 0U) {  // finds
        second += 1U;
    }
    for (std::uint32_t index = 0U; index < from; index += 2U) {
        second = index;
    }
    return first + second;
}

}  // namespace cases
