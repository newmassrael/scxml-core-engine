#include <array>
#include <cstdint>

namespace cases {

void take(const std::uint8_t *bytes);

void decays() {
    const std::uint8_t raw[2] = {1U, 2U};
    take(raw);  // finds
}

void names() {
    const std::array<std::uint8_t, 2> held{1U, 2U};
    take(held.data());
}

}  // namespace cases
