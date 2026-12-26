// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce/forge/inline_list.h — a list that holds its elements in itself, and the
// `Bounded` over it a C++ machine holds a text, a byte string and a list in
// (docs/adr/0086, section 16.12). This program replaces the global allocation
// functions with ones that count, so it says what the header promises: a value
// held in place allocates nothing, whatever is done to it, and an element past a
// bound is refused before anything is copied, over a list that grows and over one
// that does not alike. This target is built at C++17, the standard it is for.

#include "sce/forge/inline_list.h"

#include "sce/forge/algorithm.h"
#include "sce/forge/bounded.h"

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <new>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace {

int failures = 0;

/// The allocations this program has made.
std::size_t allocations = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                         \
        }                                                                                                              \
    } while (0)

using ::SCE::Forge::Bounded;
using ::SCE::Forge::InlineList;
using ::SCE::Forge::InlineText;

/// The room of the texts and byte strings below: past what a `std::string` holds
/// in itself, so a copy of one that long into a list that grows allocates.
constexpr std::size_t kRoom = 48;

using PlaceText = Bounded<InlineText<kRoom>, kRoom>;
using PlaceBytes = Bounded<InlineList<std::uint8_t, kRoom>, kRoom>;
using GrownText = Bounded<std::string, kRoom>;
using GrownBytes = Bounded<std::vector<std::uint8_t>, kRoom>;

// What converts to what does not depend on which list a `Bounded` holds: a
// tighter bound widens, a looser one does not, a view is copied by a call that
// says so, and a bare list is judged by `make`.
using ShortText = Bounded<InlineText<4>, 4>;
static_assert(std::is_convertible<ShortText, PlaceText>::value, "a tighter bound widens");
static_assert(!std::is_constructible<ShortText, PlaceText>::value, "a looser one does not");
static_assert(std::is_convertible<PlaceText, ::SCE::Forge::Text<kRoom>>::value, "a text held in place is viewed");
static_assert(std::is_convertible<const PlaceText &, std::string_view>::value, "and viewed as a string view");
static_assert(std::is_convertible<PlaceBytes, ::SCE::Forge::Bytes<kRoom>>::value, "and a byte string as one");
static_assert(std::is_nothrow_constructible<::SCE::Forge::Text<kRoom>, const PlaceText &>::value,
              "viewing a text held in place throws nothing");
static_assert(!std::is_convertible<::SCE::Forge::Text<kRoom>, PlaceText>::value, "a view is not copied implicitly");
static_assert(std::is_constructible<PlaceText, ::SCE::Forge::Text<kRoom>>::value, "a view is copied explicitly");
static_assert(!std::is_convertible<GrownText, PlaceText>::value, "nor is a list that grows");
static_assert(std::is_constructible<PlaceText, GrownText>::value, "which is copied explicitly");
static_assert(std::is_constructible<GrownText, PlaceText>::value, "as a list held in place is into one that grows");
static_assert(!std::is_constructible<PlaceText, InlineText<kRoom>>::value, "a bare list is judged by make");
static_assert(!std::is_constructible<PlaceText, std::string_view>::value, "and so is a string view");

// A copy of a list throws nothing where one of its element does not, and a list
// of elements that keep nothing keeps nothing.
static_assert(std::is_nothrow_copy_constructible<PlaceText>::value &&
                  std::is_nothrow_move_constructible<PlaceText>::value,
              "a text held in place is copied without a throw");
static_assert(std::is_nothrow_default_constructible<PlaceBytes>::value, "and made empty without one");
static_assert(std::is_trivially_destructible<PlaceBytes>::value, "and its end does nothing");

/// Whether a list filled where the compiler evaluates it reads as it was filled.
constexpr bool a_list_is_filled_by_the_compiler() {
    InlineList<std::uint8_t, 2> list;
    const bool two = list.push(std::uint8_t{7}) && list.push(std::uint8_t{8});
    const bool third = list.push(std::uint8_t{9});
    const InlineList<std::uint8_t, 2> copy(list);
    list.clear();
    return two && !third && list.empty() && copy.size() == 2 && copy[0] == 7 && copy[1] == 8 &&
           copy.end() - copy.begin() == 2;
}

static_assert(a_list_is_filled_by_the_compiler(), "a list in place is of use to the compiler");

