#include <string>
#include <utility>

namespace cases {

void keep(std::string text);

std::size_t reads(std::string text) {
    keep(std::move(text));
    return text.size();  // finds
}

std::size_t before(std::string text) {
    const std::size_t size = text.size();
    keep(std::move(text));
    return size;
}

}  // namespace cases
