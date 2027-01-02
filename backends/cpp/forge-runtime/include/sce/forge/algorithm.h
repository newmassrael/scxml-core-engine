// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce_forge_runtime — algorithm
// The integer arithmetic contract's runtime half. See SCE_FORGE.md §3.4.1.
//
// An algorithm that declares `<sce:return may-fail="true">` returns an
// `AlgorithmResult<T>`, and the generator lowers each of its integer
// `+ - * / %` and unary `-` to one of the `Checked` helpers. A helper
// computes the operation at the declared width, or records why it has no
// value there in the algorithm's `AlgorithmFailure` and yields 0. The
// generated body checks that record after every statement and returns the
// failure. No helper executes an operation the language leaves undefined:
// a division by zero and a signed overflow are refused before they happen,
// and no exception is thrown (the embedded profile has none).
//
// An operation the author names as wrapping or saturating (`wrappingSub(a, b)`,
// `saturatingSub(a, b)`; docs/adr/0063) has a value on every input, in a
// `may-fail` body or not, and is lowered to the `Wrapping` and `Saturating`
// helpers, which take no failure record. So is `max(a, b)` or `min(a, b)`
// (SCE_FORGE.md §3.4.2), lowered to the `Lattice` helpers.

#ifndef SCE_CPP_SCE_FORGE_ALGORITHM_H
#define SCE_CPP_SCE_FORGE_ALGORITHM_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <iterator>
#include <limits>
#include <optional>
#include <string_view>
#include <type_traits>
#include <utility>

#include "sce/forge/bounded.h"

namespace SCE::Forge {

/// Why a `may-fail` algorithm has no value to return.
enum class AlgorithmError : std::uint8_t {
    /// An integer result outside its declared width.
    Overflow,
    /// An integer `/` or `%` by zero.
    DivideByZero,
    /// An append to a list, a byte string or a text an algorithm builds past its
    /// bound (`Checked::append`, `Checked::appendAll`, `Checked::appendText`,
    /// `Checked::appendCodePoint`), or a text, a byte string or a list past the
    /// bound of the place it is written to (`Checked::assign`, `Checked::held`,
    /// `Checked::heldList`) or answered in (`AlgorithmResult::holding`). A text
    /// that is not well-formed UTF-8 is held in no place either, and is
    /// reported the same way.
    CapacityExceeded,
    /// A `<sce:require>` precondition that does not hold: an input outside
    /// the algorithm's domain.
    Precondition,
    /// An index below 0 or not below its collection's length, or a code point
    /// appended to a text that is no Unicode scalar value (docs/adr/0184, D3).
    OutOfRange,
    /// A text made a regular expression (`regexp(t)`, docs/adr/0149, D3)
    /// that is no I-Regexp: RFC 9485's grammar stops in it.
    InvalidRegexp,
    /// A text made a regular expression that is an I-Regexp whose Thompson
    /// automaton has more states than the build's `regexp_nfa_states`.
    RegexpTooLarge,
};

/// The failure's name in the contract — the spelling every backend shares.
constexpr const char *contractName(AlgorithmError error) noexcept {
    switch (error) {
    case AlgorithmError::Overflow:
        return "overflow";
    case AlgorithmError::DivideByZero:
        return "divide-by-zero";
    case AlgorithmError::CapacityExceeded:
        return "capacity-exceeded";
    case AlgorithmError::Precondition:
        return "precondition";
    case AlgorithmError::OutOfRange:
        return "out-of-range";
    case AlgorithmError::InvalidRegexp:
        return "invalid-regexp";
    case AlgorithmError::RegexpTooLarge:
        return "regexp-too-large";
    }
    return "overflow";
}

namespace Detail {

/// `value` held in `place` as `Bounded::assign` holds it, and whether it lies
/// within the place's bounds.
template <typename L, std::size_t Max, std::size_t Min, typename V>
bool holds(Bounded<L, Max, Min> &place, const V &value) {
    return place.assign(value);
}

/// `value` held as the present value of `place`, and whether it lies within the
/// bounds of what `place` holds.
template <typename B, typename V> bool holds(std::optional<B> &place, const V &value) {
    if (!place.has_value()) {
        place.emplace();
    }
    return holds(*place, value);
}

/// The present value of `value` held in `place`, which is absent where
/// `value` is.
template <typename B, typename V> bool holds(std::optional<B> &place, const std::optional<V> &value) {
    if (!value.has_value()) {
        place.reset();
        return true;
    }
    return holds(place, *value);
}

template <typename B> bool holds(std::optional<B> &place, std::nullopt_t) noexcept {
    place.reset();
    return true;
}

}  // namespace Detail

/// What a `may-fail` algorithm returns, and every algorithm that returns a
/// text, whose bound the text may pass (SCE_FORGE.md §4.12): its value, or why
/// it has none. The value lies in the result, as large as its bound where it is
/// held in place, so it is copied into it once and a failure makes no other.
template <typename T> class AlgorithmResult {
public:
    static AlgorithmResult success(const T &value) {
        return AlgorithmResult(value);
    }

    static AlgorithmResult success(T &&value) {
        return AlgorithmResult(std::forward<T>(value));
    }

    static AlgorithmResult failure(AlgorithmError error) {
        return AlgorithmResult(Failed{}, error);
    }

    /// The result whose value, a `Bounded` that holds its elements in itself
    /// (`OwnedText`) or an optional one, holds a copy of `value` made there,
    /// where `value` lies within its bounds, and the capacity failure where it
    /// does not: what an algorithm answers a text through that it did not build
    /// in the place.
    template <typename V> static AlgorithmResult holding(const V &value) {
        AlgorithmResult result;
        if (!Detail::holds(result.value_, value)) {
            result.ok_ = false;
            result.error_ = AlgorithmError::CapacityExceeded;
        }
        return result;
    }

    bool ok() const noexcept {
        return ok_;
    }

    /// The value; meaningful only when `ok()`.
    const T &value() const noexcept {
        return value_;
    }

    /// Why there is no value; meaningful only when `!ok()`.
    AlgorithmError error() const noexcept {
        return error_;
    }

private:
    struct Failed {};

    AlgorithmResult() = default;

    explicit AlgorithmResult(const T &value) : value_(value) {}

    explicit AlgorithmResult(T &&value) : value_(std::forward<T>(value)) {}

    AlgorithmResult(Failed, AlgorithmError error) : ok_(false), error_(error) {}

    T value_{};
    bool ok_{true};
    AlgorithmError error_{AlgorithmError::Overflow};
};

/// The first failure a body's checked operations recorded. Later ones are
/// kept out: the statement that failed first is the one the caller learns
/// of, whatever else the same expression evaluated after it.
class AlgorithmFailure {
public:
    void fail(AlgorithmError error) noexcept {
        if (!failed_) {
            failed_ = true;
            error_ = error;
        }
    }

