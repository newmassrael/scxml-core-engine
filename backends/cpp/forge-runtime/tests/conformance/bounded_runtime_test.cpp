// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce/forge/bounded.h — a list held to a lower and an upper bound (docs/adr/0065
// §6 R1, docs/adr/0077 §3), which a generated C++ value presents a byte string
// through (docs/adr/0081, step 4). What converts to what is decided by the
// compiler, so those properties are `static_assert`s: a list within narrower
// bounds converts, to a view without a copy and to an owning list by an
// explicit copy, and one within looser bounds does not. What `make` admits and
// what a held list reads are checked at run time. This target is built at
// C++17, the standard it is for.

#include "sce/forge/bounded.h"

#include "sce/forge/algorithm.h"
#include "sce/forge/optional.h"
#include "sce/forge/span.h"

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace {

int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                         \
        }                                                                                                              \
    } while (0)

using ::SCE::Forge::Bounded;
using ::SCE::Forge::Bytes;
using ::SCE::Forge::Text;

using Owned = Bounded<std::vector<std::uint8_t>, 8>;
using OwnedAtLeastTwo = Bounded<std::vector<std::uint8_t>, 8, 2>;

// A view within narrower bounds converts implicitly; one within looser bounds
// does not convert at all.
static_assert(std::is_convertible<Bytes<4>, Bytes<8>>::value, "a tighter upper bound converts");
static_assert(std::is_convertible<Bytes<8, 2>, Bytes<8>>::value, "a tighter lower bound converts");
static_assert(!std::is_constructible<Bytes<8>, Bytes<16>>::value, "a looser upper bound does not");
static_assert(!std::is_constructible<Bytes<8, 2>, Bytes<8>>::value, "a looser lower bound does not");

// An owning list is viewed without a copy; a view is held by an explicit copy.
static_assert(std::is_convertible<Owned, Bytes<8>>::value, "an owned list is viewed implicitly");
static_assert(std::is_nothrow_constructible<Bytes<8>, const Owned &>::value, "viewing an owned list throws nothing");
static_assert(!std::is_convertible<Bytes<8>, Owned>::value, "a view is not copied implicitly");
static_assert(std::is_constructible<Owned, Bytes<8>>::value, "a view is copied explicitly");

// A list holds no element past its bound: a bare list is no `Bounded`, and the
// only door is `make`.
static_assert(!std::is_constructible<Owned, std::vector<std::uint8_t>>::value, "a bare list is checked by make");
static_assert(!std::is_constructible<Bytes<8>, std::vector<std::uint8_t>>::value, "a bare list is checked by make");

// A view holds no list of its own, so where it must hold some it has no default.
static_assert(std::is_default_constructible<Bytes<8>>::value, "an empty view lies within a bound of no fewest");
static_assert(!std::is_default_constructible<Bytes<8, 2>>::value, "a view has no fewest elements to hold");
static_assert(std::is_default_constructible<OwnedAtLeastTwo>::value, "an owning list holds the fewest itself");

void make_admits_exactly_the_lists_within_the_bounds() {
    const std::vector<std::uint8_t> none{};
    const std::vector<std::uint8_t> one{1};
    const std::vector<std::uint8_t> eight{1, 2, 3, 4, 5, 6, 7, 8};
    const std::vector<std::uint8_t> nine{1, 2, 3, 4, 5, 6, 7, 8, 9};
    CHECK(Bytes<8>::make(none).has_value(), "no element lies within a bound of no fewest");
    CHECK(Bytes<8>::make(eight).has_value(), "the most lies within the bound");
    CHECK(!Bytes<8>::make(nine).has_value(), "one past the most does not");
    CHECK((!Bytes<8, 2>::make(one).has_value()), "one short of the fewest does not");
    CHECK((Bytes<8, 2>::make(eight).has_value()), "a list between the fewest and the most does");
    CHECK(!Owned::make(nine).has_value(), "an owning list is held to the same bound");
}

void a_held_list_reads_as_the_list_it_holds() {
    const std::vector<std::uint8_t> bytes{7, 8, 9};
    const std::optional<Bytes<8>> view = Bytes<8>::make(bytes);
    CHECK(view.has_value(), "three bytes lie within eight");
    if (!view) {
        return;
    }
    CHECK(view->size() == 3 && !view->empty() && view->data() == bytes.data(), "a view views the list");
    CHECK((*view)[0] == 7 && (*view)[2] == 9, "it reads the elements by index");
    std::size_t sum = 0;
    for (const std::uint8_t b : *view) {
        sum += b;
    }
    CHECK(sum == 24, "it iterates the elements in order");
    CHECK(*view == bytes && bytes == *view && !(*view != bytes), "it compares with the list it holds");

    const Owned owned(*view);
    CHECK(owned == *view && owned.inner() == bytes, "an explicit copy holds the same elements");
    CHECK(owned.data() != bytes.data(), "and holds them in a list of its own");
    const Bytes<8> again = owned;
    CHECK(again.data() == owned.data(), "a view of an owned list views it without a copy");

    const std::vector<std::uint8_t> other{7, 8, 10};
    CHECK((*view != other && *view != std::vector<std::uint8_t>{7, 8}), "a different list differs");
}

// A text is a list of `char` and converts as a byte string does: an owned
// text is viewed without a copy, and a view is held by an explicit copy.
using OwnedText = Bounded<std::string, 8>;
static_assert(std::is_convertible<OwnedText, Text<8>>::value, "an owned text is viewed implicitly");
static_assert(!std::is_convertible<Text<8>, OwnedText>::value, "a text view is not copied implicitly");
static_assert(std::is_constructible<OwnedText, Text<8>>::value, "a text view is copied explicitly");
static_assert(!std::is_constructible<Text<8>, std::string_view>::value, "a bare text is checked by make");

void make_admits_a_text_only_of_well_formed_utf8() {
    CHECK(Text<8>::make(std::string_view("abc")).has_value(), "ASCII is UTF-8");
    CHECK(Text<8>::make(std::string_view("\xC3\xA9t\xC3\xA9")).has_value(), "two-byte sequences are UTF-8");
    CHECK(!Text<8>::make(std::string_view("\xC3")).has_value(), "a sequence cut short is not");
    CHECK(!Text<8>::make(std::string_view("\xFF")).has_value(), "a byte no sequence begins with is not");
    CHECK(!Text<8>::make(std::string_view("\xED\xA0\x80")).has_value(), "a surrogate is not");
    CHECK(!Text<2>::make(std::string_view("abc")).has_value(), "a text past its bound is not made either");
    CHECK(Text<8>::make(std::string_view()).has_value(), "an empty text is UTF-8");

    const std::string held("caf\xC3\xA9");
    const auto view = Text<8>::make(held);
    CHECK(view.has_value() && *view == held && view->size() == 5, "a text compares with the string it views");
    if (!view) {
        return;
    }
    const OwnedText owned(*view);
    CHECK(owned == held && owned.inner() == held && owned.data() != held.data(),
          "an explicit copy holds the same text in a string of its own");
}