/// `length` bytes, each one letter, the first `first`.
std::string letters(std::size_t length, char first = 'a') {
    std::string text(length, 'z');
    if (!text.empty()) {
        text.front() = first;
    }
    return text;
}

void a_value_held_in_place_allocates_nothing() {
    const std::string text = letters(kRoom);
    const std::vector<std::uint8_t> bytes(kRoom, std::uint8_t{0xFF});
    const std::size_t before = allocations;

    const auto held = PlaceText::make(text);
    const auto octets = PlaceBytes::make(bytes);
    CHECK(held.has_value() && octets.has_value(), "a value of the bound itself is held");
    if (!held.has_value() || !octets.has_value()) {
        return;
    }
    CHECK(*held == text && held->size() == kRoom && *octets == bytes, "and reads as what it was made of");

    PlaceText other = PlaceText::literal("short");
    CHECK(other == "short" && other != *held, "a literal is held, and differs");
    other = *held;
    CHECK(other == *held, "an assignment holds the same text");
    const PlaceText moved = std::move(other);
    CHECK(moved == *held && std::string_view(moved) == std::string_view(text), "and so does a move");

    PlaceBytes filled;
    bool taken = true;
    for (std::size_t index = 0; index < kRoom; ++index) {
        taken = filled.push(std::uint8_t{0xFF}) && taken;
    }
    CHECK(taken && filled == *octets, "a byte string filled to its bound takes each byte");
    CHECK(!filled.push(std::uint8_t{0x00}) && filled == *octets, "one more is refused, and changes nothing");
    filled.clear();
    CHECK(filled.empty() && filled.push(std::uint8_t{0x01}) && filled.size() == 1, "an emptied one is filled again");

    const auto rows = Bounded<InlineList<PlaceText, 2>, 2>::literal({*held, PlaceText::literal("row")});
    const auto copied = rows;
    CHECK(copied == rows && copied[1] == "row", "a list of texts holds each in itself");

    CHECK(allocations == before, "and none of it allocates");
}

/// What an algorithm builds, answers and takes from another lies in the locals
/// and the answers themselves: a byte string filled past what a list that grows
/// would hold in itself, an append past its bound, and a list taken whole.
void what_an_algorithm_builds_allocates_nothing() {
    using Answer = ::SCE::Forge::AlgorithmResult<PlaceBytes>;
    const std::size_t before = allocations;

    const auto build = []() -> Answer {
        ::SCE::Forge::AlgorithmFailure failure;
        PlaceBytes built;
        ::SCE::Forge::Checked::append(failure, built, std::uint8_t{0x2A});
        ::SCE::Forge::Checked::appendText(failure, built, "seven b");
        for (std::size_t index = 0; index < 5; ++index) {
            const PlaceBytes eight = PlaceBytes::literal({1, 2, 3, 4, 5, 6, 7, 8});
            ::SCE::Forge::Checked::appendAll(failure, built, eight);
        }
        if (failure.failed()) {
            return Answer::failure(failure.error());
        }
        return Answer::success(built);
    };
    ::SCE::Forge::AlgorithmFailure failure;
    PlaceBytes held;
    ::SCE::Forge::Checked::takeInto(failure, held, build());
    CHECK(!failure.failed() && held.size() == kRoom && held[0] == 0x2A, "a byte string of the bound is answered");
    ::SCE::Forge::Checked::append(failure, held, std::uint8_t{0});
    CHECK(failure.failed() && held.size() == kRoom, "one more byte is a failure, and is not appended");

    CHECK(allocations == before, "and none of it allocates");
}

/// A value past the bound of `Text` and of `Bytes` is refused by every road into
/// one, and nothing is allocated for it.
template <typename Text, typename Bytes> void a_value_past_its_bound_costs_no_copy() {
    const std::string text = letters(kRoom + 1);
    const std::vector<std::uint8_t> bytes(kRoom + 1, std::uint8_t{1});
    std::string own = text;
    ::SCE::Forge::AlgorithmFailure past;
    const std::size_t before = allocations;

    CHECK(!Text::make(text).has_value(), "a string past the bound is no text");
    CHECK(!Text::make(std::string_view(text)).has_value(), "nor is a view of it");
    CHECK(!Text::make(text.c_str()).has_value(), "nor is a pointer to it");
    CHECK(!Text::make(std::move(own)).has_value(), "nor is one that is handed over");
    CHECK(!Bytes::make(bytes).has_value(), "a vector past the bound is no byte string");
    CHECK(!Bytes::make(::SCE::Forge::Span<const std::uint8_t>(bytes)).has_value(), "nor is a view of it");
    const Text held = ::SCE::Forge::Checked::held<Text>(past, text);
    CHECK(held.empty() && past.failed() && past.error() == ::SCE::Forge::AlgorithmError::CapacityExceeded,
          "and a machine's place records that it does not fit");

    CHECK(allocations == before, "nothing is copied before it is counted");
}