    bool failed() const noexcept {
        return failed_;
    }

    AlgorithmError error() const noexcept {
        return error_;
    }

private:
    bool failed_ = false;
    AlgorithmError error_ = AlgorithmError::Overflow;
};

namespace Checked {
namespace Detail {

/// `v` as a `T` when it lies in `T`'s range; 0 and an overflow otherwise.
template <typename T> constexpr T fit(AlgorithmFailure &f, std::int64_t v) noexcept {
    if (v < static_cast<std::int64_t>(std::numeric_limits<T>::min()) ||
        v > static_cast<std::int64_t>(std::numeric_limits<T>::max())) {
        f.fail(AlgorithmError::Overflow);
        return T{};
    }
    return static_cast<T>(v);
}

// Every width up to 32 bits computes exactly in `int64_t`, where none of
// these operations can overflow, and is then held to its own range.
template <typename T> constexpr bool kNarrow = sizeof(T) <= 4;

template <typename T> constexpr bool kSigned = std::is_signed_v<T>;

}  // namespace Detail

/// The value of a call to another `may-fail` algorithm; or its failure
/// recorded in the calling body's `f`, and a `T{}` the statement around it
/// never uses — it returns the failure first (SCE_FORGE.md §3.4.1).
template <typename T> T take(AlgorithmFailure &f, const AlgorithmResult<T> &result) noexcept {
    if (!result.ok()) {
        f.fail(result.error());
        return T{};
    }
    return result.value();
}

/// The list or the byte string a call to another `may-fail` algorithm answers,
/// held in `place`, a list of the calling body with room for the most the
/// answer holds (`Bounded::hold`); or the call's failure recorded in `f`, and
/// `place` as it was (SCE_FORGE.md §4.12). The answer is copied to where it
/// stays, with no list made on the way.
template <typename P, typename T> void takeInto(AlgorithmFailure &f, P &place, const AlgorithmResult<T> &result) {
    if (result.ok()) {
        place.hold(result.value());
    } else {
        f.fail(result.error());
    }
}

/// The value a reading found, or an out-of-range failure when it found none:
/// the variant an enum's `from_underlying` found for a number, which is what
/// `<alias>.fromNumber(n)` answers (SCE_FORGE.md §4.12), and the value a lookup
/// whose miss is an error found for a key. A number outside the enum and a key
/// outside the table fail as an index outside a collection does.
template <typename T> AlgorithmResult<T> found(const std::optional<T> &value) {
    if (!value.has_value()) {
        return AlgorithmResult<T>::failure(AlgorithmError::OutOfRange);
    }
    return AlgorithmResult<T>::success(*value);
}

namespace Detail {

/// The list `value` holds, read as the list it is: a `Bounded`'s own, and any
/// other value as it is (a `std::string`, a `std::vector`, a string literal).
template <typename V> constexpr const V &plainOf(const V &value) noexcept {
    return value;
}

template <typename L, std::size_t Max, std::size_t Min>
constexpr const L &plainOf(const Bounded<L, Max, Min> &value) noexcept {
    return value.inner();
}

}  // namespace Detail

/// `value` held in `B`, a `Bounded` over a list that owns its elements
/// (`OwnedText`, `OwnedBytes`): a copy of the text, the byte string or
/// the list `value` is, when it lies within `B`'s bounds — counted in UTF-8
/// bytes for a text, which must also be well-formed UTF-8, and in bytes or
/// elements otherwise — and `B`'s default, holding none, with a capacity
/// failure recorded in `f` where it does not, which the statement around it
/// never uses (docs/adr/0086, section 7.4). The value is never cut to fit, and
/// is judged before it is copied, so one past the bound allocates nothing. What
/// every write of a machine's bounded place goes through, so a machine holds
/// the same value wherever it runs.
template <typename B, typename V> B held(AlgorithmFailure &f, const V &value) {
    auto made = B::make(Detail::plainOf(value));
    if (!made.has_value()) {
        f.fail(AlgorithmError::CapacityExceeded);
        return B{};
    }
    return std::move(*made);
}

/// The list `value`, an algorithm's or an adapter's answer, held in the
/// `OwnedList<T, Max, Storage>` of the variable it is written to, or the empty
/// list with a capacity failure recorded in `f` where it holds more than `Max`
/// elements (`held`): a list an algorithm returns is held to the bound the
/// algorithm declared, which need not be the variable's, and the machine holds
/// the same list wherever it runs. The element type is the list's own, so the
/// place's type is named by its bound and its storage alone.
template <std::size_t Max, typename Storage, typename V>
OwnedList<typename V::value_type, Max, Storage> heldList(AlgorithmFailure &f, const V &value) {
    return held<OwnedList<typename V::value_type, Max, Storage>>(f, value);
}

/// ... held in the answer itself still, to the lesser of its own bound and `Max`,
/// the bound of the place: what a machine that holds places of both storages
/// judges a list by before it stores each element where it stays (`store`), since
/// the place may grow and hold its elements in the other one, and may have room
/// for more than a statement holds.
template <std::size_t Max, typename V> auto listWithin(AlgorithmFailure &f, const V &value) {
    return heldList<(V::most < Max) ? V::most : Max, Inline>(f, value);
}

/// The append of a `may-fail` algorithm to a list or a byte string it builds
/// (SCE_FORGE.md §4.12): `value` appended where `list` holds fewer than its
/// bound, which its type states, and a capacity failure recorded in `f`, with
/// nothing appended, where it holds that many. Nothing is appended past a
/// failure already recorded: the element is computed before it is handed here,
/// so an element that failed is the failure the statement around it returns.
template <typename L, std::size_t Max, std::size_t Min>
void append(AlgorithmFailure &f, Bounded<L, Max, Min> &list, const typename Bounded<L, Max, Min>::value_type &value) {
    if (!f.failed() && !list.push(value)) {
        f.fail(AlgorithmError::CapacityExceeded);
    }
}

/// The append of every byte of `bytes`, a byte string, to a byte string a
/// `may-fail` algorithm builds: all of them, or none and a capacity failure
/// recorded in `f` where the bound has no room for all. Nothing is appended
/// past a failure already recorded, as `append` says.
template <typename L, std::size_t Max, std::size_t Min, typename R>
void appendAll(AlgorithmFailure &f, Bounded<L, Max, Min> &list, const R &bytes) {
    if (!f.failed() && !list.pushAll(bytes)) {
        f.fail(AlgorithmError::CapacityExceeded);
    }
}

/// The append of the bytes of the UTF-8 of `text` to a byte string a
/// `may-fail` algorithm builds (docs/adr/0187, D1), and to a text any
/// algorithm builds (docs/adr/0184, D3), as `appendAll` appends the bytes of a
/// byte string.
template <typename L, std::size_t Max, std::size_t Min>
void appendText(AlgorithmFailure &f, Bounded<L, Max, Min> &list, std::string_view text) {
    appendAll(f, list, text);
}

/// The append of `codePoint` to a text an algorithm builds (docs/adr/0184, D3)
/// as its UTF-8 bytes, one to four: all of them, or none and a failure recorded
/// in `f`, out-of-range for a code point that is no Unicode scalar value and
/// capacity-exceeded where the bound has no room for its bytes. A body that
/// declares no `may-fail` appends only a code point the build proved a scalar
/// value. Nothing is appended past a failure already recorded, as `append`
/// says.
template <typename L, std::size_t Max, std::size_t Min>
void appendCodePoint(AlgorithmFailure &f, Bounded<L, Max, Min> &text, std::uint32_t codePoint) {
    if (f.failed()) {
        return;
    }
    if (!is_unicode_scalar(codePoint)) {
        f.fail(AlgorithmError::OutOfRange);
        return;
    }
    if (!text.pushScalar(codePoint)) {
        f.fail(AlgorithmError::CapacityExceeded);
    }
}

/// `value`, a text, stored in `place`, a local of a `may-fail` algorithm that
/// holds a text, or one that may be absent, in itself (SCE_FORGE.md §3.4.1, "A
/// text local is held to its bound"): a copy of it made where it stays, or a
/// capacity failure recorded in `f` where it lies past the bound the place's
/// type states, which the statement's check returns before the place is read.
/// Nothing is stored past a failure already recorded, as `append` says.
template <typename P, typename V> void assign(AlgorithmFailure &f, P &place, const V &value) {
    if (!f.failed() && !SCE::Forge::Detail::holds(place, value)) {
        f.fail(AlgorithmError::CapacityExceeded);
    }
}

/// What a `may-fail` algorithm answers of `value`, a text or one that may be
/// absent, in a `B`, the `OwnedText` it answers or an optional one: the
/// failure recorded in `f` where computing the value failed, and
/// `AlgorithmResult::holding` of it otherwise.
template <typename B, typename V> AlgorithmResult<B> answered(const AlgorithmFailure &f, const V &value) {
    if (f.failed()) {
        return AlgorithmResult<B>::failure(f.error());
    }
    return AlgorithmResult<B>::holding(value);
}

template <typename T> constexpr T add(AlgorithmFailure &f, T a, T b) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if constexpr (Detail::kNarrow<T>) {
        return Detail::fit<T>(f, static_cast<std::int64_t>(a) + static_cast<std::int64_t>(b));
    } else if constexpr (Detail::kSigned<T>) {
        if ((b > 0 && a > std::numeric_limits<T>::max() - b) || (b < 0 && a < std::numeric_limits<T>::min() - b)) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a + b;
    } else {
        if (a > std::numeric_limits<T>::max() - b) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a + b;
    }
}

template <typename T> constexpr T sub(AlgorithmFailure &f, T a, T b) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if constexpr (Detail::kNarrow<T>) {
        return Detail::fit<T>(f, static_cast<std::int64_t>(a) - static_cast<std::int64_t>(b));
    } else if constexpr (Detail::kSigned<T>) {
        if ((b < 0 && a > std::numeric_limits<T>::max() + b) || (b > 0 && a < std::numeric_limits<T>::min() + b)) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a - b;
    } else {
        if (b > a) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a - b;
    }
}

