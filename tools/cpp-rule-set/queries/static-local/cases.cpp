#include <cstdint>

namespace cases {

constexpr std::uint32_t AT_NAMESPACE = 3U;

struct Holder {
    static constexpr std::uint32_t AT_CLASS = 4U;
};

std::uint32_t counted() {
    static std::uint32_t calls = 0U;           // finds
    static constexpr std::uint32_t STEP = 1U;  // finds
    const std::uint32_t own = AT_NAMESPACE + Holder::AT_CLASS;
    calls += STEP;
    return calls + own;
}

}  // namespace cases