/// A value within the bound of `Text` is held by every road into one, and a text
/// that is no UTF-8 by none.
template <typename Text> void a_value_within_its_bound_is_held() {
    const std::string text = letters(kRoom, 'q');
    CHECK(Text::make(text) == text && Text::make(std::string(text)) == text, "a string of the bound is held");
    CHECK(Text::make(std::string_view(text)) == text && Text::make(text.c_str()) == text, "and so is a view of it");
    const auto of_place = Text::make(*PlaceText::make(text));
    const auto of_list = Text::make(PlaceText::literal("place").inner());
    CHECK(of_place == text && of_list == std::string("place"), "and a text held in place, or its list");
    CHECK(!Text::make("\xC3").has_value(), "a text cut short is held by neither");

    ::SCE::Forge::AlgorithmFailure fits;
    CHECK((::SCE::Forge::Checked::held<Text>(fits, text) == text), "a machine's place holds one that fits");
    CHECK((::SCE::Forge::Checked::held<Text>(fits, PlaceText::literal("ab")) == "ab"), "and one held in place");
    CHECK((::SCE::Forge::Proven::held<Text>(GrownText::literal("abc")) == "abc"), "and one that was proven to fit");
    CHECK(!fits.failed(), "and records no failure");

    const Text widened = Bounded<typename Text::list_type, kRoom, 2>::literal("wide");
    CHECK(widened == "wide", "a text of tighter bounds widens");
    const ::SCE::Forge::Text<kRoom> view = widened;
    const Text copied(view);
    CHECK(copied == widened, "a view of one is copied");
}

void a_list_in_place_starts_at_the_fewest_its_bounds_admit() {
    const Bounded<InlineList<std::uint16_t, 4>, 4, 2> fewest{};
    CHECK(fewest.size() == 2 && fewest[0] == 0 && fewest[1] == 0, "it holds the fewest, value-made");
    const Bounded<InlineList<std::uint16_t, 4>, 4> wider = fewest;
    CHECK(wider.size() == 2, "and widens to bounds that ask for none");
    const std::uint16_t one[] = {7};
    CHECK((!Bounded<InlineList<std::uint16_t, 4>, 4, 2>::make(one).has_value()), "one short of the fewest is refused");
}

/// The copies made of a `Counted`.
std::size_t copies = 0;

/// An element that counts each copy of itself.
struct Counted {
    std::uint8_t value{0};

    Counted() = default;

    explicit Counted(std::uint8_t of) : value(of) {}

    Counted(const Counted &other) : value(other.value) {
        ++copies;
    }

    Counted &operator=(const Counted &other) {
        value = other.value;
        ++copies;
        return *this;
    }
};

void a_copy_reads_the_elements_held_and_no_other() {
    InlineList<Counted, 16> list;
    CHECK(list.push(Counted(1)) && list.push(Counted(2)), "two of sixteen are held");
    copies = 0;
    const InlineList<Counted, 16> copy(list);
    CHECK(copies == 2 && copy.size() == 2 && copy[1].value == 2, "a copy copies the two");
    InlineList<Counted, 16> assigned;
    copies = 0;
    assigned = copy;
    CHECK(copies == 2 && assigned.size() == 2 && assigned[0].value == 1, "and so does an assignment");
}

void a_list_holds_another_in_one_copy_of_each_element() {
    InlineList<Counted, 2> two;
    CHECK(two.push(Counted(1)) && two.push(Counted(2)), "two are held");
    const auto answered = Bounded<InlineList<Counted, 2>, 2>::make(two);
    Bounded<InlineList<Counted, 16>, 16> local;
    CHECK(local.push(Counted(7)) && local.push(Counted(8)) && local.push(Counted(9)), "and three others");
    copies = 0;
    if (answered.has_value()) {
        local.hold(*answered);
    }
    CHECK(copies == 2 && local.size() == 2 && local[1].value == 2, "the two take the place of the three, copied once");
}

