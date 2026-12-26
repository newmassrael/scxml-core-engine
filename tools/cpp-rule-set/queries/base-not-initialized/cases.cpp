#include <cstdint>

namespace cases {

class Base {
public:
    Base() = default;

    explicit Base(std::uint32_t value) : value_(value) {}

private:
    std::uint32_t value_{0U};
};

class Silent : public Base {
public:
    Silent() : own_(1U) {}  // finds

private:
    std::uint32_t own_;
};

class Named : public Base {
public:
    Named() : Base(), own_(1U) {}

private:
    std::uint32_t own_;
};

class Defaulted : public Base {
public:
    Defaulted() = default;
};

}  // namespace cases