void a_default_holds_the_fewest_elements_the_bounds_admit() {
    const Bytes<8> empty{};
    CHECK(empty.empty() && empty.size() == 0, "a view of no fewest is empty");
    const OwnedAtLeastTwo fewest{};
    CHECK(fewest.size() == 2 && fewest[0] == 0 && fewest[1] == 0, "an owning list holds the fewest, value-made");
}

// The places a generated machine holds a text, a byte string and a list in
// (docs/adr/0086, section 7.4) are the owning forms, under the names the
// generator spells, each with the storage its elements lie in (section 16.12):
// in the value itself, or allocated as they are added. Each is lent read only
// wherever the list it holds is expected, and a text is viewed wherever a
// `std::string_view` is; nothing converts into one but its own `make`,
// `literal` and a widening from a tighter bound.
using ::SCE::Forge::Heap;
using ::SCE::Forge::Inline;
template <typename Storage> using HeldText = ::SCE::Forge::OwnedText<4, Storage>;
template <typename Storage> using HeldBytes = ::SCE::Forge::OwnedBytes<3, Storage>;
template <typename Storage> using HeldList = ::SCE::Forge::OwnedList<std::uint16_t, 2, Storage>;
static_assert(std::is_same<HeldText<Heap>, Bounded<std::string, 4>>::value, "a held text is an owning text");
static_assert(std::is_same<HeldBytes<Heap>, Bounded<std::vector<std::uint8_t>, 3>>::value, "a held byte string too");
static_assert(std::is_same<HeldText<Inline>, Bounded<::SCE::Forge::InlineText<4>, 4>>::value,
              "and one held in place has the room of its bound");
static_assert(std::is_same<HeldBytes<Inline>, Bounded<::SCE::Forge::InlineList<std::uint8_t, 3>, 3>>::value,
              "as a byte string has");
static_assert(std::is_same<HeldList<Heap>::value_type, std::uint16_t>::value, "a list names the type of its element");
static_assert(std::is_same<HeldList<Inline>::value_type, std::uint16_t>::value, "in either storage");
static_assert(std::is_convertible<const HeldText<Heap> &, const std::string &>::value,
              "a held text is lent as a string");
static_assert(std::is_convertible<const HeldText<Heap> &, std::string_view>::value, "and viewed as one");
static_assert(std::is_convertible<const HeldText<Inline> &, std::string_view>::value,
              "a text held in place holds no string to lend, and is viewed as one");
static_assert(std::is_convertible<const HeldList<Heap> &, const std::vector<std::uint16_t> &>::value,
              "a held list is lent as the vector it holds");
static_assert(!std::is_convertible<const Text<4> &, const std::string &>::value, "a view lends no string");

/// What converts into a held place, and what does not, whichever storage holds
/// its elements.
template <typename Storage> struct HeldPlacesConvert {
    static_assert(!std::is_constructible<HeldText<Storage>, std::string>::value, "a bare string is checked by make");
    static_assert(!std::is_constructible<HeldText<Storage>, const char *>::value, "and so is a pointer to text");
    static_assert(std::is_convertible<::SCE::Forge::OwnedText<2, Storage>, HeldText<Storage>>::value,
                  "a tighter bound widens");
    static_assert(!std::is_constructible<::SCE::Forge::OwnedText<2, Storage>, HeldText<Storage>>::value,
                  "a looser one does not");
};
template struct HeldPlacesConvert<Heap>;
template struct HeldPlacesConvert<Inline>;

// A place's storage is part of its type: a value of the one is held in the other
// only where the copy is written.
static_assert(!std::is_convertible<HeldText<Heap>, HeldText<Inline>>::value, "a text moves in place by a copy");
static_assert(!std::is_convertible<HeldText<Inline>, HeldText<Heap>>::value, "and out of place by one");
static_assert(std::is_constructible<HeldText<Inline>, HeldText<Heap>>::value, "which its bounds say is held");
static_assert(std::is_constructible<HeldText<Heap>, HeldText<Inline>>::value, "either way");

template <typename Storage> void a_held_place_starts_at_a_literal_the_compiler_judges() {
    const auto text = HeldText<Storage>::literal("beta");
    CHECK(text == "beta" && "beta" == text && text != "bet" && text.size() == 4, "a text literal is held whole");
    const auto zero = HeldText<Storage>::literal("a\0b");
    CHECK(zero.size() == 3 && zero[1] == '\0', "a zero inside a literal is one of its bytes");
    const auto bytes = HeldBytes<Storage>::literal({0x01, 0xFF});
    CHECK((bytes == std::vector<std::uint8_t>{0x01, 0xFF}), "a byte-string literal holds each byte");
    const std::string_view viewed = text;
    CHECK(viewed == "beta" && std::string(viewed) == "beta", "a held text reads as the text");
}

void a_held_place_lends_the_string_or_the_vector_it_holds() {
    const auto text = HeldText<Heap>::literal("beta");
    const std::string &lent = text;
    CHECK(lent == "beta" && std::string(text) == "beta", "a held text reads as the string");
    HeldList<Heap> list;
    CHECK(list.push(std::uint16_t{7}), "an element lies within the bound");
    const std::vector<std::uint16_t> &vector = list;
    CHECK((vector == std::vector<std::uint16_t>{7}), "a held list is lent as the vector it holds");
}

