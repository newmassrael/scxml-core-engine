// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — inline_list
// A list that holds its elements in itself: room for the most it may hold and
// the count of those it holds (docs/adr/0086, section 16.12). It allocates
// nothing, whatever is done to it, so a value made of such lists is as large as
// its bounds and lies whole where it is declared.
//
// It is the list a `Bounded` holds in place of a `std::string` or a
// `std::vector` (sce/forge/bounded.h): the refinement is `Bounded`'s, and this
// is the storage. Nothing it offers has a precondition: `push` answers whether
// it had room, and a list made of others' elements takes them as a `Bounded`
// whose type says that they fit.
//
// Its elements have a default value, which the room no element takes holds. A
// copy reads the elements held and no other, and so does a comparison.

#ifndef SCE_CPP_SCE_FORGE_INLINE_LIST_H
#define SCE_CPP_SCE_FORGE_INLINE_LIST_H

#include <array>
#include <cstddef>
#include <iterator>
#include <type_traits>
#include <utility>

namespace SCE::Forge {

template <typename L, std::size_t Max, std::size_t Min> class Bounded;

namespace Detail {

/// Whether the contiguous lists `a` and `b` hold equal elements in the same
/// order.
template <typename A, typename B> constexpr bool equal_elements(const A &a, const B &b) {
    const std::size_t count = static_cast<std::size_t>(a.size());
    if (count != static_cast<std::size_t>(b.size())) {
        return false;
    }
    const auto *left = a.data();
    const auto *right = b.data();
    for (std::size_t index = 0; index < count; ++index) {
        if (!(left[index] == right[index])) {
            return false;
        }
    }
    return true;
}

}  // namespace Detail

/// At most `N` elements of `T`, held in the list itself, in a row.
template <typename T, std::size_t N> class InlineList {
    static_assert(std::is_default_constructible<T>::value, "the room of an in-place list holds a default element");

    static constexpr bool kFillsQuietly =
        std::is_nothrow_default_constructible<T>::value && std::is_nothrow_copy_assignable<T>::value;
    static constexpr bool kMovesQuietly =
        std::is_nothrow_default_constructible<T>::value && std::is_nothrow_move_assignable<T>::value;

public:
    /// The type of an element.
    using value_type = T;

    /// No element.
    InlineList() = default;

    /// `Count` elements of their default value, no more than there is room for
    /// by its type.
    template <std::size_t Count, std::enable_if_t<(Count <= N), int> = 0>
    constexpr explicit InlineList(std::integral_constant<std::size_t, Count>) : count_(Count) {}

    /// A copy of the elements `elements` holds, which there is room for by its
    /// type.
    template <typename L, std::size_t Max, std::size_t Min,
              std::enable_if_t<(Max <= N) && std::is_same<typename L::value_type, T>::value, int> = 0>
    constexpr explicit InlineList(const Bounded<L, Max, Min> &elements) noexcept(kFillsQuietly) {
        for (const T &element : elements) {
            items_[count_] = element;
            ++count_;
        }
    }

    /// A copy of the elements `other` holds.
    constexpr InlineList(const InlineList &other) noexcept(kFillsQuietly) : InlineList() {
        const std::size_t copied = other.count_;
        for (std::size_t index = 0U; index < copied; ++index) {
            items_[index] = other.items_[index];
        }
        count_ = copied;
    }

    /// The elements `other` holds, each moved out of it; `other` holds as many
    /// as before, each as a move leaves it.
    constexpr InlineList(InlineList &&other) noexcept(kMovesQuietly) : InlineList() {
        const std::size_t moved = other.count_;
        for (std::size_t index = 0U; index < moved; ++index) {
            items_[index] = std::move(other.items_[index]);
        }
        count_ = moved;
    }

    ~InlineList() = default;

    /// Hold a copy of the elements `other` holds, and no other.
    constexpr InlineList &operator=(const InlineList &other) & noexcept(kFillsQuietly && kMovesQuietly) {
        if (this != &other) {
            const std::size_t held = count_;
            const std::size_t copied = other.count_;
            for (std::size_t index = 0U; index < copied; ++index) {
                items_[index] = other.items_[index];
            }
            count_ = copied;
            release(items_, count_, held);
        }
        return *this;
    }

    /// Hold the elements `other` holds, each moved out of it, and no other.
    constexpr InlineList &operator=(InlineList &&other) & noexcept(kMovesQuietly) {
        if (this != &other) {
            const std::size_t held = count_;
            const std::size_t moved = other.count_;
            for (std::size_t index = 0U; index < moved; ++index) {
                items_[index] = std::move(other.items_[index]);
            }
            count_ = moved;
            release(items_, count_, held);
        }
        return *this;
    }

    /// Append a copy of `value` where there is room for it, and answer whether
    /// there was: a full list is left as it is.
    [[nodiscard]] constexpr bool push(const T &value) noexcept(std::is_nothrow_copy_assignable<T>::value) {
        if (count_ == N) {
            return false;
        }
        items_[count_] = value;
        ++count_;
        return true;
    }

    /// Append `value`, moved, where there is room for it, and answer whether
    /// there was: a full list is left as it is, and so is `value`.
    [[nodiscard]] constexpr bool push(T &&value) noexcept(std::is_nothrow_move_assignable<T>::value) {
        if (count_ == N) {
            return false;
        }
        items_[count_] = std::forward<T>(value);
        ++count_;
        return true;
    }

    /// Append an element that `write` writes where it stays, where there is room
    /// for one, and answer whether there was: a full list is left as it is, and
    /// `write` is not called. `write` is handed the element, which holds some
    /// value of its type, and writes the whole of it: what an element as large as
    /// its bounds is read through, with no copy of it made on the way.
    template <typename F> [[nodiscard]] constexpr bool pushWritten(F &&write) {
        if (count_ == N) {
            return false;
        }
        std::forward<F>(write)(items_[count_]);
        ++count_;
        return true;
    }

    /// Hold a copy of the elements `elements` holds, which there is room for by
    /// its type, and no other: each is copied to where it stays, with no list
    /// made on the way.
    template <typename L, std::size_t Max, std::size_t Min,
              std::enable_if_t<(Max <= N) && std::is_same<typename L::value_type, T>::value, int> = 0>
    constexpr void hold(const Bounded<L, Max, Min> &elements) noexcept(kFillsQuietly && kMovesQuietly) {
        const std::size_t held = count_;
        count_ = 0U;
        for (const T &element : elements) {
            items_[count_] = element;
            ++count_;
        }
        release(items_, count_, held);
    }

    /// Hold no element.
    constexpr void clear() noexcept(kMovesQuietly) {
        const std::size_t held = count_;
        count_ = 0U;
        release(items_, count_, held);
    }

    /// How many elements it holds.
    [[nodiscard]] constexpr std::size_t size() const noexcept {
        return count_;
    }

    /// Whether it holds no element.
    [[nodiscard]] constexpr bool empty() const noexcept {
        return count_ == 0U;
    }

    /// The first element, read only.
    [[nodiscard]] constexpr const T *data() const noexcept {
        return items_.data();
    }

    /// The element at `index`, read only; `index` must be below `size()`.
    [[nodiscard]] constexpr const T &operator[](std::size_t index) const & noexcept {
        return items_[index];
    }

    /// Where iteration starts: the first element.
    [[nodiscard]] constexpr const T *begin() const noexcept {
        return items_.data();
    }

    /// Where iteration ends: one past the last element held.
    [[nodiscard]] constexpr const T *end() const noexcept {
        return std::next(items_.data(), static_cast<std::ptrdiff_t>(count_));
    }

private:
    /// Let go of what the elements from `first` up to `last` hold, which the
    /// list holds no longer: each is given its default value where an element
    /// keeps something its end gives back, and an element that keeps nothing is
    /// left as it is.
    static constexpr void release([[maybe_unused]] std::array<T, N> &items, [[maybe_unused]] std::size_t first,
                                  [[maybe_unused]] std::size_t last) noexcept(kMovesQuietly) {
        if constexpr (!std::is_trivially_destructible<T>::value) {
            for (std::size_t index = first; index < last; ++index) {
                items[index] = T{};
            }
        }
    }

    std::array<T, N> items_{};
    std::size_t count_{0U};
};

/// Whether `a` and `b` hold equal elements in the same order, whatever room each
/// has for more.
template <typename T, std::size_t N, std::size_t M>
constexpr bool operator==(const InlineList<T, N> &a, const InlineList<T, M> &b) {
    return Detail::equal_elements(a, b);
}

/// Whether `a` and `b` differ.
template <typename T, std::size_t N, std::size_t M>
constexpr bool operator!=(const InlineList<T, N> &a, const InlineList<T, M> &b) {
    return !(a == b);
}

/// A text of at most `N` bytes, held in place.
template <std::size_t N> using InlineText = InlineList<char, N>;

namespace Detail {

/// Whether `L` is a list that holds its elements in itself.
template <typename L> struct IsInlineList : std::false_type {};

template <typename T, std::size_t N> struct IsInlineList<InlineList<T, N>> : std::true_type {};

}  // namespace Detail
}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_INLINE_LIST_H
