#include <cstdint>

namespace cases {

std::uint32_t next();

std::uint32_t twice() {
    std::uint32_t value = next();
    const std::uint32_t answer = value;
    value = next();  // finds
    return answer;
}

std::uint32_t once() {
    const std::uint32_t value = next();
    return value;
}

}  // namespace cases