template <typename Storage> void a_held_list_grows_only_within_its_bound() {
    const std::uint16_t seven = 7;
    const std::uint16_t eight = 8;
    const std::uint16_t nine = 9;
    HeldList<Storage> list;
    CHECK(list.push(seven) && list.push(eight), "two elements lie within a bound of two");
    CHECK(!list.push(nine), "a third is refused");
    CHECK(list.size() == 2 && list[0] == seven && list[1] == eight, "and the list is as it was before it");
    CHECK((list == std::vector<std::uint16_t>{seven, eight}), "it compares with a vector of its elements");
    list.clear();
    CHECK(list.empty() && list.push(nine) && list.size() == 1, "an emptied list takes elements again");

    using Shorter = ::SCE::Forge::OwnedText<2, Storage>;
    const auto widened = ::SCE::Forge::widenedMap<HeldText<Storage>, Storage>(
        ::SCE::Forge::OwnedList<Shorter, 2, Storage>::literal({Shorter::literal("ab"), Shorter::literal("c")}),
        [](const Shorter &element) -> HeldText<Storage> { return element; });
    const ::SCE::Forge::OwnedList<HeldText<Storage>, 3, Storage> place = widened;
    CHECK(place.size() == 2 && place[0] == "ab" && place[1] == "c", "a list widens element by element");
}

// What a message's template takes of a machine's value (docs/adr/0086, section
// 16.12): the same elements within the same bounds, in the storage that grows,
// and a value that holds none of either as it is.
void a_value_held_in_place_is_grown_with_what_it_holds() {
    using Name = ::SCE::Forge::OwnedText<2, Inline>;
    const auto text = ::SCE::Forge::grown(HeldText<Inline>::literal("beta"));
    static_assert(std::is_same<decltype(text), const HeldText<Heap>>::value, "a text grows to the bound it has");
    CHECK(text == "beta", "and holds the text it was made of");
    const auto names = ::SCE::Forge::grown(
        ::SCE::Forge::OwnedList<Name, 3, Inline>::literal({Name::literal("ab"), Name::literal("c")}));
    static_assert(
        std::is_same<decltype(names), const ::SCE::Forge::OwnedList<::SCE::Forge::OwnedText<2, Heap>, 3, Heap>>::value,
        "a list grows with each element it holds");
    CHECK(names.size() == 2 && names[0] == "ab" && names[1] == "c", "and holds them in order");
    const auto absent = ::SCE::Forge::grown(std::optional<Name>());
    static_assert(std::is_same<decltype(absent), const std::optional<::SCE::Forge::OwnedText<2, Heap>>>::value,
                  "a value that may be absent grows its present value");
    CHECK(!absent.has_value(), "an absent value stays absent");
    const auto present = ::SCE::Forge::grown(std::optional<Name>(Name::literal("ab")));
    CHECK(present.has_value() && *present == "ab", "and a present one is what it was");
    const std::uint16_t seven = 7;
    CHECK(::SCE::Forge::grown(seven) == seven, "a number is itself");
    const HeldText<Heap> grown = HeldText<Heap>::literal("beta");
    CHECK(&::SCE::Forge::grown(grown) == &grown, "and what already grows is not copied");
}

template <typename Storage> void an_element_is_written_into_a_held_list_only_within_its_bound() {
    HeldList<Storage> list;
    const auto seven = [](std::uint16_t &element) { element = 7; };
    CHECK(list.pushWritten(seven) && list.pushWritten(seven) && list.size() == 2 && list[1] == 7,
          "an element is written into the list while it has room");
    int asked = 0;
    CHECK(!list.pushWritten([&asked](std::uint16_t &) { ++asked; }) && asked == 0 && list.size() == 2,
          "one past the bound is refused, and none is written");
    ::SCE::Forge::OwnedList<bool, 2, Storage> flags;
    CHECK(flags.pushWritten([](bool &flag) { flag = true; }) && flags.size() == 1 && flags[0],
          "a truth value is written as any element is");
}

// A list of truth values holds each as a `bool` in a row, in either storage, so it
// is lent as a view and read by one spelling: a `std::vector<bool>` would lend none.
template <typename Storage> void a_held_list_of_flags_is_lent_as_a_view() {
    using Flags = ::SCE::Forge::OwnedList<bool, 12, Storage>;
    static_assert(std::is_convertible<const Flags &, ::SCE::Forge::List<bool, 12>>::value,
                  "it is viewed within its bound");
    Flags flags;
    for (int index = 0; index < 12; ++index) {
        CHECK(flags.push((index % 3) == 0), "a flag is appended while there is room");
    }
    CHECK(!flags.push(true) && flags.size() == 12, "one past the bound is refused");
    const ::SCE::Forge::List<bool, 12> view = flags;
    CHECK(view.data() == &flags[0] && view[9] && !view[11] && view == flags, "the view reads each where it is held");
    const Flags copy = flags;
    CHECK(copy == flags && copy.data() != flags.data(), "a copy holds its own");
    flags.clear();
    CHECK(flags.empty() && copy.size() == 12 && flags.push(true) && flags.size() == 1 && flags[0],
          "an emptied list takes flags again, and its copy keeps its own");
    CHECK(flags.pushWritten([](bool &) {}) && flags.size() == 2 && flags[0], "one is appended to be written");
}

void a_grown_list_of_flags_is_made_of_a_vector_of_them() {
    using Flags = ::SCE::Forge::OwnedList<bool, 3, Heap>;
    const auto made = Flags::make(std::vector<bool>{true, false, true});
    CHECK(made.has_value() && made->size() == 3 && (*made)[0] && !(*made)[1] && (*made)[2], "each flag is taken");
    CHECK(!Flags::make(std::vector<bool>(4, true)).has_value(), "one more than the bound is refused");
    ::SCE::Forge::FlagList from(2, true);
    const ::SCE::Forge::FlagList taken = std::move(from);
    CHECK(taken.size() == 2 && taken[1] && from.empty(), "a list handed over leaves none behind");
    const auto held = Flags::make(::SCE::Forge::OwnedList<bool, 3, Inline>::literal({false, true}));
    CHECK(held.has_value() && held->size() == 2 && !(*held)[0] && (*held)[1], "one held in place is copied");
}

