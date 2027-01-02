// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — bounded
// A list held together with the fact that it has no fewer elements than one
// bound and no more than another (docs/adr/0065 §6 R1, docs/adr/0077 §3). A
// codec's byte string holds at most its `sce:max-size`: the length field or the
// frame cannot say more, and the decoder refuses more, so a longer one has no
// frame. A value made of these types cannot present an element the encode
// would have to refuse, and the encode of a codec whose every refinement is a
// type refuses nothing (docs/adr/0081, step 4).
//
// `Bounded<L, Max, Min>` holds a list `L` and is checked once, by `make`; it
// has no mutable access to an element, so its elements cannot leave the bounds
// once it is made. A `Bounded` whose bounds lie within another's converts to it
// unchecked, since its type already says so: to a view without a copy, and to
// an owning list by an explicit copy. `Bytes<Max, Min>` is the view a generated
// value presents a byte string through, and what its constructor takes; the
// value keeps its own copy.
//
// A `Bounded` over a list that owns its elements is also the place a generated
// `sce-static` machine holds a text, a byte string and a list in, its bound in
// its type (docs/adr/0086, section 7.4): `OwnedText<Max, Storage>`,
// `OwnedBytes<Max, Storage>` and `OwnedList<T, Max, Storage>`, the owned
// counterparts of `Text`, `Bytes` and `List`, in a variable, a record's field
// and a payload's alike. Such a place grows only by `push`, which refuses past
// `Max`, is emptied by `clear`, starts at a literal by `literal`, whose length
// the compiler judges against the bound, and is read wherever the list it holds
// is expected, read only.
//
// `Storage` says where the elements lie (docs/adr/0086, section 16.12):
// `Inline` in the value itself, an `InlineList` (sce/forge/inline_list.h) that
// holds the bound's room and allocates nothing, and `Heap` in a `std::string`, a
// `std::vector` or, for `bool`, a `FlagList` (sce/forge/flag_list.h) that grows as
// elements are added. No type names one by default, so every place says where
// what it holds lies. What a `Bounded` answers does not depend on it: `make`
// judges the elements before it copies one, so what is refused is refused at the
// same count, and costs no allocation, whichever holds them.
//
// This mirrors the Rust runtime's `Bounded` (backends/rust/forge-runtime,
// `bounded.rs`), so the two languages' codecs hold the same refinement, and
// the owned forms mirror `sce-portable-bytes`' `SceString`, `SceBytes` and
// `BoundedList`, so the two languages' machines hold the same places.

#ifndef SCE_CPP_SCE_FORGE_BOUNDED_H
#define SCE_CPP_SCE_FORGE_BOUNDED_H

#include <cstddef>
#include <cstdint>
#include <iterator>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

#include "sce/forge/flag_list.h"
#include "sce/forge/inline_list.h"
#include "sce/forge/span.h"
#include "sce/forge/utf8.h"

