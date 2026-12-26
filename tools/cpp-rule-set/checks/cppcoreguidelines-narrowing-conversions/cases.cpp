#include <cstdint>

namespace cases {

std::int32_t shorter(std::int64_t wide) {
    std::int32_t narrow = 0;
    narrow = wide;  // finds
    return narrow;
}

std::int32_t said(std::int64_t wide) {
    return static_cast<std::int32_t>(wide);
}

}  // namespace cases
