#include <cstdint>
#include <string>

namespace cases {

std::uint32_t taken();
std::string text();
void done();

std::uint32_t calls(std::string &out) {
    taken();          // finds
    text();           // finds
    out.append("a");  // finds
    // Nothing waits for the count.
    (void)taken();
    static_cast<void>(taken());
    done();
    out += "b";
    const std::uint32_t held = taken();
    return held;
}

}  // namespace cases