template <typename T> constexpr T mul(AlgorithmFailure &f, T a, T b) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if constexpr (Detail::kNarrow<T> && !Detail::kSigned<T> && sizeof(T) == 4) {
        // (2^32 - 1)^2 passes INT64_MAX, so in `std::int64_t` this product
        // would be the overflow the helper reports, and undefined; it fits
        // `std::uint64_t`, where it is made instead.
        const std::uint64_t product = static_cast<std::uint64_t>(a) * static_cast<std::uint64_t>(b);
        if (product > std::numeric_limits<T>::max()) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return static_cast<T>(product);
    } else if constexpr (Detail::kNarrow<T>) {
        return Detail::fit<T>(f, static_cast<std::int64_t>(a) * static_cast<std::int64_t>(b));
    } else {
        if (a == 0 || b == 0) {
            return T{};
        }
        constexpr T kMax = std::numeric_limits<T>::max();
        constexpr T kMin = std::numeric_limits<T>::min();
        bool overflow = false;
        if constexpr (Detail::kSigned<T>) {
            // CERT INT32-C: each sign pairing divides the bound by an operand
            // whose quotient cannot itself overflow.
            if (a > 0) {
                overflow = b > 0 ? a > kMax / b : b < kMin / a;
            } else {
                overflow = b > 0 ? a < kMin / b : b < kMax / a;
            }
        } else {
            overflow = a > kMax / b;
        }
        if (overflow) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a * b;
    }
}