template <typename Storage> void a_held_place_is_written_only_within_its_bound() {
    using Held = HeldText<Storage>;
    ::SCE::Forge::AlgorithmFailure fits;
    const Held within = ::SCE::Forge::Checked::held<Held>(fits, std::string("beta"));
    CHECK(!fits.failed() && within == "beta", "a text within the bound is held");
    const Held widened = ::SCE::Forge::Checked::held<Held>(fits, ::SCE::Forge::OwnedText<2, Storage>::literal("ab"));
    CHECK(!fits.failed() && widened == "ab", "a held text of another bound is copied as the text it is");

    ::SCE::Forge::AlgorithmFailure past;
    const Held refused = ::SCE::Forge::Checked::held<Held>(past, "gamma");
    CHECK(past.failed() && past.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "a text past the bound is a capacity failure");
    CHECK(refused.empty(), "and nothing of it is held, never a part cut to fit");

    ::SCE::Forge::AlgorithmFailure notText;
    const Held broken = ::SCE::Forge::Checked::held<Held>(notText, std::string("\xC3"));
    CHECK(notText.failed() && broken.empty(), "a text that is not UTF-8 has no place either");

    ::SCE::Forge::AlgorithmFailure listFits;
    const auto list = ::SCE::Forge::Checked::heldList<2, Storage>(listFits, std::vector<std::uint16_t>{1, 2});
    CHECK(!listFits.failed() && list.size() == 2, "an answered list within the bound is held");
    ::SCE::Forge::AlgorithmFailure listPast;
    const auto long_list = ::SCE::Forge::Checked::heldList<2, Storage>(listPast, std::vector<std::uint16_t>{1, 2, 3});
    CHECK(listPast.failed() && long_list.empty(), "one past the bound is refused whole");

    // The list an algorithm answers is one of its own bound, held in place.
    using Answered = ::SCE::Forge::OwnedList<std::uint16_t, 3, Inline>;
    ::SCE::Forge::AlgorithmFailure answered;
    const auto taken = ::SCE::Forge::Checked::heldList<2, Storage>(answered, Answered::literal({1, 2}));
    CHECK(!answered.failed() && taken.size() == 2 && taken[1] == 2, "one of a larger bound is held where it fits");
    const auto more = ::SCE::Forge::Checked::heldList<2, Storage>(answered, Answered::literal({1, 2, 3}));
    CHECK(answered.failed() && more.empty(), "and refused whole where it does not");

    // Judged for a place that may hold it otherwise, it stays in the answer.
    using Judged = ::SCE::Forge::OwnedList<std::uint16_t, 2, Inline>;
    ::SCE::Forge::AlgorithmFailure judged;
    const auto within = ::SCE::Forge::Checked::listWithin<2>(judged, Answered::literal({1, 2}));
    static_assert(std::is_same<decltype(within), const Judged>::value, "held to the place's bound, in place");
    CHECK(!judged.failed() && within.size() == 2, "a list within the place's bound is answered");
    static_assert(std::is_same<decltype(::SCE::Forge::Checked::listWithin<9000>(judged, Answered::literal({1}))),
                               Answered>::value,
                  "and takes no more room than its own bound for a place of a larger one");
    const auto beyond = ::SCE::Forge::Checked::listWithin<2>(judged, Answered::literal({1, 2, 3}));
    CHECK(judged.failed() && beyond.empty(), "and one past it is refused whole");
}

// An append to an algorithm's list takes the element while the list holds
// fewer than the bound its type states, and at the bound records
// capacity-exceeded and leaves the list as it was, though a list that grows
// could take it (SCE_FORGE.md §4.12); past a failure already recorded it appends
// nothing and keeps that failure.
template <typename Storage> void an_append_is_held_to_its_lists_bound() {
    using List = ::SCE::Forge::OwnedList<std::uint8_t, 2, Storage>;
    ::SCE::Forge::AlgorithmFailure f;
    List list;
    ::SCE::Forge::Checked::append(f, list, std::uint8_t{1});
    ::SCE::Forge::Checked::append(f, list, std::uint8_t{2});
    CHECK(!f.failed() && list.size() == 2 && list[1] == 2, "an append up to the bound is taken");
    ::SCE::Forge::Checked::append(f, list, std::uint8_t{3});
    CHECK(f.failed() && f.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "one past the bound is a capacity failure");
    CHECK(list.size() == 2 && list[1] == 2, "and nothing of it is appended");

    ::SCE::Forge::AlgorithmFailure earlier;
    earlier.fail(::SCE::Forge::AlgorithmError::Overflow);
    List kept;
    ::SCE::Forge::Checked::append(earlier, kept, std::uint8_t{1});
    CHECK(kept.empty() && earlier.error() == ::SCE::Forge::AlgorithmError::Overflow,
          "past a failure nothing is appended and the failure is kept");
}

// A byte string an algorithm builds takes a whole byte string, or the bytes of a
// text, where it has room for all of them, and none of them where it has not.
void a_byte_string_is_appended_whole_or_not_at_all() {
    using Built = ::SCE::Forge::OwnedBytes<4, Inline>;
    const std::vector<std::uint8_t> two{1, 2};
    ::SCE::Forge::AlgorithmFailure f;
    Built built;
    ::SCE::Forge::Checked::appendAll(f, built, ::SCE::Forge::Span<const std::uint8_t>(two));
    ::SCE::Forge::Checked::appendText(f, built, "\xC3\xA9");
    CHECK((!f.failed() && built == std::vector<std::uint8_t>{1, 2, 0xC3, 0xA9}), "bytes that fill it are taken");
    ::SCE::Forge::Checked::appendAll(f, built, std::vector<std::uint8_t>{});
    ::SCE::Forge::Checked::appendText(f, built, "");
    CHECK(!f.failed() && built.size() == 4, "and none are taken by a full one");

    Built three = Built::literal({7, 8, 9});
    ::SCE::Forge::Checked::appendAll(f, three, two);
    CHECK(f.failed() && f.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "two bytes where one has room are a capacity failure");
    CHECK((three == std::vector<std::uint8_t>{7, 8, 9}), "and neither is appended");
    ::SCE::Forge::Checked::appendText(f, three, "a");
    CHECK(three.size() == 3, "nor is one that would fit past a failure");

    ::SCE::Forge::AlgorithmFailure text;
    ::SCE::Forge::Checked::appendText(text, three, "ab");
    CHECK(text.failed() && three.size() == 3, "a text is appended whole or not at all as well");

    Built twice = Built::literal({5, 6});
    ::SCE::Forge::AlgorithmFailure own;
    ::SCE::Forge::Checked::appendAll(own, twice, twice);
    CHECK((!own.failed() && twice == std::vector<std::uint8_t>{5, 6, 5, 6}), "one is appended to itself once");

    Built proven;
    ::SCE::Forge::Proven::append(proven, std::uint8_t{1});
    ::SCE::Forge::Proven::appendAll(proven, two);
    ::SCE::Forge::Proven::appendText(proven, "a");
    CHECK((proven == std::vector<std::uint8_t>{1, 1, 2, 0x61}), "an append proven to find room records no failure");
}