namespace SCE::Forge {

/// The bound of a list, a byte string or a text the protocol states no bound
/// of (docs/adr/0077 §7): the largest `std::size_t`, past which no frame this
/// runtime reads has a length, so `Bounded` holds it with no second shape, as
/// the Rust runtime's `{ usize::MAX }` does.
inline constexpr std::size_t kUnbounded = SIZE_MAX;

template <typename L, std::size_t Max, std::size_t Min = 0> class Bounded;

/// Store in `to`, a place of a machine, the value `from` holds, held in either
/// storage: defined below, once both are.
template <typename To, typename From> void store(To &to, const From &from);

namespace Detail {

/// Whether `T` is a `Bounded`.
template <typename T> struct IsBounded : std::false_type {};

template <typename L, std::size_t Max, std::size_t Min> struct IsBounded<Bounded<L, Max, Min>> : std::true_type {};

/// Whether `T` is a `std::optional` of something.
template <typename T> struct IsOptional : std::false_type {};

template <typename T> struct IsOptional<std::optional<T>> : std::true_type {};

/// Whether a list `L` and a list `L2` hold the values of one type of a machine in
/// two storages: elements of two class types, a record's of either storage, which
/// `store` takes one of into the other. A text and a byte string are no such pair.
template <typename L, typename L2>
struct HoldInTwoStorages : std::bool_constant<!std::is_same<typename L::value_type, typename L2::value_type>::value &&
                                              std::is_class<typename L::value_type>::value &&
                                              std::is_class<typename L2::value_type>::value> {};

/// Whether `L` makes a list of `n` copies of a value: a list that owns its
/// elements, which can then hold the fewest a lower bound admits. The count is
/// asked as a value no constant gives: a constant zero such as `std::size_t{}`
/// is read by some compilers as a null pointer, which would let a view's
/// `(pointer, count)` constructor answer for a list that owns nothing.
template <typename L, typename = void> struct MakesCopies : std::false_type {};

template <typename L>
struct MakesCopies<L, std::void_t<decltype(L(std::declval<std::size_t>(), std::declval<typename L::value_type>()))>>
    : std::true_type {};

/// An in-place list owns its elements; it makes the fewest from a count its type
/// has room for.
template <typename T, std::size_t N> struct MakesCopies<InlineList<T, N>> : std::true_type {};

/// Whether `L` is an in-place list of the element type `M` holds.
template <typename L, typename M> struct HoldsElementsOf : std::false_type {};

template <typename T, std::size_t N, typename M>
struct HoldsElementsOf<InlineList<T, N>, M> : std::is_same<typename M::value_type, T> {};

/// Whether `L` has room for `Max` elements: an in-place list where its own room
/// is as large, and any other always.
template <typename L, std::size_t Max> struct HasRoomFor : std::true_type {};

template <typename T, std::size_t N, std::size_t Max>
struct HasRoomFor<InlineList<T, N>, Max> : std::bool_constant<(Max <= N)> {};

/// Whether `L` is made from the iterators of `M`, or in place from its elements:
/// an owning list made as a copy of what another list holds. The construction is
/// asked of `std::is_constructible` and not written in the specialization: GCC 8
/// reports one a view refuses there as an error, and does not leave the
/// specialization out.
template <typename L, typename M, typename = void> struct CopiesFrom : std::false_type {};

template <typename L, typename M>
struct CopiesFrom<L, M,
                  std::void_t<decltype(std::declval<const M &>().begin()), decltype(std::declval<const M &>().end())>>
    : std::disjunction<HoldsElementsOf<L, M>, std::is_constructible<L, decltype(std::declval<const M &>().begin()),
                                                                    decltype(std::declval<const M &>().end())>> {};

/// Whether `L` is a text: a list of `char`, which a `Bounded` holds only where
/// it is well-formed UTF-8, as a codec's `string` field is (docs/adr/0077 §3).
/// A byte string is a list of `std::uint8_t`, and holds any bytes.
template <typename L, typename = void> struct IsText : std::false_type {};

template <typename L>
struct IsText<L, std::void_t<typename L::value_type>> : std::is_same<std::remove_cv_t<typename L::value_type>, char> {};

/// The view of the elements `L` holds: a text's is a string view.
template <typename L>
using ViewOf = std::conditional_t<IsText<L>::value, std::string_view, Span<const typename L::value_type>>;

/// Whether a `V` is viewed as elements a list `L` holds.
template <typename L, typename V> struct IsViewedAs : std::is_convertible<const V &, ViewOf<L>> {};

template <typename L, std::size_t N> struct IsViewedAs<L, InlineText<N>> : IsText<L> {};

/// The elements of `value`, viewed as those a list `L` holds.
template <typename L, typename V> constexpr ViewOf<L> viewed(const V &value) {
    if constexpr (IsInlineList<V>::value) {
        return ViewOf<L>(value.data(), value.size());
    } else {
        return value;
    }
}

/// Whether `L` takes what a list `L2` holds with no call that says so, and
/// `quietly`, whether it then throws nothing: a view of a list, a list that
/// grows out of its like, and an in-place list out of one of another room, whose
/// elements the bounds of the two say it has room for.
template <typename L, typename L2> struct Takes : std::is_convertible<const L2 &, L> {
    static constexpr bool quietly = std::is_nothrow_constructible<L, const L2 &>::value;
};

template <typename T, std::size_t N, std::size_t N2>
struct Takes<InlineList<T, N>, InlineList<T, N2>> : std::true_type {
    static constexpr bool quietly =
        std::is_nothrow_default_constructible<T>::value && std::is_nothrow_copy_assignable<T>::value;
};

template <std::size_t N> struct Takes<std::string_view, InlineText<N>> : std::true_type {
    static constexpr bool quietly = true;
};

/// The list `L` of what `from` holds, whose bounds say that `L` has room for
/// it: viewed, held as it is, or copied, made where the caller holds it.
template <typename L, typename L2, std::size_t Max2, std::size_t Min2>
constexpr L listOf(const Bounded<L2, Max2, Min2> &from) noexcept(Takes<L, L2>::quietly) {
    if constexpr (IsInlineList<L>::value) {
        return L(from);
    } else if constexpr (std::is_convertible<const L2 &, L>::value) {
        return from.inner();
    } else if constexpr (std::is_same<L, std::string_view>::value) {
        return L(from.data(), from.size());
    } else {
        return L(from.begin(), from.end());
    }
}

/// Whether a list whose bounds are `Max2` and `Min2` lies within `Max` and `Min`.
template <std::size_t Max, std::size_t Min, std::size_t Max2, std::size_t Min2>
struct WithinBounds : std::bool_constant<Max2 <= Max && Min <= Min2> {};

/// Whether `T` is a `Bounded` whose bounds lie within `Max` and `Min`: a list a
/// source may present for a list of those bounds, of any type it holds its
/// entries in.
template <typename T, std::size_t Max, std::size_t Min = 0> struct IsBoundedWithin : std::false_type {};

template <typename L, std::size_t Max2, std::size_t Min2, std::size_t Max, std::size_t Min>
struct IsBoundedWithin<Bounded<L, Max2, Min2>, Max, Min> : WithinBounds<Max, Min, Max2, Min2> {};

/// The list a `Bounded` holds, lent read only wherever that list is expected:
/// a function that takes a `const std::vector<T> &` handed a grown list, a
/// `std::string` made of a grown text. Only a list that owns its elements is
/// lent so; a view converts to another view by its constructor, and what reads a
/// place of either storage takes a view of it. The conversion is a base's and not
/// a member template of `Bounded`, since a conversion function template that
/// yields a reference is not deduced where a `std::string` is copy-initialized
/// from it by every compiler: GCC refuses `std::string s = text;` through one.
template <typename Derived, typename L, bool Lends> class LendsItsList {};

template <typename Derived, typename L> class LendsItsList<Derived, L, true> {
public:
    constexpr operator const L &() const noexcept {
        return static_cast<const Derived &>(*this).inner();
    }
};

/// What a value is read as where it is converted to `To` implicitly, as a
/// variable of type `To` initialized from it is. Never defined: it is read in
/// `noexcept` and `decltype` alone, to ask whether that conversion throws.
template <typename To> void converts_to(To) noexcept;

/// Whether `T` holds its elements contiguously and says so with `data()` and
/// `size()`, and is no `Bounded`: the other side of a comparison with one.
template <typename T, typename = void> struct IsContiguous : std::false_type {};

template <typename T>
struct IsContiguous<T,
                    std::void_t<decltype(std::declval<const T &>().data()), decltype(std::declval<const T &>().size())>>
    : std::negation<IsBounded<T>> {};

}  // namespace Detail

/// A list `L` of at least `Min` elements and at most `Max`.
template <typename L, std::size_t Max, std::size_t Min>
class Bounded : public Detail::LendsItsList<Bounded<L, Max, Min>, L, Detail::MakesCopies<L>::value> {
    /// The base that lends the list, which every constructor names.
    using LendsBase = Detail::LendsItsList<Bounded, L, Detail::MakesCopies<L>::value>;

    static_assert(Min <= Max, "the bounds admit no list");
    static_assert(Detail::HasRoomFor<L, Max>::value, "an in-place list has room for the most its bounds admit");

public:
    /// The list it holds.
    using list_type = L;

    /// The type of an element, as the list it holds names it.
    using value_type = typename L::value_type;

    /// The most elements it holds.
    static constexpr std::size_t most = Max;

    /// The fewest elements it holds.
    static constexpr std::size_t least = Min;

    /// The fewest elements the bounds admit: none, or `Min` value-made ones in
    /// a list that owns its elements. A view holds no list of its own, so it
    /// has no default where it must hold some.
    template <typename M = L, std::enable_if_t<Min == 0 || Detail::MakesCopies<M>::value, int> = 0>
    constexpr Bounded() noexcept(Min == 0 && std::is_nothrow_default_constructible<L>::value)
        : LendsBase(), list_(fewest()) {}

    /// `list` held to the bounds, or nothing where it holds fewer than `Min`
    /// elements or more than `Max`, or is a text that is not well-formed
    /// UTF-8.
    [[nodiscard]] static constexpr std::optional<Bounded>
    make(L &&list) noexcept(std::is_nothrow_move_constructible<L>::value) {
        if (!holds(list)) {
            return std::nullopt;
        }
        return Bounded(Checked{}, std::forward<L>(list));
    }

