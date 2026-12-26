#include <cstddef>
#include <cstdint>

namespace cases {

int answers();  // finds
std::int32_t answers32();

std::uint64_t widened(std::uint32_t value) {
    const auto wide = static_cast<unsigned long long>(value);  // finds
    const std::uint64_t held = value;
    return wide + held;
}

struct Counted {
    long count;  // finds
    std::size_t size;
};

}  // namespace cases

int main() {
    return 0;
}
