#include <cctype>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

namespace cases {

bool isalpha(char c);

std::uint32_t calls(const char *text, char c) {
    (void)std::fprintf(stderr, "%s", text);  // finds
    if (std::memcmp(text, "ab", 2U) == 0) {  // finds
        return 1U;
    }
    if (std::isalnum(static_cast<unsigned char>(c)) != 0) {  // finds
        return 2U;
    }
    if (std::strtod(text, nullptr) > 1.0) {  // finds
        return 3U;
    }
    return isalpha(c) ? 4U : 5U;
}

}  // namespace cases