    /// A copy of `list` held to the bounds, or nothing where it lies outside
    /// them: it is judged first, so what is refused is not copied.
    [[nodiscard]] static constexpr std::optional<Bounded>
    make(const L &list) noexcept(std::is_nothrow_copy_constructible<L>::value &&
                                 std::is_nothrow_move_constructible<L>::value) {
        if (!holds(list)) {
            return std::nullopt;
        }
        return Bounded(Checked{}, list);
    }

    /// A copy of the elements of `elements`, whatever holds them in a row, in a
    /// list that owns them, or nothing where they lie outside the bounds: they
    /// are viewed and judged first, so what is refused is not copied and nothing
    /// is allocated for it.
    template <typename V, typename M = L,
              std::enable_if_t<std::conjunction<Detail::MakesCopies<M>, Detail::IsViewedAs<M, V>>::value, int> = 0>
    [[nodiscard]] static constexpr std::optional<Bounded> make(const V &elements) {
        const std::optional<Viewed> judged = Viewed::make(Detail::viewed<L>(elements));
        if (!judged.has_value()) {
            return std::nullopt;
        }
        return std::optional<Bounded>(std::in_place, *judged);
    }

    /// The text of the string literal `text`, held in a text that owns it: its
    /// length, the `K - 1` bytes before the zero that ends a literal, is judged
    /// against the bounds where the literal is written, so a literal past them
    /// does not compile, and one within them is built whole, with nothing to
    /// refuse (docs/adr/0086, section 7.4). A zero inside the literal is one of
    /// its bytes. What a generated machine starts a text place at; the
    /// generator writes only well-formed UTF-8.
    template <std::size_t K, typename M = L,
              std::enable_if_t<Detail::IsText<M>::value && Detail::MakesCopies<M>::value, int> = 0>
    [[nodiscard]] static constexpr Bounded literal(const char (&text)[K]) {
        static_assert(K >= 1, "a string literal ends with the zero that is no byte of its text");
        static_assert(K - 1 <= Max, "the literal is longer than the bound its place holds");
        static_assert(Min <= K - 1, "the literal is shorter than the fewest its place holds");
        return Bounded(Viewed(typename Viewed::Checked{}, View(std::data(text), K - 1U)));
    }

    /// The `K` elements of `items`, held in a list that owns them: `K` is judged
    /// against the bounds where the elements are written, as a text literal's
    /// length is, so `literal({0x01, 0x02})` past the bound does not compile.
    /// What a generated machine starts a byte-string place at; an empty one
    /// starts at the default, which holds none.
    ///
    /// The type of an element is named through `M`, so that nothing of it is
    /// deduced: GCC 8 deduces `K` from braces only where the elements deduce
    /// too, and refuses an `int` written where `value_type` is a byte.
    template <std::size_t K, typename M = L,
              std::enable_if_t<!Detail::IsText<M>::value && Detail::MakesCopies<M>::value, int> = 0>
    [[nodiscard]] static constexpr Bounded literal(const typename M::value_type (&items)[K]) {
        static_assert(K <= Max, "the literal holds more elements than the bound its place holds");
        static_assert(Min <= K, "the literal holds fewer elements than the fewest its place holds");
        return Bounded(Viewed(typename Viewed::Checked{}, View(std::data(items), K)));
    }

    /// The list a `Bounded` within these bounds holds, viewed or held as it
    /// is: the bounds are its type's, so nothing is checked.
    template <
        typename L2, std::size_t Max2, std::size_t Min2,
        std::enable_if_t<Detail::WithinBounds<Max, Min, Max2, Min2>::value && Detail::Takes<L, L2>::value, int> = 0>
    constexpr Bounded(const Bounded<L2, Max2, Min2> &other) noexcept(Detail::Takes<L, L2>::quietly)
        : LendsBase(), list_(Detail::listOf<L>(other)) {}

    /// A copy of the elements a `Bounded` within these bounds holds, made in a
    /// list that owns them: explicit, since it copies.
    template <typename L2, std::size_t Max2, std::size_t Min2,
              std::enable_if_t<Detail::WithinBounds<Max, Min, Max2, Min2>::value && !Detail::Takes<L, L2>::value &&
                                   Detail::CopiesFrom<L, L2>::value,
                               int> = 0>
    constexpr explicit Bounded(const Bounded<L2, Max2, Min2> &other) : LendsBase(), list_(Detail::listOf<L>(other)) {}

    /// The list.
    [[nodiscard]] constexpr const L &inner() const noexcept {
        return list_;
    }

    /// How many elements it holds, at least `Min` and at most `Max`.
    [[nodiscard]] constexpr std::size_t size() const noexcept {
        return static_cast<std::size_t>(list_.size());
    }

    /// Whether it holds no element.
    [[nodiscard]] constexpr bool empty() const noexcept {
        return size() == 0;
    }

    /// The first element, read only, of a list that holds its elements in a
    /// row; a list that does not has none, and is read by iteration.
    template <typename M = L>
    [[nodiscard]] constexpr auto data() const noexcept -> decltype(std::declval<const M &>().data()) {
        return list_.data();
    }

    /// The element at `index`, read only; `index` must be below `size()`. A
    /// list that cannot be indexed has none.
    template <typename M = L>
    [[nodiscard]] constexpr auto operator[](std::size_t index) const noexcept
        -> decltype(std::declval<const M &>()[index]) {
        return list_[index];
    }

    /// Where iteration starts: the first element.
    [[nodiscard]] constexpr auto begin() const noexcept -> decltype(std::declval<const L &>().begin()) {
        return list_.begin();
    }

    /// Where iteration ends: one past the last element.
    [[nodiscard]] constexpr auto end() const noexcept -> decltype(std::declval<const L &>().end()) {
        return list_.end();
    }

    /// Append `value` where the list holds fewer than `Max` elements, and answer
    /// whether it did: a full list refuses it and is left as it was, so the list
    /// never holds more than its type says (docs/adr/0086, section 7.4). What a
    /// machine's `<sce:append>` writes through. A list that owns its elements
    /// has one; a text has none, since a byte appended could leave it no UTF-8:
    /// it takes a whole text (`pushAll`) or a scalar value (`pushScalar`).
    template <typename V, typename M = L,
              std::enable_if_t<!Detail::IsText<M>::value && Detail::MakesCopies<M>::value, int> = 0>
    [[nodiscard]] bool push(V &&value) {
        if (size() >= Max) {
            return false;
        }
        if constexpr (Detail::IsInlineList<L>::value) {
            return list_.push(std::forward<V>(value));
        } else {
            list_.push_back(std::forward<V>(value));
            return true;
        }
    }

