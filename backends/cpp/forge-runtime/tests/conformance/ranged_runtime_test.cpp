// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce/forge/ranged.h — an integer held to the range its type declares, the type a
// host answers an input in when the input declares one (docs/adr/0172, D1a). That
// no number becomes one unchecked is decided by the compiler, so it is asserted at
// compile time; what `from` admits at each edge of a range is checked at run time.
// This target is built at C++17, the standard it is for.

#include "sce/forge/ranged.h"

#include <cstdint>
#include <cstdio>
#include <limits>
#include <type_traits>

namespace {

int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                         \
        }                                                                                                              \
    } while (0)

using Lease = ::SCE::Forge::Ranged<std::uint64_t, UINT64_C(1000), UINT64_C(3600000)>;
using Negative = ::SCE::Forge::Ranged<std::int64_t, std::numeric_limits<std::int64_t>::min(), INT64_C(-1)>;
using Whole = ::SCE::Forge::Ranged<std::uint8_t, 0, 255>;

static_assert(!std::is_default_constructible<Lease>::value, "a ranged value is made from a number");
static_assert(!std::is_constructible<Lease, std::uint64_t>::value, "no number becomes one unchecked");
static_assert(!std::is_convertible<std::uint64_t, Lease>::value, "nor converts to one");
static_assert(Lease::MIN == UINT64_C(1000) && Lease::MAX == UINT64_C(3600000), "the range is the type's");
static_assert(Lease::of<UINT64_C(1000)>().get() == UINT64_C(1000),
              "a constant within the range is made at compile time");

}  // namespace

int main() {
    CHECK(!Lease::from(UINT64_C(999)).has_value(), "a number below the range is refused");
    CHECK(Lease::from(UINT64_C(1000)).has_value(), "the least value of the range is admitted");
    CHECK(Lease::from(UINT64_C(3600000)).has_value(), "the greatest value of the range is admitted");
    CHECK(!Lease::from(UINT64_C(3600001)).has_value(), "a number above the range is refused");
    CHECK(Lease::from(UINT64_C(1500))->get() == UINT64_C(1500), "a value answers the number it was made from");
    CHECK(Lease::from(UINT64_C(1500)) == Lease::of<UINT64_C(1500)>(), "made either way, one number is one value");
    CHECK(Negative::from(std::numeric_limits<std::int64_t>::min()).has_value(), "an open lower end is the type's own");
    CHECK(Negative::from(INT64_C(-1)).has_value(), "the greatest negative value is admitted");
    CHECK(!Negative::from(INT64_C(0)).has_value(), "zero is past a range that ends below it");
    CHECK(Whole::from(0).has_value() && Whole::from(255).has_value(), "a range of the type's own admits every value");
    if (failures != 0) {
        std::fprintf(stderr, "ranged_runtime_test: %d failure(s)\n", failures);
        return 1;
    }
    std::puts("ranged_runtime_test: ok");
    return 0;
}