// A text an algorithm stores in a place is copied to where it stays while it
// lies within the bound the place's type states; past it, or where it is not
// well-formed UTF-8, the store records capacity-exceeded, and the place is as it
// was (SCE_FORGE.md §3.4.1, "A text local is held to its bound").
template <typename Storage> void a_text_is_stored_only_within_the_bound_of_its_place() {
    using Held = ::SCE::Forge::OwnedText<4, Storage>;
    ::SCE::Forge::AlgorithmFailure f;
    Held held;
    ::SCE::Forge::Checked::assign(f, held, "ab");
    CHECK(!f.failed() && held == "ab", "a text within the bound is stored");
    ::SCE::Forge::Checked::assign(f, held, std::string("a\0bc", 4));
    CHECK(!f.failed() && held.size() == 4 && held[1] == '\0', "one that fills it, a zero among its bytes, is");
    ::SCE::Forge::Checked::assign(f, held, ::SCE::Forge::OwnedText<2, Heap>::literal("de"));
    CHECK(!f.failed() && held == "de", "one of a tighter bound is, and nothing of the last is left");
    ::SCE::Forge::Checked::assign(f, held, std::string_view(held).substr(1));
    CHECK(!f.failed() && held == "e", "a part of the text it holds is");
    ::SCE::Forge::Checked::assign(f, held, held);
    CHECK(!f.failed() && held == "e", "and so is that text itself");
    ::SCE::Forge::Checked::assign(f, held, "abcde");
    CHECK(f.failed() && f.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "one past the bound is a capacity failure");
    CHECK(held == "e", "and the place is as it was");
    ::SCE::Forge::Checked::assign(f, held, "a");
    CHECK(held == "e", "past a failure nothing is stored");

    ::SCE::Forge::AlgorithmFailure cut;
    ::SCE::Forge::Checked::assign(cut, held, "\xC3");
    CHECK(cut.failed() && held == "e", "bytes that are no UTF-8 are no text a place holds");
    ::SCE::Forge::Proven::assign(held, "abcd");
    CHECK(held == "abcd", "a store proven within the bound records no failure");
    CHECK(held.assign(std::string("fg")) && held == "fg", "a string handed over is held");
    CHECK(!held.assign(std::string("abcde")) && !held.assign(std::string("\xC3")) && held == "fg",
          "and one past the bound, or that is no UTF-8, is refused");

    std::optional<Held> maybe;
    ::SCE::Forge::AlgorithmFailure g;
    ::SCE::Forge::Checked::assign(g, maybe, "ab");
    CHECK(!g.failed() && maybe.has_value() && *maybe == "ab", "a place that may be absent takes a text");
    ::SCE::Forge::Checked::assign(g, maybe, std::optional<std::string_view>("cd"));
    CHECK(!g.failed() && maybe.has_value() && *maybe == "cd", "and the present value of another");
    ::SCE::Forge::Checked::assign(g, maybe, std::optional<std::string_view>());
    CHECK(!g.failed() && !maybe.has_value(), "and is absent where the other is");
    ::SCE::Forge::Checked::assign(g, maybe, "ab");
    ::SCE::Forge::Checked::assign(g, maybe, std::nullopt);
    CHECK(!g.failed() && !maybe.has_value(), "and where it is given none");
    ::SCE::Forge::Checked::assign(g, maybe, std::optional<std::string>("abcde"));
    CHECK(g.failed() && g.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "a present text past the bound is a capacity failure");
}

// A text an algorithm builds takes a whole text, or the UTF-8 of one code
// point, where it has room for all of it, and nothing where it has not
// (docs/adr/0184, D3).
void a_text_is_built_forward_within_its_bound() {
    using Built = ::SCE::Forge::OwnedText<8, Inline>;
    ::SCE::Forge::AlgorithmFailure f;
    Built built;
    ::SCE::Forge::Checked::appendText(f, built, "a");
    ::SCE::Forge::Checked::appendCodePoint(f, built, 0xE9U);
    ::SCE::Forge::Checked::appendCodePoint(f, built, 0x20ACU);
    CHECK(!f.failed() && built == "a\xC3\xA9\xE2\x82\xAC", "a text and two code points follow each other");
    ::SCE::Forge::Checked::appendCodePoint(f, built, 0x1F600U);
    CHECK(f.failed() && f.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "four bytes where two have room are a capacity failure");
    CHECK(built.size() == 6, "and none of them is appended");

    ::SCE::Forge::AlgorithmFailure text;
    ::SCE::Forge::Checked::appendText(text, built, "abc");
    CHECK(text.failed() && built.size() == 6, "a text is appended whole or not at all as well");
    ::SCE::Forge::AlgorithmFailure cut;
    ::SCE::Forge::Checked::appendText(cut, built, "\xE2");
    CHECK(cut.failed() && built.size() == 6, "bytes that are no UTF-8 are no text to append");

    for (const std::uint32_t none : {0xD800U, 0xDFFFU, 0x110000U}) {
        ::SCE::Forge::AlgorithmFailure surrogate;
        ::SCE::Forge::Checked::appendCodePoint(surrogate, built, none);
        CHECK(surrogate.failed() && surrogate.error() == ::SCE::Forge::AlgorithmError::OutOfRange,
              "a code point that is no scalar value is out of range");
        CHECK(built.size() == 6, "and nothing of it is appended");
    }

    const std::vector<std::pair<std::uint32_t, std::string>> encodings{
        {0x00U, std::string(1, '\0')},
        {0x7FU, "\x7F"},
        {0x80U, "\xC2\x80"},
        {0x7FFU, "\xDF\xBF"},
        {0x800U, "\xE0\xA0\x80"},
        {0xD7FFU, "\xED\x9F\xBF"},
        {0xE000U, "\xEE\x80\x80"},
        {0xFFFFU, "\xEF\xBF\xBF"},
        {0x10000U, "\xF0\x90\x80\x80"},
        {0x10FFFFU, "\xF4\x8F\xBF\xBF"},
    };
    for (const auto &[scalar, encoded] : encodings) {
        ::SCE::Forge::OwnedText<4, Inline> one;
        CHECK(one.pushScalar(scalar) && one == encoded, "a scalar value is encoded in its bytes");
    }
}

