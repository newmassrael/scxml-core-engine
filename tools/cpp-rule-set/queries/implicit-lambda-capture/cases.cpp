#include <cstdint>

namespace cases {

std::uint32_t captures(std::uint32_t from, std::uint32_t to) {
    const auto all = [&]() { return from + to; };  // finds
    const auto copied = [=]() { return from; };    // finds
    const auto named = [&from, to]() { return from + to; };
    const auto none = []() { return 1U; };
    return all() + copied() + named() + none();
}

}  // namespace cases
