#include <cstdint>
#include <string>

namespace cases {

std::string made();

std::uint32_t reads(const std::string &text) {
    std::uint32_t count = 0U;
    for (const char c : text.substr(0U, 2U)) {  // finds
        count += (c == 'a') ? 1U : 0U;
    }
    for (const char c : made()) {  // finds
        count += (c == 'a') ? 1U : 0U;
    }
    const std::string head = text.substr(0U, 2U);
    for (const char c : head) {
        count += (c == 'a') ? 1U : 0U;
    }
    for (const char c : text) {
        count += (c == 'a') ? 1U : 0U;
    }
    return count;
}

}  // namespace cases
