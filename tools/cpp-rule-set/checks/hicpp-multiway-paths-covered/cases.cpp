#include <cstdint>

namespace cases {

std::uint32_t open(std::uint32_t value) {
    std::uint32_t answer = 0U;
    if (value == 1U) {
        answer = 1U;
    } else if (value == 2U) {  // finds
        answer = 2U;
    }
    return answer;
}

std::uint32_t closed(std::uint32_t value) {
    std::uint32_t answer = 0U;
    if (value == 1U) {
        answer = 1U;
    } else if (value == 2U) {
        answer = 2U;
    } else {
        answer = 3U;
    }
    return answer;
}

std::uint32_t alone(std::uint32_t value) {
    if (value == 1U) {
        return 1U;
    }
    return 0U;
}

// A switch is not an if chain, and D1 asks nothing of one.
std::uint32_t switched(std::uint32_t value) {
    switch (value) {
    case 1U:
        return 1U;
    case 2U:
        return 2U;
    }
    return 0U;
}

}  // namespace cases