// A text an algorithm answers is copied into the result where it lies within the
// bound of the return, and is its capacity failure where it does not; a failure
// already recorded is handed on.
void a_text_is_answered_within_the_bound_of_the_return() {
    using Held = ::SCE::Forge::OwnedText<4, Inline>;
    using Answer = ::SCE::Forge::AlgorithmResult<Held>;
    const Answer fits = Answer::holding(std::string_view("abcd"));
    CHECK(fits.ok() && fits.value() == "abcd", "a text within the bound is answered");
    const Answer past = Answer::holding("abcde");
    CHECK(!past.ok() && past.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded, "one past it is not");

    ::SCE::Forge::AlgorithmFailure f;
    CHECK(::SCE::Forge::Checked::answered<Held>(f, "ab").ok(), "a text computed with no failure is answered");
    f.fail(::SCE::Forge::AlgorithmError::Overflow);
    const Answer failed = ::SCE::Forge::Checked::answered<Held>(f, "ab");
    CHECK(!failed.ok() && failed.error() == ::SCE::Forge::AlgorithmError::Overflow, "one that failed is not");

    using Maybe = std::optional<Held>;
    ::SCE::Forge::AlgorithmFailure g;
    const auto given = ::SCE::Forge::Checked::answered<Maybe>(g, std::optional<std::string_view>("ab"));
    CHECK(given.ok() && given.value().has_value() && *given.value() == "ab", "a present text is answered as one");
    const auto none = ::SCE::Forge::Checked::answered<Maybe>(g, std::nullopt);
    CHECK(none.ok() && !none.value().has_value(), "an absent one is answered as absent");
    const auto longer = ::SCE::Forge::Checked::answered<Maybe>(g, std::string_view("abcde"));
    CHECK(!longer.ok() && longer.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "a present text past the bound is not");
    const Maybe present = ::SCE::Forge::Proven::answered<Maybe>(std::string_view("ab"));
    CHECK(present.has_value() && *present == "ab", "a text answered where one may be absent is present");
    CHECK(!::SCE::Forge::Proven::answered<Maybe>(std::nullopt).has_value(), "and none is absent");
}

// A text a place owns is ordered with any text by the bytes of the two, whatever
// holds the other.
template <typename Storage> void a_held_text_is_ordered_by_its_bytes() {
    using Held = ::SCE::Forge::OwnedText<4, Storage>;
    const Held held = Held::literal("ab");
    const ::SCE::Forge::OwnedText<8, Inline> later = ::SCE::Forge::OwnedText<8, Inline>::literal("abc");
    CHECK(held < later && later > held && !(later < held), "a prefix comes first");
    CHECK(held <= held && held >= held && !(held < held) && !(held > held), "a text is equal to itself");
    CHECK(held < "b" && "a" < held && held >= "ab" && "ab" <= held, "a literal is ordered with it");
    CHECK(held > std::string("aa") && std::string_view("aa") < held, "and so is a string and a view");
    CHECK(held < "\xC3\xA9", "a byte above 0x7F comes after one below it");
}

// `x ?? d` over a text answers one that owns its bytes, so what a default
// computes outlives it.
void a_default_of_a_text_outlives_what_computes_it() {
    using Held = ::SCE::Forge::OwnedText<4, Inline>;
    const std::optional<std::string_view> lent{};
    const auto computed = ::SCE::Forge::otherwise(lent, [] { return std::string(64, 'x'); });
    static_assert(std::is_same<decltype(computed), const std::string>::value, "a view answers a text of its own");
    CHECK(computed == std::string(64, 'x'), "the default of an absent text is read whole");
    const std::optional<Held> held = Held::literal("ab");
    const auto present = ::SCE::Forge::otherwise(held, [] { return "longer than its bound"; });
    CHECK(present == "ab", "a present text is read");
    CHECK(::SCE::Forge::otherwise(std::optional<Held>(), [] { return "longer than its bound"; }) ==
              "longer than its bound",
          "and an absent one is a default of any length");
    CHECK(!::SCE::Forge::otherwise(std::optional<Held>(), [&lent] { return lent; }).has_value(),
          "which may be absent as well");
}

// `x ?? d` over a byte string held in place, or lent as a view, answers one that
// owns its bytes; and a byte string beside one that may be absent is made the one
// type both are, by its elements.
void a_byte_string_that_may_be_absent_is_read_as_its_bytes() {
    using Held = ::SCE::Forge::OwnedBytes<4, Inline>;
    using Lent = ::SCE::Forge::Span<const std::uint8_t>;
    using Kept = std::vector<std::uint8_t>;
    const Kept other{1, 2, 3, 4, 5};
    const auto fallback = [&other] { return other; };
    const std::optional<Held> held(Held::literal({7, 8}));
    const auto read = ::SCE::Forge::otherwise(held, fallback);
    static_assert(std::is_same<decltype(read), const Kept>::value, "a byte string held in place answers its bytes");
    CHECK((read == Kept{7, 8}), "a present byte string is read");
    CHECK(::SCE::Forge::otherwise(std::optional<Held>(), fallback) == other,
          "and an absent one is a default of any length");
    const auto lent = ::SCE::Forge::otherwise(std::optional<Lent>(Lent(other)), [] { return Kept{}; });
    static_assert(std::is_same<decltype(lent), const Kept>::value, "a view answers a byte string of its own");
    CHECK(lent == other, "of the bytes it views");
    CHECK((::SCE::Forge::otherwise(std::optional<Held>(), [&held] { return held; }) == std::optional<Kept>(Kept{7, 8})),
          "a default that may be absent is read by its present value");

    CHECK((::SCE::Forge::optionalBytes(Held::literal({9})) == std::optional<Kept>(Kept{9})),
          "a byte string is one that is present");
    CHECK((::SCE::Forge::optionalBytes(held) == std::optional<Kept>(Kept{7, 8})), "a present one is its bytes");
    CHECK(!::SCE::Forge::optionalBytes(std::optional<Held>()).has_value(), "an absent one stays absent");
    CHECK(!::SCE::Forge::optionalBytes(std::nullopt).has_value(), "and none is absent");
}

// A record as a generated machine declares it, a type for each storage and the
// function that stores one of either in it, found by the type of the place.
template <typename Storage> struct HeldRecord {
    std::uint16_t count;
    HeldText<Storage> name;
    std::optional<HeldBytes<Storage>> tag;
    ::SCE::Forge::OwnedList<HeldText<Storage>, 2, Storage> names;
};

template <typename Storage, typename From> void sceStore(HeldRecord<Storage> &to, const From &from) {
    ::SCE::Forge::store(to.count, from.count);
    ::SCE::Forge::store(to.name, from.name);
    ::SCE::Forge::store(to.tag, from.tag);
    ::SCE::Forge::store(to.names, from.names);
}

template <typename Storage> bool holds(const HeldRecord<Storage> &record, std::uint16_t count, const char *name) {
    return record.count == count && record.name == name && record.tag.has_value() && record.tag->size() == 2 &&
           record.names.size() == 1 && record.names[0] == name;
}

