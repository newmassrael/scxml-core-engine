// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — flag_list
// A list of `bool` that grows as elements are added and holds each as a `bool`,
// one after another, so an element is named by a reference and the list is lent
// as a `Span<const bool>`. A `std::vector<bool>` packs its elements into bits and
// offers neither. It is what a list of `bool` that grows is held in
// (sce/forge/bounded.h, `Heap`; docs/adr/0086, section 16.12), so a place reads
// alike whichever storage it has.

#ifndef SCE_CPP_SCE_FORGE_FLAG_LIST_H
#define SCE_CPP_SCE_FORGE_FLAG_LIST_H

#include <algorithm>
#include <cstddef>
#include <initializer_list>
#include <iterator>
#include <memory>
#include <utility>
#include <valarray>
#include <vector>

namespace SCE::Forge {

/// A list of `bool`, each held as one, in a row.
class FlagList {
public:
    /// The type of an element.
    using value_type = bool;

    /// No element.
    FlagList() = default;

    /// `count` elements, each `flag`.
    FlagList(std::size_t count, bool flag) : flags_(flag, count), count_(count) {}

    /// The elements from `first` up to `last`.
    template <typename It, typename = typename std::iterator_traits<It>::iterator_category>
    FlagList(It first, It last) : flags_(static_cast<std::size_t>(std::distance(first, last))), count_(flags_.size()) {
        if (count_ != 0U) {
            // Where the copy ends is the room's end, which `count_` names.
            static_cast<void>(std::copy(first, last, std::begin(flags_)));
        }
    }

    /// The elements `flags` lists.
    FlagList(std::initializer_list<bool> flags) : FlagList(flags.begin(), flags.end()) {}

    /// The elements of `flags`, a list of `bool` as the standard library holds
    /// one: not explicit, so a place is made of what a caller has.
    FlagList(const std::vector<bool> &flags) : FlagList(flags.begin(), flags.end()) {}

    FlagList(const FlagList &) = default;
    FlagList &operator=(const FlagList &) & = default;

    /// The elements `other` holds, taken from it; `other` holds none.
    FlagList(FlagList &&other) noexcept : flags_(std::move(other.flags_)), count_(std::exchange(other.count_, 0U)) {}

    /// Hold the elements `other` holds, taken from it; `other` holds none.
    FlagList &operator=(FlagList &&other) & noexcept {
        if (this != &other) {
            flags_ = std::move(other.flags_);
            count_ = std::exchange(other.count_, 0U);
        }
        return *this;
    }

    ~FlagList() = default;

    /// Append `flag`.
    void push_back(bool flag) {
        emplace_back();
        back() = flag;
    }

    /// Append a `false`, to be written where it stays (`back`).
    void emplace_back() {
        if (count_ == flags_.size()) {
            std::valarray<bool> larger(count_ + std::max(count_, kLeastRoom));
            // Where the copy ends is `count_` places in, which is kept.
            static_cast<void>(std::copy(begin(), end(), std::begin(larger)));
            flags_.swap(larger);
        }
        flags_[count_] = false;
        ++count_;
    }

    /// The last element; the list must hold one.
    [[nodiscard]] bool &back() noexcept {
        return flags_[count_ - 1U];
    }

    /// Hold no element, and keep the room for those it held.
    void clear() noexcept {
        count_ = 0U;
    }

    /// How many elements it holds.
    [[nodiscard]] std::size_t size() const noexcept {
        return count_;
    }

    /// Whether it holds no element.
    [[nodiscard]] bool empty() const noexcept {
        return count_ == 0U;
    }

    /// The first element, read only; null where none was ever held.
    [[nodiscard]] const bool *data() const noexcept {
        return (flags_.size() == 0U) ? nullptr : std::addressof(flags_[0U]);
    }

    /// The element at `index`, read only; `index` must be below `size()`.
    [[nodiscard]] const bool &operator[](std::size_t index) const noexcept {
        return flags_[index];
    }

    /// Where iteration starts: the first element.
    [[nodiscard]] const bool *begin() const noexcept {
        return data();
    }

    /// Where iteration ends: one past the last element held.
    [[nodiscard]] const bool *end() const noexcept {
        return std::next(data(), static_cast<std::ptrdiff_t>(count_));
    }

private:
    /// The room the first element is given, in elements.
    static constexpr std::size_t kLeastRoom = 8U;

    /// The room of the list, whose first `count_` elements are those it holds:
    /// a `std::valarray` holds its elements in a row, of any type.
    std::valarray<bool> flags_;
    std::size_t count_{0U};
};

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_FLAG_LIST_H
