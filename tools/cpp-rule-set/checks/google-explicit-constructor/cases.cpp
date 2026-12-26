#include <cstdint>

namespace cases {

class Count {
public:
    Count(std::uint32_t value);      // finds
    operator std::uint32_t() const;  // finds
};

class Said {
public:
    explicit Said(std::uint32_t value);
    explicit operator std::uint32_t() const;
};

}  // namespace cases