/// Truncated toward zero, as every backend divides (SCE_FORGE.md §3.4.1).
template <typename T> constexpr T div(AlgorithmFailure &f, T a, T b) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if (b == 0) {
        f.fail(AlgorithmError::DivideByZero);
        return T{};
    }
    if constexpr (Detail::kSigned<T>) {
        if (a == std::numeric_limits<T>::min() && b == -1) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
    }
    return static_cast<T>(a / b);
}

/// The sign of the dividend. A remainder whose quotient overflows has no
/// value either: `MIN % -1` fails as `MIN / -1` does, on every backend.
template <typename T> constexpr T rem(AlgorithmFailure &f, T a, T b) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if (b == 0) {
        f.fail(AlgorithmError::DivideByZero);
        return T{};
    }
    if constexpr (Detail::kSigned<T>) {
        if (a == std::numeric_limits<T>::min() && b == -1) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
    }
    return static_cast<T>(a % b);
}

template <typename T> constexpr T neg(AlgorithmFailure &f, T a) noexcept {
    static_assert(std::is_integral_v<T>, "checked arithmetic is integer arithmetic");
    if constexpr (Detail::kSigned<T>) {
        if (a == std::numeric_limits<T>::min()) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return static_cast<T>(-a);
    } else {
        if (a != 0) {
            f.fail(AlgorithmError::Overflow);
            return T{};
        }
        return a;
    }
}

