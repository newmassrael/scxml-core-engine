#include <cstdint>

namespace cases {

class Holder {
public:
    const std::uint32_t &value() const {  // finds
        return value_;
    }

    std::uint32_t &slot() noexcept {  // finds
        return value_;
    }

    const std::uint32_t &kept() const & {
        return value_;
    }

    std::uint32_t &held() & noexcept {
        return value_;
    }

    std::uint32_t copied() const {
        return value_;
    }

    static std::uint32_t &shared(Holder &of) {
        return of.value_;
    }

private:
    std::uint32_t value_{0U};
};

class Assigned {
public:
    Assigned &operator=(const Assigned &other) = default;  // finds
};

class Qualified {
public:
    Qualified &operator=(const Qualified &other) & = default;
};

}  // namespace cases
