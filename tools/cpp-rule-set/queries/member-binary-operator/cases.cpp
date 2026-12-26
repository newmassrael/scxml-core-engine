#include <cstdint>

namespace cases {

struct Member {
    std::uint32_t value;

    bool operator==(const Member &other) const {  // finds
        return value == other.value;
    }
};

struct Free {
    std::uint32_t value;

    Free &operator+=(const Free &other) & {
        value += other.value;
        return *this;
    }

    friend bool operator==(const Free &left, const Free &right) {
        return left.value == right.value;
    }
};

}  // namespace cases