/// The element of `c` at `i`, or a value-initialized element and an
/// out-of-range failure when `i` is below 0 or not below `c`'s length —
/// never a read past the end. `c` is anything `std::size` measures: a span,
/// a `std::array`, a vector, a built-in array.
template <typename C, typename I>
constexpr auto at(AlgorithmFailure &f, const C &c, I i) noexcept
    -> std::remove_cv_t<std::remove_reference_t<decltype(c[0])>> {
    static_assert(std::is_integral_v<I>, "an index is an integer");
    using T = std::remove_cv_t<std::remove_reference_t<decltype(c[0])>>;
    const auto n = static_cast<std::uint64_t>(std::size(c));
    bool inside = false;
    if constexpr (Detail::kSigned<I>) {
        inside = i >= 0 && static_cast<std::uint64_t>(i) < n;
    } else {
        inside = static_cast<std::uint64_t>(i) < n;
    }
    if (!inside) {
        f.fail(AlgorithmError::OutOfRange);
        return T{};
    }
    return c[static_cast<std::size_t>(i)];
}

/// A value of type `S` stored where a `T` is declared: the same value, or 0
/// and an overflow when `T` cannot hold it — never a wrapped one. Each
/// comparison is made in a 64-bit type of one signedness, which holds both
/// sides exactly.
template <typename T, typename S> constexpr T narrow(AlgorithmFailure &f, S v) noexcept {
    static_assert(std::is_integral_v<T> && std::is_integral_v<S>, "checked narrowing is integer narrowing");
    bool fits = false;
    if constexpr (Detail::kSigned<S> && Detail::kSigned<T>) {
        fits = static_cast<std::int64_t>(v) >= static_cast<std::int64_t>(std::numeric_limits<T>::min()) &&
               static_cast<std::int64_t>(v) <= static_cast<std::int64_t>(std::numeric_limits<T>::max());
    } else if constexpr (Detail::kSigned<S>) {
        fits = v >= 0 && static_cast<std::uint64_t>(v) <= static_cast<std::uint64_t>(std::numeric_limits<T>::max());
    } else {
        fits = static_cast<std::uint64_t>(v) <= static_cast<std::uint64_t>(std::numeric_limits<T>::max());
    }
    if (!fits) {
        f.fail(AlgorithmError::Overflow);
        return T{};
    }
    return static_cast<T>(v);
}

}  // namespace Checked

// The wrapping and saturating families (docs/adr/0063, section 1). For a type
// `T` of width W that holds [m, M], and e the exact integer result of `add`,
// `sub`, `mul` or `neg`:
//
//   wrapping    the r in [m, M] with r = e (mod 2^W): two's complement for a
//               signed `T`;
//   saturating  max(m, min(M, e)).
//
// Both have a value on every input, so neither takes a failure record, and
// neither executes an operation the language leaves undefined or
// implementation-defined on any input at C++17, the standard the interface
// compiles at (docs/adr/0059): `std::uint16_t` is promoted to `int`, where
// 65535 * 65535 overflows, and a conversion of a value a signed type cannot
// hold is implementation-defined before C++20.

