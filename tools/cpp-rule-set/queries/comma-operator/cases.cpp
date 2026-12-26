#include <cstdint>

namespace cases {

void take(std::uint32_t value);

template <typename... Args> void each(Args... args) {
    (take(args), ...);  // finds
}

std::uint32_t both(std::uint32_t low, std::uint32_t high) {
    std::uint32_t last = 0U;
    last = low, last = high;  // finds
    each(low, high);
    return last;
}

}  // namespace cases
