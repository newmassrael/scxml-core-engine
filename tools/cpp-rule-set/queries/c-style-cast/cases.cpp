#include <cstdint>

namespace cases {

struct Pair {
    explicit Pair(std::uint32_t both);
};

std::uint32_t casts(std::uint8_t narrow, float real) {
    const std::uint32_t old = (std::uint32_t)narrow;   // finds
    const std::uint32_t called = std::uint32_t(real);  // finds
    const std::uint32_t said = static_cast<std::uint32_t>(narrow);
    const std::uint32_t braced = std::uint32_t{narrow};
    // Nothing waits for it.
    (void)Pair(1U);
    return old + called + said + braced;
}

}  // namespace cases