namespace Detail {

/// Whether `T` is one of the eight integer types a document declares, which
/// are the types the two families are defined for.
template <typename T>
constexpr bool kFixedWidthInteger =
    std::is_same_v<T, std::int8_t> || std::is_same_v<T, std::int16_t> || std::is_same_v<T, std::int32_t> ||
    std::is_same_v<T, std::int64_t> || std::is_same_v<T, std::uint8_t> || std::is_same_v<T, std::uint16_t> ||
    std::is_same_v<T, std::uint32_t> || std::is_same_v<T, std::uint64_t>;

/// The unsigned type an operation of `T`'s width is computed in: `T`'s own
/// unsigned type, or `unsigned int` where that one would be promoted to `int`.
/// It holds every value of the width, is never promoted, and its arithmetic is
/// reduced modulo a power of two no smaller than 2^W.
template <typename T> using Ring = std::common_type_t<unsigned int, std::make_unsigned_t<T>>;

/// `a`'s two's-complement pattern, held in its ring. A conversion to an
/// unsigned type is defined modulo 2^W for every value, at every standard.
template <typename T> constexpr Ring<T> toRing(T a) noexcept {
    return static_cast<Ring<T>>(static_cast<std::make_unsigned_t<T>>(a));
}

/// The `T` whose two's-complement pattern is `r` reduced modulo 2^W. The
/// conversion to the unsigned type of the width is the reduction; for a
/// signed `T`, a pattern p above M stands for p - 2^W, which is
/// -(UMAX - p) - 1, and every step of that is in range.
template <typename T> constexpr T fromRing(Ring<T> r) noexcept {
    using U = std::make_unsigned_t<T>;
    const U bits = static_cast<U>(r);
    if constexpr (std::is_unsigned_v<T>) {
        return bits;
    } else {
        if (bits <= static_cast<U>(std::numeric_limits<T>::max())) {
            return static_cast<T>(bits);
        }
        return static_cast<T>(-static_cast<T>(static_cast<U>(std::numeric_limits<U>::max() - bits)) - 1);
    }
}

}  // namespace Detail

/// The wrapping family: an operation of `T` reduced modulo 2^W. A signed type
/// and the unsigned type of its width are one ring with two sets of
/// representatives, so each operation is made on the operands' patterns.
namespace Wrapping {

template <typename T> constexpr T add(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "wrapping arithmetic is defined for the fixed-width integer types");
    return Detail::fromRing<T>(Detail::toRing(a) + Detail::toRing(b));
}

template <typename T> constexpr T sub(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "wrapping arithmetic is defined for the fixed-width integer types");
    return Detail::fromRing<T>(Detail::toRing(a) - Detail::toRing(b));
}

template <typename T> constexpr T mul(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "wrapping arithmetic is defined for the fixed-width integer types");
    return Detail::fromRing<T>(Detail::toRing(a) * Detail::toRing(b));
}

template <typename T> constexpr T neg(T a) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "wrapping arithmetic is defined for the fixed-width integer types");
    return Detail::fromRing<T>(Detail::Ring<T>{0} - Detail::toRing(a));
}

}  // namespace Wrapping

/// The saturating family: an operation of `T` held to [m, M]. Each operation
/// tests its operands against the bounds before it runs (CERT INT32-C;
/// Hacker's Delight, section 2-13), so no width needs a wider type, and answers
/// the bound the exact result passed instead of failing. Each bound expression
/// is in range on the branch that evaluates it, a division by an operand is
/// made only where the operand is not 0, and no division is `MIN / -1`.
namespace Saturating {

template <typename T> constexpr T add(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "saturating arithmetic is defined for the fixed-width integer types");
    if constexpr (std::is_signed_v<T>) {
        constexpr T kMax = std::numeric_limits<T>::max();
        constexpr T kMin = std::numeric_limits<T>::min();
        if (b > 0 && a > kMax - b) {
            return kMax;
        }
        if (b < 0 && a < kMin - b) {
            return kMin;
        }
        return static_cast<T>(a + b);
    } else {
        // An unsigned sum wraps exactly when it comes out below an operand.
        const T sum = Wrapping::add<T>(a, b);
        if (sum < a) {
            return std::numeric_limits<T>::max();
        }
        return sum;
    }
}

template <typename T> constexpr T sub(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "saturating arithmetic is defined for the fixed-width integer types");
    if constexpr (std::is_signed_v<T>) {
        constexpr T kMax = std::numeric_limits<T>::max();
        constexpr T kMin = std::numeric_limits<T>::min();
        if (b < 0 && a > kMax + b) {
            return kMax;
        }
        if (b > 0 && a < kMin + b) {
            return kMin;
        }
        return static_cast<T>(a - b);
    } else {
        if (b > a) {
            return T{0};
        }
        return Wrapping::sub<T>(a, b);
    }
}