    /// Append an element that `write` writes where it stays, where the list holds
    /// fewer than `Max`, and answer whether it did: a full list is left as it was,
    /// and `write` is not called. `write` is handed the element, which holds some
    /// value of its type, and writes the whole of it. What a reader of a list fills
    /// its elements through, so that none, however large its bounds make it, stands
    /// anywhere but in the list. The elements of a text are its bytes, and it has
    /// none of this, as it has no `push`.
    template <typename F, typename M = L,
              std::enable_if_t<!Detail::IsText<M>::value && Detail::MakesCopies<M>::value, int> = 0>
    [[nodiscard]] bool pushWritten(F &&write) {
        if (size() >= Max) {
            return false;
        }
        return appendWritten(std::forward<F>(write));
    }

    /// Append every element of `elements`, each taken as an element of the list,
    /// where there is room for all of them, and answer whether there was: a list
    /// without that room refuses them whole and is left as it was. A text takes a
    /// text, and refuses one that is not well-formed UTF-8 the same way, so what
    /// it holds stays so. What an algorithm appends a byte string, and a text,
    /// through (SCE_FORGE.md §4.12). A list that holds its elements in itself has
    /// it, since none of them moves while it is filled and `elements` may then be
    /// its own.
    template <typename R, typename M = L, std::enable_if_t<Detail::IsInlineList<M>::value, int> = 0>
    [[nodiscard]] bool pushAll(const R &elements) {
        const std::size_t count = static_cast<std::size_t>(elements.size());
        if (count > Max - size()) {
            return false;
        }
        if constexpr (Detail::IsText<L>::value) {
            static_assert(Detail::IsText<R>::value, "a text takes the bytes of a text");
            // One a `Bounded` holds was judged where it was made.
            if (!Detail::IsBounded<R>::value && !is_well_formed_utf8(elements.data(), count)) {
                return false;
            }
        }
        for (std::size_t index = 0U; index < count; ++index) {
            if (!list_.push(static_cast<value_type>(elements[index]))) {
                return false;
            }
        }
        return true;
    }

    /// Append the UTF-8 of the Unicode scalar value `codePoint`, one to four
    /// bytes, where there is room for all of them, and answer whether there was: a
    /// text without that room is left as it was, and so is one handed a code point
    /// that is no scalar value, which UTF-8 has no bytes for. What an algorithm
    /// appends a code point to the text it builds through (docs/adr/0184, D3).
    template <typename M = L, std::enable_if_t<Detail::IsText<M>::value && Detail::IsInlineList<M>::value, int> = 0>
    [[nodiscard]] bool pushScalar(std::uint32_t codePoint) {
        if (!is_unicode_scalar(codePoint)) {
            return false;
        }
        const EncodedScalar encoded = encode_utf8(codePoint);
        if (encoded.size > Max - size()) {
            return false;
        }
        for (std::size_t index = 0U; index < encoded.size; ++index) {
            if (!list_.push(encoded.bytes[index])) {
                return false;
            }
        }
        return true;
    }

    /// Hold a copy of the elements of `elements`, whatever holds them in a row,
    /// and no other, where they lie within the bounds, and answer whether they do:
    /// they are viewed and judged first, as `make` judges them, and a list handed
    /// what it does not admit is left as it was. Each is copied to where it stays,
    /// and `elements` may view the list's own. A `Bounded` within these bounds is
    /// admitted by its type. What an algorithm stores a text through, whose local
    /// holds it in itself (SCE_FORGE.md §3.4.1, "A text local is held to its
    /// bound"), and a reader what it read.
    template <typename V, typename M = L,
              std::enable_if_t<std::conjunction<Detail::MakesCopies<M>, Detail::IsViewedAs<M, V>>::value, int> = 0>
    [[nodiscard]] bool assign(const V &elements) {
        if constexpr (Detail::IsBoundedWithin<V, Max, Min>::value) {
            hold(elements);
            return true;
        } else {
            const std::optional<Viewed> judged = Viewed::make(Detail::viewed<L>(elements));
            if (!judged.has_value()) {
                return false;
            }
            hold(*judged);
            return true;
        }
    }

    /// Hold `list` itself, handed over, where it lies within the bounds, and
    /// answer whether it does: one that does not is refused, and the list held is
    /// left as it was. A list that grows takes what `list` allocated.
    template <typename M = L, std::enable_if_t<Detail::MakesCopies<M>::value, int> = 0>
    [[nodiscard]] bool assign(L &&list) {
        if (!holds(list)) {
            return false;
        }
        list_ = std::move(list);
        return true;
    }

    /// Hold a copy of the elements `other` holds, and no other. The bounds of
    /// `other` lie within these, so nothing is refused, and each element is copied
    /// to where it stays, or into a list that grows made of them: what an
    /// algorithm takes the list another returned through.
    template <typename L2, std::size_t Max2, std::size_t Min2, typename M = L,
              std::enable_if_t<Detail::WithinBounds<Max, Min, Max2, Min2>::value && Detail::MakesCopies<M>::value &&
                                   std::is_same<typename L2::value_type, typename M::value_type>::value,
                               int> = 0>
    void hold(const Bounded<L2, Max2, Min2> &other) {
        if constexpr (std::is_same<L, L2>::value) {
            list_ = other.inner();
        } else {
            // A list of another type over the same elements.
            if constexpr (Detail::IsInlineList<L>::value) {
                list_.hold(other);
            } else {
                list_ = Detail::listOf<L>(other);
            }
        }
    }

    /// ... of a list whose elements are held in the other storage, each stored
    /// where it stays (`store`), with none made on the way.
    template <typename L2, std::size_t Max2, std::size_t Min2, typename M = L,
              std::enable_if_t<Detail::WithinBounds<Max, Min, Max2, Min2>::value && Detail::MakesCopies<M>::value &&
                                   Detail::HoldInTwoStorages<M, L2>::value,
                               int> = 0>
    void hold(const Bounded<L2, Max2, Min2> &other) {
        list_.clear();
        for (const auto &element : other) {
            // The bounds of `other` say that there is room for each.
            static_cast<void>(appendWritten([&element](value_type &held) { Forge::store(held, element); }));
        }
    }

    /// Hold no element: what a machine's `<sce:clear>` does to a list, which
    /// then takes up to `Max` elements again. Only a list whose bounds admit
    /// none has it.
    template <typename M = L, std::enable_if_t<Min == 0 && Detail::MakesCopies<M>::value, int> = 0>
    void clear() noexcept {
        list_.clear();
    }

