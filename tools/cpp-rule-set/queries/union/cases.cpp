#include <cstdint>

namespace cases {

union Either {  // finds
    std::uint32_t number;
    float real;
};

struct Both {
    std::uint32_t number;
    float real;
};

}  // namespace cases
