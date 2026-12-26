#include <utility>

namespace cases {

template <typename T> void take(T &&value);

template <typename T> void drops(T &&value) {  // finds
    take(value);
}

template <typename T> void hands(T &&value) {
    take(std::forward<T>(value));
}

}  // namespace cases