    /// The text it holds, viewed, wherever a `std::string_view` is expected: a
    /// text template's hole, a `std::string` made of it. Only a text that owns
    /// its bytes is viewed so. `V` is the target type the conversion is asked
    /// for.
    template <typename V, std::enable_if_t<std::is_same<V, std::string_view>::value && Detail::IsText<L>::value &&
                                               Detail::MakesCopies<L>::value,
                                           int> = 0>
    operator V() const noexcept {
        return V(list_.data(), list_.size());
    }

private:
    /// A list made of what another holds within these bounds is made through the
    /// view of it, which is a `Bounded` as well.
    template <typename L2, std::size_t Max2, std::size_t Min2> friend class Bounded;

    struct Checked {};

    /// The view of the elements it holds, and that view within its bounds.
    using View = Detail::ViewOf<L>;
    using Viewed = Bounded<View, Max, Min>;

    constexpr Bounded(Checked, L list) noexcept(std::is_nothrow_move_constructible<L>::value)
        : LendsBase(), list_(std::move(list)) {}

    /// Append an element that `write` writes where it stays, in a list that has
    /// room for one, and answer whether it had.
    template <typename F> bool appendWritten(F &&write) {
        if constexpr (Detail::IsInlineList<L>::value) {
            return list_.pushWritten(std::forward<F>(write));
        } else {
            list_.emplace_back();
            std::forward<F>(write)(list_.back());
            return true;
        }
    }

    /// Whether `list` lies within the bounds, and is well-formed UTF-8 where it
    /// is a text.
    static constexpr bool holds(const L &list) noexcept {
        if (!admits(static_cast<std::size_t>(list.size()))) {
            return false;
        }
        if constexpr (Detail::IsText<L>::value) {
            return is_well_formed_utf8(list.data(), static_cast<std::size_t>(list.size()));
        } else {
            return true;
        }
    }

    /// Whether a list of `count` elements lies within the bounds.
    static constexpr bool admits(std::size_t count) noexcept {
        if constexpr (Min == 0) {
            return count <= Max;
        } else {
            return Min <= count && count <= Max;
        }
    }

    static constexpr L fewest() {
        if constexpr (Min == 0) {
            return L();
        } else if constexpr (Detail::IsInlineList<L>::value) {
            return L(std::integral_constant<std::size_t, Min>{});
        } else {
            return L(Min, typename L::value_type{});
        }
    }

    L list_;
};

/// A byte string of at least `Min` bytes and at most `Max`, viewed: what a
/// generated value presents a codec's `bytes` element through, and what its
/// constructor takes (docs/adr/0077 §3, docs/adr/0081 step 4).
template <std::size_t Max, std::size_t Min = 0> using Bytes = Bounded<Span<const std::uint8_t>, Max, Min>;

/// A text of at least `Min` and at most `Max` UTF-8 bytes, viewed: what a
/// generated value presents a codec's `string` element through, and what its
/// constructor takes (docs/adr/0077 §3, docs/adr/0081 step 4). It holds
/// well-formed UTF-8 only, which `make` checks with the bound; the value keeps
/// its own copy, a `Bounded<std::string, Max, Min>`.
template <std::size_t Max, std::size_t Min = 0> using Text = Bounded<std::string_view, Max, Min>;

/// A list of at least `Min` and at most `Max` values of `T`, viewed: what a
/// generated value presents a codec's list of entries through, `T` the entry
/// codec's value (docs/adr/0065 §6 R2, docs/adr/0081 step 4). The value keeps
/// its own copy, a `Bounded<std::vector<T>, Max, Min>`.
template <typename T, std::size_t Max, std::size_t Min = 0> using List = Bounded<Span<const T>, Max, Min>;

/// The storage of a value whose elements lie in the value itself, with room for
/// the most its bound admits (docs/adr/0086, section 16.12): what it holds is
/// never allocated, and the value is as large as its bound.
struct Inline {
    /// The list of at most `Max` values of `T` it holds them in.
    template <typename T, std::size_t Max> using List = InlineList<T, Max>;

    /// The text of at most `Max` bytes it holds.
    template <std::size_t Max> using Text = InlineText<Max>;
};

namespace Detail {

/// The list that grows as elements of `T` are added and holds them in a row.
template <typename T> struct GrownList {
    using type = std::vector<T>;
};

/// A `std::vector<bool>` holds bits, and no `bool` a reference names.
template <> struct GrownList<bool> {
    using type = FlagList;
};

}  // namespace Detail

/// The storage of a value whose elements are allocated as they are added, up to
/// its bound (docs/adr/0086, section 16.12): the value itself is small whatever
/// its bound is.
struct Heap {
    /// The list of values of `T` it holds them in, whatever its bound.
    template <typename T, std::size_t> using List = typename Detail::GrownList<T>::type;

