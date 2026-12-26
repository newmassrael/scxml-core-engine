#include <cstddef>
#include <cstdint>
#include <initializer_list>

namespace cases {

struct Listed {
    Listed(std::initializer_list<std::uint32_t> items) : count(items.size()) {}  // finds

    std::size_t count;
};

struct Counted {
    explicit Counted(std::size_t items) : count(items) {}

    std::size_t count;
};

}  // namespace cases
