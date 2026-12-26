#include <cstdint>

namespace cases {

std::uint32_t loops(std::uint32_t count) {
    std::uint32_t total = 0U;
    for (;;) {  // finds
        ++total;
        if (total > count) {
            break;
        }
    }
    std::uint32_t outer = 0U;
    for (; outer < count; ++outer) {  // finds
        ++total;
    }
    for (std::uint32_t low = 0U; low < count;) {  // finds
        low += 2U;
    }
    for (std::uint32_t low = 0U, high = count; low < high; ++low, --high) {  // finds
        ++total;
    }
    for (std::uint32_t index = 0U; index < count; ++index) {
        ++total;
    }
    while (true) {
        break;
    }
    return total;
}

}  // namespace cases
