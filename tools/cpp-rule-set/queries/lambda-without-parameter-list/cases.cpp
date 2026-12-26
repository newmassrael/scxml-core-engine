#include <cstdint>

namespace cases {

std::uint32_t calls(std::uint32_t held) {
    const auto bare = [held] { return held; };  // finds
    auto changing = [held]() mutable { return ++held; };
    const auto listed = [held]() { return held; };
    const auto taking = [](std::uint32_t value) { return value; };
    return bare() + listed() + taking(held) + changing();
}

}  // namespace cases
