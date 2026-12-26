#include <array>
#include <cstdint>

namespace cases {

struct Digits {
    std::uint8_t raw[4];  // finds
    std::array<std::uint8_t, 4> held;
};

}  // namespace cases