template <typename To, typename From> void a_value_is_stored_in_a_place_of_either_storage() {
    HeldRecord<From> beta{7, HeldText<From>::literal("beta"), HeldBytes<From>::literal({1, 2}), {}};
    CHECK(beta.names.push(beta.name), "a record is made in one storage");
    HeldRecord<To> record{};
    ::SCE::Forge::store(record, beta);
    CHECK(holds(record, 7, "beta"), "a record is stored field by field, whatever each field is");

    ::SCE::Forge::OwnedList<HeldRecord<From>, 2, From> two;
    CHECK(two.push(beta) && two.push(beta), "two records are held");
    ::SCE::Forge::OwnedList<HeldRecord<To>, 3, To> list;
    CHECK(list.push(record) && list.push(record) && list.push(record), "a place holds three others");
    ::SCE::Forge::store(list, two);
    CHECK(list.size() == 2 && holds(list[0], 7, "beta") && holds(list[1], 7, "beta"),
          "a list takes one of a tighter bound, and holds no other element");

    std::optional<HeldRecord<To>> optional;
    ::SCE::Forge::store(optional, beta);
    CHECK(optional.has_value() && holds(*optional, 7, "beta"), "an optional place takes a present value");
    ::SCE::Forge::store(optional, std::optional<HeldRecord<From>>());
    CHECK(!optional.has_value(), "and one that is absent");
    ::SCE::Forge::store(optional, std::optional<HeldRecord<From>>(beta));
    CHECK(optional.has_value() && holds(*optional, 7, "beta"), "and one that may be and is not");
    ::SCE::Forge::store(optional, std::nullopt);
    CHECK(!optional.has_value(), "and none");

    ::SCE::Forge::OwnedText<8, To> wider = ::SCE::Forge::OwnedText<8, To>::literal("longest");
    ::SCE::Forge::store(wider, beta.name);
    CHECK(wider == "beta", "a text takes one of a tighter bound");
    CHECK(holds(::SCE::Forge::stored<HeldRecord<To>>(beta), 7, "beta"), "and a value is made of one of either");
}

// A value of the place's own type that is handed over brings what it allocated.
void a_value_handed_over_is_not_copied() {
    using Held = ::SCE::Forge::OwnedBytes<4, Heap>;
    Held from = Held::literal({1, 2});
    const std::uint8_t *const allocated = from.data();
    Held place = Held::literal({9});
    ::SCE::Forge::store(place, std::move(from));
    CHECK(place.data() == allocated && place.size() == 2, "the place holds the very bytes");
}

// A walk that names each position goes over the list as it stood when the walk began,
// whatever is appended to the list meanwhile.
template <typename Storage> void a_walk_reads_the_list_as_it_stood() {
    HeldList<Storage> list = HeldList<Storage>::literal({7});
    int turns = 0;
    for (::SCE::Forge::ListWalk walk(list); walk.more(); walk.next()) {
        static_assert(std::is_same<decltype(walk.position()), std::uint32_t>::value, "a position is a uint32");
        CHECK(walk.position() == 0U && walk.element() == 7, "each element is read with its position");
        CHECK(list.push(static_cast<std::uint16_t>(walk.element() + 1)), "and the list grows beside the walk");
        ++turns;
    }
    CHECK(turns == 1 && list.size() == 2 && list[1] == 8, "which walks no element added since it began");
    list.clear();
    CHECK(!::SCE::Forge::ListWalk(list).more(), "a list of none has no element to stand at");
}

// The list a callee answers is held by a local with room for it, and a callee
// that failed hands on its failure and leaves the local as it was.
void a_list_is_taken_whole_from_an_answer() {
    using Answered = ::SCE::Forge::OwnedList<std::uint16_t, 2, Inline>;
    using Local = ::SCE::Forge::OwnedList<std::uint16_t, 3, Inline>;
    using Answer = ::SCE::Forge::AlgorithmResult<Answered>;
    Local local = Local::literal({7, 8, 9});
    ::SCE::Forge::AlgorithmFailure f;
    ::SCE::Forge::Checked::takeInto(f, local, Answer::success(Answered::literal({1, 2})));
    CHECK((!f.failed() && local == std::vector<std::uint16_t>{1, 2}),
          "the local holds the answer and no other element");
    ::SCE::Forge::Checked::takeInto(f, local, ::SCE::Forge::AlgorithmResult<Local>::success(Local::literal({4})));
    CHECK((!f.failed() && local == std::vector<std::uint16_t>{4}), "one of its own bound as well");
    ::SCE::Forge::Checked::takeInto(f, local, Answer::failure(::SCE::Forge::AlgorithmError::Overflow));
    CHECK(f.failed() && f.error() == ::SCE::Forge::AlgorithmError::Overflow, "a failure is handed on");
    CHECK((local == std::vector<std::uint16_t>{4}), "and the local is as it was");
}

/// Whether a list held as `P` takes whole one held as `A`.
template <typename P, typename A, typename = void> struct Takes : std::false_type {};

template <typename P, typename A>
struct Takes<P, A, std::void_t<decltype(std::declval<P &>().hold(std::declval<const A &>()))>> : std::true_type {};

static_assert(Takes<::SCE::Forge::OwnedBytes<4, Inline>, ::SCE::Forge::OwnedBytes<4, Inline>>::value,
              "a list takes one of its own bound");
static_assert(Takes<::SCE::Forge::OwnedBytes<4, Inline>, ::SCE::Forge::OwnedBytes<2, Heap>>::value,
              "and one of a tighter bound, whichever storage holds it");
static_assert(!Takes<::SCE::Forge::OwnedBytes<4, Inline>, ::SCE::Forge::OwnedBytes<8, Inline>>::value,
              "one of a looser bound does not compile");

// Two lists of one count convert as each list does, which keeps each count:
// owning lists are viewed without a copy, and views are held by an explicit
// copy. Two bare lists are no `Aligned`; the only door is `make`.
using ::SCE::Forge::Aligned;
using OwnedPair = Aligned<Owned, Owned>;
using ViewedPair = Aligned<Bytes<8>, Bytes<8>>;
static_assert(std::is_convertible<OwnedPair, ViewedPair>::value, "two owned lists are viewed implicitly");
static_assert(!std::is_convertible<ViewedPair, OwnedPair>::value, "two views are not copied implicitly");
static_assert(std::is_constructible<OwnedPair, ViewedPair>::value, "two views are copied explicitly");
static_assert(!std::is_constructible<Aligned<Bytes<4>, Bytes<4>>, ViewedPair>::value,
              "two lists within looser bounds do not convert");
