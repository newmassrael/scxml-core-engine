#include <cstdint>

namespace cases {

class Counter {
public:
    std::uint32_t read() {  // finds
        return count_;
    }

    std::uint32_t held() const {
        return count_;
    }

    void step() {
        ++count_;
    }

private:
    std::uint32_t count_ = 0U;
};

}  // namespace cases