template <typename T> constexpr T mul(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "saturating arithmetic is defined for the fixed-width integer types");
    constexpr T kMax = std::numeric_limits<T>::max();
    if (a == 0 || b == 0) {
        return T{0};
    }
    if constexpr (std::is_signed_v<T>) {
        constexpr T kMin = std::numeric_limits<T>::min();
        bool past = false;
        if (a > 0) {
            past = b > 0 ? a > kMax / b : b < kMin / a;
        } else {
            past = b > 0 ? a < kMin / b : b < kMax / a;
        }
        // A product past a bound has the sign of the operands' product.
        if (past && (a > 0) == (b > 0)) {
            return kMax;
        }
        if (past) {
            return kMin;
        }
        return static_cast<T>(a * b);
    } else {
        if (b > kMax / a) {
            return kMax;
        }
        return Wrapping::mul<T>(a, b);
    }
}

/// A signed type's only: of an unsigned value it would be 0 for every input,
/// and the generator refuses it where it is written.
template <typename T> constexpr T neg(T a) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "saturating arithmetic is defined for the fixed-width integer types");
    static_assert(std::is_signed_v<T>, "a saturating negation is defined for a signed type only");
    if (a == std::numeric_limits<T>::min()) {
        return std::numeric_limits<T>::max();
    }
    return static_cast<T>(-a);
}

}  // namespace Saturating

/// The lattice family (SCE_FORGE.md §3.4.2): the greater and the lesser of two
/// values of `T`, which is always one of them, so it never leaves the type
/// and needs no rule. `std::max` and `std::min` at the one type the
/// generator names, so the comparison never crosses a conversion; a call
/// evaluates each operand once, and the value is returned, not a reference to
/// an operand that may be a temporary.
namespace Lattice {

template <typename T> constexpr T max(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "max is defined here for the fixed-width integer types");
    return std::max<T>(a, b);
}

template <typename T> constexpr T min(T a, T b) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "min is defined here for the fixed-width integer types");
    return std::min<T>(a, b);
}

}  // namespace Lattice

// A shift (SCE_FORGE.md §3.4.1, "The width of a shift"): for a type `T` of
// width W and a count n at least 0, the exact result reduced to W, which has a
// value on every such count:
//
//   shl   a * 2^n reduced to W, so 0 from n = W;
//   shr   the floor of a / 2^n, so 0 from n = W, or -1 for a negative a;
//   ushr  the floor of u / 2^n, u the W-bit unsigned pattern of a.
//
// The language's own operators leave a count at or past the width undefined and
// a left shift of a negative value undefined at C++17, so none is reached by
// them: the count is tested against the width first, a left shift is made on
// the operand's pattern in its ring, and a negative value is shifted right as
// the complement of a non-negative one, -1 - ((-1 - a) >> n), whose every step
// is in range. The count is taken at its own type, whatever its width.

namespace Detail {

/// The number of places a count `n` shifts: `n` itself, and, for a count below
/// 0, which only a caller that rules it out hands the total shift, the most a
/// `std::uint64_t` holds, past every width.
template <typename C> constexpr std::uint64_t places(C n) noexcept {
    static_assert(std::is_integral_v<C>, "a shift count is an integer");
    if constexpr (std::is_signed_v<C>) {
        if (n < 0) {
            return std::numeric_limits<std::uint64_t>::max();
        }
    }
    return static_cast<std::uint64_t>(n);
}

/// The width of `T` in bits.
template <typename T> constexpr std::uint64_t kBits = std::numeric_limits<std::make_unsigned_t<T>>::digits;

}  // namespace Detail

namespace Wrapping {

template <typename T, typename C> constexpr T shl(T a, C n) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "a shift is defined for the fixed-width integer types");
    const std::uint64_t places = Detail::places(n);
    if (places >= Detail::kBits<T>) {
        return T{0};
    }
    return Detail::fromRing<T>(static_cast<Detail::Ring<T>>(Detail::toRing(a) << places));
}

template <typename T, typename C> constexpr T shr(T a, C n) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "a shift is defined for the fixed-width integer types");
    const std::uint64_t given = Detail::places(n);
    if constexpr (std::is_unsigned_v<T>) {
        if (given >= Detail::kBits<T>) {
            return T{0};
        }
        return static_cast<T>(a >> given);
    } else {
        const std::uint64_t places = given >= Detail::kBits<T> ? Detail::kBits<T> - 1 : given;
        if (a >= 0) {
            return static_cast<T>(a >> places);
        }
        return static_cast<T>(-1 - ((-1 - a) >> places));
    }
}