    /// The text it holds, whatever its bound.
    template <std::size_t> using Text = std::string;
};

/// A text of at least `Min` and at most `Max` UTF-8 bytes that owns them, held
/// in `Storage`, which is `Inline` or `Heap`: the one type a `string[Max]` is
/// held in by a generated machine's variable, a record's field, a payload's and
/// a schema unit's alike (docs/adr/0086, sections 7.4 and 16.12), and what
/// `Text` views. The owned counterpart of `Text`, as Rust's `SceString<N, S>` is
/// of a borrowed `str`.
template <std::size_t Max, typename Storage, std::size_t Min = 0>
using OwnedText = Bounded<typename Storage::template Text<Max>, Max, Min>;

/// A byte string of at least `Min` and at most `Max` bytes that owns them, held
/// in `Storage`, which is `Inline` or `Heap`: the type a `bytes[Max]` is held in
/// by a generated machine's variable, a record's field and a composed payload's
/// (docs/adr/0086, sections 7.4 and 16.12), and what `Bytes` views. The owned
/// counterpart of `Bytes`, as Rust's `SceBytes<N, S>` is.
template <std::size_t Max, typename Storage, std::size_t Min = 0>
using OwnedBytes = Bounded<typename Storage::template List<std::uint8_t, Max>, Max, Min>;

/// A list of at least `Min` and at most `Max` values of `T` that owns them, held
/// in `Storage`, which is `Inline` or `Heap`: the type a `list<T>[Max]` is held
/// in by a generated machine's variable, a record's field, a payload's and a
/// schema unit's alike (docs/adr/0086, sections 7.4 and 16.12), and what `List`
/// views. The owned counterpart of `List`, as Rust's `BoundedList<T, N, S>` is.
template <typename T, std::size_t Max, typename Storage, std::size_t Min = 0>
using OwnedList = Bounded<typename Storage::template List<T, Max>, Max, Min>;

/// The list of `map` of each element of `from`, in order, each element taken
/// as the `T` `map` answers, held in `Storage`, the place's, to the upper bound
/// of `from` and to no lower one: the copy a machine makes of a list into a
/// place whose element is copied by a conversion of its own (a text into a
/// larger bound), which the place then takes by widening, its own upper bound
/// being at least `from`'s (docs/adr/0086, sections 5.1 and 7.4). Every list
/// place of a machine admits none (`OwnedList<T, N, Storage>`), so no lower
/// bound is carried; a place of a lower bound does not take the copy and does
/// not compile. A place whose upper bound does not hold `from`'s does not
/// compile either, so the copy refuses nothing: no more elements are pushed
/// than `from` holds, which is at most `Max`.
template <typename T, typename Storage, typename L, std::size_t Max, std::size_t Min, typename F>
OwnedList<T, Max, Storage> widenedMap(const Bounded<L, Max, Min> &from, F &&map) {
    OwnedList<T, Max, Storage> to;
    for (const auto &element : from) {
        if (!to.push(map(element))) {
            break;
        }
    }
    return to;
}

/// A walk of a list as it stood when the walk began, with the position of each
/// element, counted from zero: what a machine's `<foreach>` that names the
/// position walks, where a statement of its body writes the list it walks. It
/// holds its own copy of the list, in the storage the list has, so nothing the
/// body writes moves it. A list the body writes no part of is walked where it is
/// held, and needs none.
template <typename L> class ListWalk {
public:
    /// The walk of `list` as it stands now, at its first element.
    explicit ListWalk(const L &list) : list_(list) {}

    /// Whether the walk stands at an element, and not past the last.
    [[nodiscard]] bool more() const noexcept {
        return position_ < list_.size();
    }

    /// Go on to the element after this one.
    void next() noexcept {
        ++position_;
    }

    /// How many elements come before the one it stands at.
    [[nodiscard]] std::uint32_t position() const noexcept {
        return position_;
    }

    /// The element it stands at, read only; there must be one (`more`).
    [[nodiscard]] decltype(auto) element() const noexcept {
        return list_[position_];
    }

private:
    L list_;
    std::uint32_t position_{0U};
};

template <typename L> ListWalk(const L &) -> ListWalk<L>;

/// `value` with every text, byte string and list it holds in the storage that
/// grows (`Heap`), each of the bounds it has: a copy of one held in place, and any
/// other value as it is. What a machine of a test hands a message's template
/// (docs/SCE_TEST_PROFILE.md §12.3), whose parameters are held as a message is.
template <typename V> constexpr const V &grown(const V &value) noexcept {
    return value;
}

/// ... of a list held in place, each element of it grown as well.
template <typename T, std::size_t N, std::size_t Max, std::size_t Min>
auto grown(const Bounded<InlineList<T, N>, Max, Min> &list) {
    if constexpr (Detail::IsText<InlineList<T, N>>::value) {
        return OwnedText<Max, Heap, Min>(list);
    } else {
        using Element = std::decay_t<decltype(grown(std::declval<const T &>()))>;
        return widenedMap<Element, Heap>(list, [](const T &element) { return Element(grown(element)); });
    }
}

/// ... and of a value that may be absent, its present value.
template <typename T>
auto grown(const std::optional<T> &value) -> std::optional<std::decay_t<decltype(grown(std::declval<const T &>()))>> {
    if (!value.has_value()) {
        return std::nullopt;
    }
    return std::decay_t<decltype(grown(std::declval<const T &>()))>(grown(*value));
}

// A machine whose deployment lets a place grow holds that place in the storage
// that grows and every other in place (docs/adr/0086, section 16.12), so a value
// may be held in one and written to the other. The two are types of one value at
// one bound, or at a wider one of the place's.

/// Store in `to`, a place of a machine, the value `from` holds, a value of the
/// place's type held in either storage, whose bounds lie within the place's: every
/// text, byte string and list is copied to where it stays, at every depth, with
/// none made on the way, and what `to` held before is held no more. An optional
/// place takes a value that may be absent, a present one, and `std::nullopt`. A
/// record and a union are the machine's own types, one for each storage, and it
/// declares beside each the `sceStore` that takes the other, found by the type of
/// `to`. `from` is no part of `to`, nor `to` of `from`.
template <typename To, typename From> void store(To &to, const From &from) {
    if constexpr (std::is_same<To, From>::value) {
        to = from;
    } else if constexpr (Detail::IsBounded<To>::value) {
        to.hold(from);
    } else if constexpr (std::is_same<From, std::nullopt_t>::value) {
        to.reset();
    } else if constexpr (Detail::IsOptional<From>::value) {
        if (from.has_value()) {
            Forge::store(to, *from);
        } else {
            to.reset();
        }
    } else if constexpr (Detail::IsOptional<To>::value) {
        Forge::store(to.has_value() ? *to : to.emplace(), from);
    } else if constexpr (std::is_assignable<To &, const From &>::value) {
        to = from;
    } else {
        sceStore(to, from);
    }
}

/// ... a value of the place's very type that nothing else holds, handed over: what
/// it allocated is the place's.
template <typename To> void store(To &to, To &&from) {
    to = std::move(from);
}

/// `from`, a value held in either storage, as a `To` made by `store`: what a
/// machine writes where an expression is to be of the type a place of the other
/// storage has.
template <typename To, typename From> To stored(const From &from) {
    To to{};
    Forge::store(to, from);
    return to;
}

/// Two lists of one count (docs/adr/0065 §6 R5): a codec that writes one number
/// for two lists holds both as this, so the number cannot disagree with either.
///
/// It is checked once, by `make`, and has no mutable access, so the two stay of
/// one count once it is made, as a `Bounded` stays within its bounds. Two lists
/// convert to two others as each list does, which keeps each count, so they
/// convert unchecked: to views without a copy, and to owning lists by an
/// explicit copy. This mirrors the Rust runtime's `Aligned`.
template <typename A, typename B> class Aligned {
public:
    /// Two lists made by default: the lists a count is shared by have no
    /// fewest entries, so both start empty.
    template <
        typename A2 = A, typename B2 = B,
        std::enable_if_t<std::is_default_constructible<A2>::value && std::is_default_constructible<B2>::value, int> = 0>
    constexpr Aligned() noexcept(std::is_nothrow_default_constructible<A>::value &&
                                 std::is_nothrow_default_constructible<B>::value)
        : first_(), second_() {}

    /// `first` and `second` as two lists of one count, or nothing where their
    /// counts differ.
    [[nodiscard]] static constexpr std::optional<Aligned>
    make(A first, B second) noexcept(std::is_nothrow_move_constructible<A>::value &&
                                     std::is_nothrow_move_constructible<B>::value) {
        if (static_cast<std::size_t>(first.size()) != static_cast<std::size_t>(second.size())) {
            return std::nullopt;
        }
        return Aligned(Checked{}, std::move(first), std::move(second));
    }

    /// The two lists two others of one count hold, viewed or held as they are.
    template <typename A2, typename B2,
              std::enable_if_t<std::is_convertible<const A2 &, A>::value && std::is_convertible<const B2 &, B>::value,
                               int> = 0>
    constexpr Aligned(const Aligned<A2, B2> &other) noexcept(std::is_nothrow_constructible<A, const A2 &>::value &&
                                                             std::is_nothrow_constructible<B, const B2 &>::value)
        : first_(other.first()), second_(other.second()) {}

    /// A copy of the two lists two others of one count hold, made in lists that
    /// own their entries: explicit, since it copies.
    template <
        typename A2, typename B2,
        std::enable_if_t<std::is_constructible<A, const A2 &>::value && std::is_constructible<B, const B2 &>::value &&
                             !(std::is_convertible<const A2 &, A>::value && std::is_convertible<const B2 &, B>::value),
                         int> = 0>
    constexpr explicit Aligned(const Aligned<A2, B2> &other) : first_(other.first()), second_(other.second()) {}

    /// The first list.
    [[nodiscard]] constexpr const A &first() const noexcept {
        return first_;
    }

    /// The second list.
    [[nodiscard]] constexpr const B &second() const noexcept {
        return second_;
    }

    /// How many entries each list holds.
    [[nodiscard]] constexpr std::size_t size() const noexcept {
        return static_cast<std::size_t>(first_.size());
    }

    /// Whether both lists are empty.
    [[nodiscard]] constexpr bool empty() const noexcept {
        return size() == 0;
    }

private:
    struct Checked {};

    constexpr Aligned(Checked, A first, B second) noexcept(std::is_nothrow_move_constructible<A>::value &&
                                                           std::is_nothrow_move_constructible<B>::value)
        : first_(std::move(first)), second_(std::move(second)) {}

    A first_;
    B second_;
};

/// Whether `a` and `b` hold equal first lists and equal second lists.
template <typename A, typename B, typename A2, typename B2>
constexpr bool operator==(const Aligned<A, B> &a, const Aligned<A2, B2> &b) {
    return a.first() == b.first() && a.second() == b.second();
}

/// Whether `a` and `b` differ.
template <typename A, typename B, typename A2, typename B2>
constexpr bool operator!=(const Aligned<A, B> &a, const Aligned<A2, B2> &b) {
    return !(a == b);
}

namespace Detail {

/// The type of the elements a list `T` holds, as iteration reads them.
template <typename T> using ElementOf = std::decay_t<decltype(*std::declval<const T &>().begin())>;

/// The iterator of a range `R`, as `begin` gives it on a `const R`.
template <typename R> using IteratorOf = decltype(std::declval<const R &>().begin());

/// Whether `R` is a range a source may present for a list no bound refines (a
/// begin and end pair, docs/adr/0081 §2): its `begin` and `end` compared by
/// `!=`, the iterator advanced by `++` and read by `*`. A range is read more
/// than once, so it is walked again from `begin`.
template <typename R, typename = void> struct IsRange : std::false_type {};

template <typename R>
struct IsRange<R, std::void_t<decltype(std::declval<const R &>().begin() != std::declval<const R &>().end()),
                              decltype(++std::declval<IteratorOf<R> &>()), decltype(*std::declval<IteratorOf<R> &>())>>
    : std::true_type {};

/// Whether `R` is a range whose every element converts to `T`.
template <typename R, typename T, typename = void> struct IsRangeOf : std::false_type {};

template <typename R, typename T>
struct IsRangeOf<R, T, std::enable_if_t<IsRange<R>::value>>
    : std::is_convertible<decltype(*std::declval<IteratorOf<R> &>()), T> {};

/// Whether walking the range `R` throws nothing: its `begin`, `end`, the
/// comparison, the advance and the read of an element.
template <typename R, typename = void> struct IsNothrowRange : std::false_type {};

template <typename R>
struct IsNothrowRange<R, std::enable_if_t<IsRange<R>::value>>
    : std::bool_constant<noexcept(std::declval<const R &>().begin()) && noexcept(std::declval<const R &>().end()) &&
                         noexcept(std::declval<const R &>().begin() != std::declval<const R &>().end()) &&
                         noexcept(++std::declval<IteratorOf<R> &>()) && noexcept(*std::declval<IteratorOf<R> &>())> {};

/// Whether walking the range `R` of elements that convert to `T`, and taking
/// each as `T`, throws nothing.
template <typename R, typename T, typename = void> struct IsNothrowRangeOf : std::false_type {};

template <typename R, typename T>
struct IsNothrowRangeOf<R, T, std::enable_if_t<IsRangeOf<R, T>::value>>
    : std::bool_constant<IsNothrowRange<R>::value && noexcept(converts_to<T>(*std::declval<IteratorOf<R> &>()))> {};

/// Whether a value of type `V` is a view of elements that belong to something
/// else: a `Bounded` over a list that owns nothing, a `Span`, a string view.
template <typename V> struct IsView : std::false_type {};

template <typename L, std::size_t Max, std::size_t Min>
struct IsView<Bounded<L, Max, Min>> : std::negation<MakesCopies<L>> {};

template <typename T> struct IsView<Span<T>> : std::true_type {};

template <typename C, typename T> struct IsView<std::basic_string_view<C, T>> : std::true_type {};

/// Whether what a read returning `R` presents lives on after the read: a
/// reference to an object, or a view returned by value. A list that owns its
/// elements, returned by value, dies at the end of the expression that read
/// it, and so does a view made of it; an encode that keeps a view of a read
/// past that expression asks this of the read.
template <typename R>
struct Lasting : std::disjunction<std::is_lvalue_reference<R>,
                                  std::conjunction<std::negation<std::is_reference<R>>, IsView<std::remove_cv_t<R>>>> {
};

/// What an encode keeps of a read returning `R` that it makes on some paths
/// only and uses past them, such as a body or a list one arm of a group holds:
/// the object a reference names, by its address, or what a read by value
/// returns, held whole. It keeps nothing until `keep` is called, and presents
/// what it keeps as a `const` object, as a `std::optional` does.
template <typename R> class Kept {
    using T = std::remove_cv_t<std::remove_reference_t<R>>;
    static constexpr bool by_address = std::is_lvalue_reference<R>::value;

public:
    /// Keeps `read`, what a read returning `R` returned.
    void keep(R read) noexcept(by_address || std::is_nothrow_move_constructible<T>::value) {
        if constexpr (by_address) {
            m_held = std::addressof(read);
        } else {
            m_held.emplace(std::move(read));
        }
    }

    /// Whether it keeps a read.
    [[nodiscard]] constexpr bool has_value() const noexcept {
        return static_cast<bool>(m_held);
    }

    /// Whether it keeps a read.
    constexpr explicit operator bool() const noexcept {
        return has_value();
    }

    /// What it keeps; it keeps a read.
    [[nodiscard]] constexpr const T &operator*() const noexcept {
        return *m_held;
    }

    /// What it keeps; it keeps a read.
    [[nodiscard]] constexpr const T *operator->() const noexcept {
        return std::addressof(**this);
    }

private:
    std::conditional_t<by_address, const T *, std::optional<T>> m_held{};
};

}  // namespace Detail

// A `Bounded` compares with what it holds, as a `std::vector` compares with
// another: the bounds are a fact about the value, not more of it, so
// `decoded.payload() == expected` reads as it would on the bare list.

/// Whether `a` and `b` hold equal elements in the same order.
template <typename L, std::size_t Max, std::size_t Min, typename L2, std::size_t Max2, std::size_t Min2>
constexpr bool operator==(const Bounded<L, Max, Min> &a, const Bounded<L2, Max2, Min2> &b) {
    return Detail::equal_elements(a, b);
}

/// Whether `a` and `b` differ.
template <typename L, std::size_t Max, std::size_t Min, typename L2, std::size_t Max2, std::size_t Min2>
constexpr bool operator!=(const Bounded<L, Max, Min> &a, const Bounded<L2, Max2, Min2> &b) {
    return !(a == b);
}

/// Whether `a` holds the elements of the contiguous list `b`, in order.
template <typename L, std::size_t Max, std::size_t Min, typename R,
          std::enable_if_t<Detail::IsContiguous<R>::value, int> = 0>
constexpr bool operator==(const Bounded<L, Max, Min> &a, const R &b) {
    return Detail::equal_elements(a, b);
}

/// Whether the contiguous list `a` holds the elements of `b`, in order.
template <typename R, typename L, std::size_t Max, std::size_t Min,
          std::enable_if_t<Detail::IsContiguous<R>::value, int> = 0>
constexpr bool operator==(const R &a, const Bounded<L, Max, Min> &b) {
    return Detail::equal_elements(a, b);
}

/// Whether `a` and the contiguous list `b` differ.
template <typename L, std::size_t Max, std::size_t Min, typename R,
          std::enable_if_t<Detail::IsContiguous<R>::value, int> = 0>
constexpr bool operator!=(const Bounded<L, Max, Min> &a, const R &b) {
    return !(a == b);
}

/// Whether the contiguous list `a` and `b` differ.
template <typename R, typename L, std::size_t Max, std::size_t Min,
          std::enable_if_t<Detail::IsContiguous<R>::value, int> = 0>
constexpr bool operator!=(const R &a, const Bounded<L, Max, Min> &b) {
    return !(a == b);
}

// A text compares with a string literal, which holds no size of its own and is
// read up to its first zero, as a machine compares a variable with the literal
// a guard writes (`title == "beta"`).

/// Whether the text `a` holds the characters of `b`, in order.
template <typename L, std::size_t Max, std::size_t Min, std::enable_if_t<Detail::IsText<L>::value, int> = 0>
bool operator==(const Bounded<L, Max, Min> &a, const char *b) {
    return std::string_view(a.data(), a.size()) == std::string_view(b);
}

/// Whether `a` holds the characters of the text `b`, in order.
template <typename L, std::size_t Max, std::size_t Min, std::enable_if_t<Detail::IsText<L>::value, int> = 0>
bool operator==(const char *a, const Bounded<L, Max, Min> &b) {
    return b == a;
}

/// Whether the text `a` and `b` differ.
template <typename L, std::size_t Max, std::size_t Min, std::enable_if_t<Detail::IsText<L>::value, int> = 0>
bool operator!=(const Bounded<L, Max, Min> &a, const char *b) {
    return !(a == b);
}

/// Whether `a` and the text `b` differ.
template <typename L, std::size_t Max, std::size_t Min, std::enable_if_t<Detail::IsText<L>::value, int> = 0>
bool operator!=(const char *a, const Bounded<L, Max, Min> &b) {
    return !(b == a);
}

// A text that owns its bytes is ordered with any text, by the bytes of the two
// (SCE_FORGE.md §3.4.1): the order `std::string` has, which is that of their
// code points.

namespace Detail {

/// Whether one of `A` and `B` is a text a `Bounded` owns and the other is a
/// text: two texts neither of which is a `Bounded` have an order of their own.
template <typename A, typename B>
struct AreOrderedTexts
    : std::conjunction<std::disjunction<IsBounded<A>, IsBounded<B>>, std::is_convertible<const A &, std::string_view>,
                       std::is_convertible<const B &, std::string_view>> {};

/// Below 0 where the text `a` comes before the text `b`, 0 where the two are
/// equal, and above 0 where it comes after.
template <typename A, typename B> int ordered(const A &a, const B &b) noexcept {
    const std::string_view left = a;
    const std::string_view right = b;
    return left.compare(right);
}

}  // namespace Detail

/// Whether the text `a` comes before the text `b`.
template <typename A, typename B, std::enable_if_t<Detail::AreOrderedTexts<A, B>::value, int> = 0>
bool operator<(const A &a, const B &b) noexcept {
    return Detail::ordered(a, b) < 0;
}

/// Whether the text `a` comes before the text `b` or is equal to it.
template <typename A, typename B, std::enable_if_t<Detail::AreOrderedTexts<A, B>::value, int> = 0>
bool operator<=(const A &a, const B &b) noexcept {
    return Detail::ordered(a, b) <= 0;
}

/// Whether the text `a` comes after the text `b`.
template <typename A, typename B, std::enable_if_t<Detail::AreOrderedTexts<A, B>::value, int> = 0>
bool operator>(const A &a, const B &b) noexcept {
    return Detail::ordered(a, b) > 0;
}

/// Whether the text `a` comes after the text `b` or is equal to it.
template <typename A, typename B, std::enable_if_t<Detail::AreOrderedTexts<A, B>::value, int> = 0>
bool operator>=(const A &a, const B &b) noexcept {
    return Detail::ordered(a, b) >= 0;
}

}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_BOUNDED_H