static_assert(!std::is_constructible<ViewedPair, Bytes<8>, Bytes<8>>::value, "two bare lists are checked by make");

void make_admits_exactly_two_lists_of_one_count() {
    const std::vector<std::uint8_t> three{1, 2, 3};
    const std::vector<std::uint8_t> also_three{4, 5, 6};
    const std::vector<std::uint8_t> two{4, 5};
    const auto first = Bytes<8>::make(three);
    const auto second = Bytes<8>::make(also_three);
    const auto shorter = Bytes<8>::make(two);
    CHECK(first && second && shorter, "each list lies within its bound");
    if (!first || !second || !shorter) {
        return;
    }
    CHECK(!ViewedPair::make(*first, *shorter).has_value(), "two lists of different counts are not one count");
    const auto pair = ViewedPair::make(*first, *second);
    CHECK(pair.has_value(), "two lists of one count are");
    if (!pair) {
        return;
    }
    CHECK(pair->size() == 3 && !pair->empty(), "it holds the count of each");
    CHECK(pair->first() == three && pair->second() == also_three, "it reads each list as it was made");

    const OwnedPair owned(*pair);
    CHECK(owned == *pair && owned.first().data() != three.data(), "an explicit copy holds the same lists");
    const ViewedPair again = owned;
    CHECK(again == owned && again.first().data() == owned.first().data(), "a view of it views them");
    CHECK(owned != *ViewedPair::make(*second, *first), "two pairs of different lists differ");

    const ViewedPair empty{};
    CHECK(empty.empty() && empty.first().empty() && empty.second().empty(), "the default holds two empty lists");
}

// A range a source presents for a list no bound refines is any begin and end
// pair whose elements convert to the element type; walking one that throws is
// told apart from one that does not.
using ::SCE::Forge::Detail::IsNothrowRange;
using ::SCE::Forge::Detail::IsNothrowRangeOf;
using ::SCE::Forge::Detail::IsRange;
using ::SCE::Forge::Detail::IsRangeOf;

/// A range whose read of an element may throw.
struct ThrowingRange {
    struct Iterator {
        const std::string *at;

        bool operator!=(const Iterator &other) const noexcept {
            return at != other.at;
        }

        Iterator &operator++() noexcept {
            ++at;
            return *this;
        }

        const std::string &operator*() const {
            return *at;
        }
    };

    Iterator begin() const noexcept {
        return Iterator{nullptr};
    }

    Iterator end() const noexcept {
        return Iterator{nullptr};
    }
};

static_assert(IsRange<std::vector<std::string>>::value, "a vector is a range");
static_assert(IsRange<Text<8>>::value, "a bounded view is a range");
static_assert(!IsRange<int>::value, "a number is no range");
static_assert(IsRangeOf<std::vector<std::string>, std::string_view>::value, "texts are viewed as text");
static_assert(!IsRangeOf<std::vector<int>, std::string_view>::value, "numbers are not text");
static_assert(!IsRangeOf<int, int>::value, "a number is no range of numbers");
static_assert(IsNothrowRange<std::vector<std::string>>::value, "walking a vector throws nothing");
static_assert(IsNothrowRangeOf<std::vector<std::string>, std::string_view>::value,
              "viewing each text of a vector throws nothing");
static_assert(IsRangeOf<std::vector<const char *>, std::string>::value, "a pointer to text converts to a string");
static_assert(!IsNothrowRangeOf<std::vector<const char *>, std::string>::value, "copying each into a string can throw");
static_assert(IsRangeOf<ThrowingRange, std::string_view>::value, "a range of any iterator is a range");
static_assert(!IsNothrowRange<ThrowingRange>::value, "a read that can throw is seen");

}  // namespace

int main() {
    make_admits_exactly_the_lists_within_the_bounds();
    a_held_list_reads_as_the_list_it_holds();
    make_admits_a_text_only_of_well_formed_utf8();
    a_default_holds_the_fewest_elements_the_bounds_admit();
    make_admits_exactly_two_lists_of_one_count();
    a_held_place_starts_at_a_literal_the_compiler_judges<Heap>();
    a_held_place_starts_at_a_literal_the_compiler_judges<Inline>();
    a_held_place_lends_the_string_or_the_vector_it_holds();
    a_held_list_grows_only_within_its_bound<Heap>();
    a_held_list_grows_only_within_its_bound<Inline>();
    a_value_held_in_place_is_grown_with_what_it_holds();
    an_element_is_written_into_a_held_list_only_within_its_bound<Heap>();
    an_element_is_written_into_a_held_list_only_within_its_bound<Inline>();
    a_held_list_of_flags_is_lent_as_a_view<Heap>();
    a_held_list_of_flags_is_lent_as_a_view<Inline>();
    a_grown_list_of_flags_is_made_of_a_vector_of_them();
    a_held_place_is_written_only_within_its_bound<Heap>();
    a_held_place_is_written_only_within_its_bound<Inline>();
    an_append_is_held_to_its_lists_bound<Heap>();
    an_append_is_held_to_its_lists_bound<Inline>();
    a_byte_string_is_appended_whole_or_not_at_all();
    a_text_is_stored_only_within_the_bound_of_its_place<Heap>();
    a_text_is_stored_only_within_the_bound_of_its_place<Inline>();
    a_text_is_built_forward_within_its_bound();
    a_text_is_answered_within_the_bound_of_the_return();
    a_held_text_is_ordered_by_its_bytes<Heap>();
    a_held_text_is_ordered_by_its_bytes<Inline>();
    a_default_of_a_text_outlives_what_computes_it();
    a_byte_string_that_may_be_absent_is_read_as_its_bytes();
    a_value_is_stored_in_a_place_of_either_storage<Heap, Inline>();
    a_value_is_stored_in_a_place_of_either_storage<Inline, Heap>();
    a_value_is_stored_in_a_place_of_either_storage<Heap, Heap>();
    a_value_is_stored_in_a_place_of_either_storage<Inline, Inline>();
    a_value_handed_over_is_not_copied();
    a_walk_reads_the_list_as_it_stood<Heap>();
    a_walk_reads_the_list_as_it_stood<Inline>();
    a_list_is_taken_whole_from_an_answer();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::puts("bounded_runtime_test: all checks passed");
    return 0;
}