template <typename T, typename C> constexpr T ushr(T a, C n) noexcept {
    static_assert(Detail::kFixedWidthInteger<T>, "a shift is defined for the fixed-width integer types");
    const std::uint64_t places = Detail::places(n);
    if (places >= Detail::kBits<T>) {
        return T{0};
    }
    return Detail::fromRing<T>(static_cast<Detail::Ring<T>>(Detail::toRing(a) >> places));
}

}  // namespace Wrapping

namespace Checked {
namespace Detail {

/// Whether `n` is below 0, where a shift has no exact result; an out-of-range
/// failure recorded in `f` when it is.
template <typename C> constexpr bool belowZero(AlgorithmFailure &f, C n) noexcept {
    static_assert(std::is_integral_v<C>, "a shift count is an integer");
    if constexpr (std::is_signed_v<C>) {
        if (n < 0) {
            f.fail(AlgorithmError::OutOfRange);
            return true;
        }
    }
    return false;
}

}  // namespace Detail

/// The checked shifts of a `may-fail` body: a count below 0 recorded as out of
/// range and 0 yielded, and every other count the total shift.
template <typename T, typename C> constexpr T shl(AlgorithmFailure &f, T a, C n) noexcept {
    return Detail::belowZero(f, n) ? T{} : Wrapping::shl<T>(a, n);
}

template <typename T, typename C> constexpr T shr(AlgorithmFailure &f, T a, C n) noexcept {
    return Detail::belowZero(f, n) ? T{} : Wrapping::shr<T>(a, n);
}

template <typename T, typename C> constexpr T ushr(AlgorithmFailure &f, T a, C n) noexcept {
    return Detail::belowZero(f, n) ? T{} : Wrapping::ushr<T>(a, n);
}

}  // namespace Checked

/// What a machine and an algorithm write where the build proved it cannot fail
/// (docs/adr/0133): no failure is recorded, so the statement around it has none
/// to receive.
namespace Proven {

/// `value` held in `B`, a `Bounded` over a list that owns its elements
/// (`OwnedText`), where the build proved that its text is no longer than
/// `B` holds: a copy of it, as `Checked::held` copies one that fits. A machine's
/// texts are well-formed UTF-8 of the bounds their types declare, so the copy
/// is whole; a value that breaks the proof stops the program rather than be
/// cut or emptied, as a broken proof does in every runtime that prints one.
template <typename B, typename V> B held(const V &value) {
    auto made = B::make(Checked::Detail::plainOf(value));
    if (!made.has_value()) {
        std::abort();
    }
    return std::move(*made);
}

/// The append of an algorithm that declares no `may-fail` to a list or a byte
/// string it builds (SCE_FORGE.md §4.12): every one is proven to find room, or
/// the algorithm is refused, so one that finds none is a broken proof and stops
/// the program.
template <typename L, std::size_t Max, std::size_t Min>
void append(Bounded<L, Max, Min> &list, const typename Bounded<L, Max, Min>::value_type &value) {
    if (!list.push(value)) {
        std::abort();
    }
}

/// The append of every byte of `bytes`, a byte string, that is proven to find
/// room, as `append` is.
template <typename L, std::size_t Max, std::size_t Min, typename R>
void appendAll(Bounded<L, Max, Min> &list, const R &bytes) {
    if (!list.pushAll(bytes)) {
        std::abort();
    }
}

/// The append of the bytes of the UTF-8 of `text` (docs/adr/0187, D1) that is
/// proven to find room, as `append` is.
template <typename L, std::size_t Max, std::size_t Min>
void appendText(Bounded<L, Max, Min> &list, std::string_view text) {
    appendAll(list, text);
}

/// `value`, a text the build proved within the bound of `place`, stored there
/// as `Checked::assign` stores one; one that is not within it stops the program,
/// as `held` says.
template <typename P, typename V> void assign(P &place, const V &value) {
    if (!Detail::holds(place, value)) {
        std::abort();
    }
}

/// `value`, a text that may be absent and that the build proved within the bound
/// of the text `R`, an optional one, holds, as an `R`: what an algorithm
/// answers one through (SCE_FORGE.md §3.4.1).
template <typename R, typename V> R answered(const V &value) {
    R answer{};
    assign(answer, value);
    return answer;
}

}  // namespace Proven
}  // namespace SCE::Forge

#endif  // SCE_CPP_SCE_FORGE_ALGORITHM_H