void an_element_is_written_where_it_stays() {
    InlineList<Counted, 2> list;
    copies = 0;
    const Counted *written = nullptr;
    const auto five = [&written](Counted &element) {
        element.value = 5;
        written = &element;
    };
    CHECK(list.pushWritten(five) && list.size() == 1 && list[0].value == 5, "an element is written");
    CHECK(written == &list[0] && copies == 0, "where it stays, with no copy of it made");
    CHECK(list.pushWritten(five) && list.size() == 2, "a second fills the list");
    written = nullptr;
    CHECK(!list.pushWritten(five) && list.size() == 2 && written == nullptr, "a third is refused, and is not written");
}

void lists_compare_as_the_elements_they_hold() {
    InlineList<std::uint8_t, 4> roomy;
    InlineList<std::uint8_t, 2> tight;
    CHECK(roomy == tight, "two empty lists are equal, whatever room each has");
    CHECK(roomy.push(std::uint8_t{7}) && roomy.push(std::uint8_t{8}) && roomy != tight, "one that holds more differs");
    roomy.clear();
    CHECK(roomy.push(std::uint8_t{7}) && tight.push(std::uint8_t{7}), "each holds a seven");
    CHECK(roomy == tight && !(roomy != tight), "what a list held before is no part of it");
    CHECK(tight.push(std::uint8_t{9}) && roomy.push(std::uint8_t{8}) && roomy != tight, "an element that differs does");
}

void an_element_no_longer_held_lets_go_of_what_it_kept() {
    const auto kept = std::make_shared<int>(1);
    InlineList<std::shared_ptr<int>, 3> list;
    CHECK(list.push(kept) && list.push(kept) && list.push(kept) && kept.use_count() == 4, "each element keeps it");
    const InlineList<std::shared_ptr<int>, 3> none{};
    InlineList<std::shared_ptr<int>, 3> one;
    CHECK(one.push(kept) && kept.use_count() == 5, "and one more");
    list = one;
    CHECK(list.size() == 1 && kept.use_count() == 3, "an assignment of a shorter list lets go of the rest");
    list = none;
    CHECK(list.empty() && kept.use_count() == 2, "one of an empty list lets go of all");
    CHECK(list.push(kept) && list.push(kept) && kept.use_count() == 4, "two are held again");
    list.hold(Bounded<std::vector<std::shared_ptr<int>>, 2>{});
    CHECK(list.empty() && kept.use_count() == 2, "and so does one that takes an empty list whole");
    one.clear();
    CHECK(one.empty() && kept.use_count() == 1, "and so does an emptied list");
}

}  // namespace

// The allocation functions of this program, each counted. They are not to be
// taken into their callers: a compiler that took in the one and not the other
// would see memory of one kind given back as the other.
[[gnu::noinline]] void *operator new(std::size_t size) {
    ++allocations;
    if (void *memory = std::malloc(size == 0 ? 1 : size)) {
        return memory;
    }
    throw std::bad_alloc();
}

[[gnu::noinline]] void operator delete(void *memory) noexcept {
    std::free(memory);
}

[[gnu::noinline]] void operator delete(void *memory, std::size_t) noexcept {
    std::free(memory);
}

int main() {
    a_value_held_in_place_allocates_nothing();
    what_an_algorithm_builds_allocates_nothing();
    a_value_past_its_bound_costs_no_copy<PlaceText, PlaceBytes>();
    a_value_past_its_bound_costs_no_copy<GrownText, GrownBytes>();
    a_value_within_its_bound_is_held<PlaceText>();
    a_value_within_its_bound_is_held<GrownText>();
    a_list_in_place_starts_at_the_fewest_its_bounds_admit();
    a_copy_reads_the_elements_held_and_no_other();
    a_list_holds_another_in_one_copy_of_each_element();
    an_element_is_written_where_it_stays();
    lists_compare_as_the_elements_they_hold();
    an_element_no_longer_held_lets_go_of_what_it_kept();
    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::puts("inline_list_runtime_test: all checks passed");
    return 0;
}
