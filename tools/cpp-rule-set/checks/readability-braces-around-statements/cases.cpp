#include <cstdint>

namespace cases {

// clang-format off: it writes the braces this case leaves out.
std::uint32_t bare(std::uint32_t value) {
    if (value == 1U)  // finds
        return 1U;
    return 0U;
}

// clang-format on

std::uint32_t braced(std::uint32_t value) {
    if (value == 1U) {
        return 1U;
    }
    return 0U;
}

}  // namespace cases
