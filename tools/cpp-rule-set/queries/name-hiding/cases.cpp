#include <cstdint>

namespace cases {

class Outer {
public:
    std::uint32_t value() const;

    class Inner {
    public:
        std::uint32_t value() const;  // finds
        std::uint32_t own() const;

    private:
        std::uint32_t count_;  // finds
    };

    class Apart {
    public:
        std::uint32_t apart() const;

        bool operator==(const Apart &other) const;
    };

    bool operator==(const Outer &other) const;

private:
    std::uint32_t count_;
};

}  // namespace cases
