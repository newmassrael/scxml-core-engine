#include <cstdint>

extern "C" {  // finds
void c_side();
}

namespace cases {

static inline std::uint32_t hidden() {  // finds
    return 1U;
}

inline std::uint32_t shared() {
    return hidden();
}

struct Holder {
    static std::uint32_t own() {
        return 2U;
    }
};

}  // namespace cases
