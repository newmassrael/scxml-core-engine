#include <cstdint>

namespace cases {

std::uint32_t ignores(std::uint32_t used, std::uint32_t unused) {  // finds
    return used;
}

std::uint32_t says(std::uint32_t used, std::uint32_t /*unused*/) {
    return used;
}

}  // namespace cases
