#include <cstdint>

namespace cases {

union Either {
    std::uint32_t number;
    std::uint8_t byte;
};

struct Both {
    std::uint32_t number;
};

std::uint32_t reads(const Either &either, const Both &both) {
    const std::uint32_t plain = both.number;
    return plain + either.number;  // finds
}

}  // namespace cases
