#include <cstdint>

namespace cases {

class Mixed {  // finds
public:
    std::uint32_t open;

private:
    std::uint32_t held;
};

class Shared {  // finds
protected:
    std::uint32_t held;
};

struct Open {
    std::uint32_t first;
    std::uint32_t second;
};

class Closed {
public:
    std::uint32_t first() const;

private:
    std::uint32_t first_;
};

}  // namespace cases
