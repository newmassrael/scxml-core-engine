#include <cstdint>

struct Outside {  // finds
    std::uint32_t value;
};

inline std::uint32_t loose() {  // finds
    return 1U;
}

namespace cases {

struct Inside {
    std::uint32_t value;
};

}  // namespace cases

int main() {
    return 0;
}
