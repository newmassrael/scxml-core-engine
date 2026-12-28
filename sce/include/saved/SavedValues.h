// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::Saved — how each `sce:type` is written into a saved state and read back: only if it
// is one, since a value of another kind, or one its width cannot hold, is refused rather
// than converted. The functions a generated machine's `save` and `restore` call, one per
// type, named as the type is.
//
// A value is written as the JSON value model holds it (a JsonNumber, a string, a bool, an
// array, an object, null) and read back from it, a refusal naming what holds a value that
// is not the type's.
//
// Cross-language siblings: backends/go/runtime/saved_values.go,
// backends/python/runtime/sce_runtime/saved_values.py, com.sce.runtime.SavedValues (Kotlin)
// and the `SavedValue` trait of sce_rust_runtime::saved_state (Rust).

#ifndef SCE_CPP_SAVED_SAVED_VALUES_H
#define SCE_CPP_SAVED_SAVED_VALUES_H

#include "common/IRegexp.h"
#include "common/JsonText.h"
#include "common/Latin1Bytes.h"
#include "saved/SavedJson.h"
#include "saved/SavedState.h"
#include "sce/forge/bounded.h"
#include "sce/forge/span.h"

#include <charconv>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace SCE::Saved {

namespace detail {

/// The refusal of `value`, saved for `what`, which is not `kind` (`a number`, `a text`, ...).
/// A null is named apart: it is an absent value (docs/adr/0055), which only a place the
/// restoring build declares optional reads, so a state saved after a widening is refused at
/// its first null by a build from before it.
[[noreturn]] inline void notA(const JsonValue &value, const std::string &what, const std::string &kind) {
    if (value.isNull()) {
        refuse("'" + what + "' is absent (null), and its type is not optional");
    }
    refuse("'" + what + "' is not " + kind);
}

inline const std::string &savedNumber(const JsonValue &value, const std::string &what) {
    if (!value.isNumber()) {
        notA(value, what, "a number");
    }
    return value.asNumber().text;
}

/// Whether `text` is an optional minus and then digits, nothing else.
inline bool isSignedDigits(const std::string &text) {
    std::size_t at = (!text.empty() && text[0] == '-') ? 1 : 0;
    if (at >= text.size()) {
        return false;
    }
    for (; at < text.size(); ++at) {
        if (text[at] < '0' || text[at] > '9') {
            return false;
        }
    }
    return true;
}

/// `text` as a signed 64-bit whole number, when it is one.
inline std::optional<std::int64_t> parseInt64(const std::string &text) {
    if (!isSignedDigits(text)) {
        return std::nullopt;
    }
    std::int64_t value = 0;
    const auto result = std::from_chars(text.data(), text.data() + text.size(), value);
    if (result.ec != std::errc() || result.ptr != text.data() + text.size()) {
        return std::nullopt;
    }
    return value;
}

/// `text` as an unsigned 64-bit whole number, when it is nothing but digits that fit.
inline std::optional<std::uint64_t> parseUint64(const std::string &text) {
    if (text.empty()) {
        return std::nullopt;
    }
    for (const char c : text) {
        if (c < '0' || c > '9') {
            return std::nullopt;
        }
    }
    std::uint64_t value = 0;
    const auto result = std::from_chars(text.data(), text.data() + text.size(), value);
    if (result.ec != std::errc() || result.ptr != text.data() + text.size()) {
        return std::nullopt;
    }
    return value;
}

/// A number of at least `least` and at most `most`, written as a whole.
inline std::int64_t savedWhole(const JsonValue &value, const std::string &what, std::int64_t least, std::int64_t most) {
    const std::string &text = savedNumber(value, what);
    const auto n = parseInt64(text);
    if (!n.has_value() || *n < least || *n > most) {
        refuse("'" + what + "' (" + text + ") is not a whole number its type can hold");
    }
    return *n;
}

inline const std::string &savedWideText(const JsonValue &value, const std::string &what) {
    if (!value.isString()) {
        notA(value, what, "a 64-bit whole number written as a text");
    }
    return value.asString();
}

inline double savedReal(const JsonValue &value, const std::string &what) {
    if (value.isString()) {
        const std::string &text = value.asString();
        if (text == "NaN") {
            return std::numeric_limits<double>::quiet_NaN();
        }
        if (text == "Infinity") {
            return std::numeric_limits<double>::infinity();
        }
        if (text == "-Infinity") {
            return -std::numeric_limits<double>::infinity();
        }
    }
    const std::string &text = savedNumber(value, what);
    // A number past the range of a 64-bit real reads as the infinity it rounds to, as every
    // other backend reads it; only a text that is no number is refused.
    char *end = nullptr;
    const double real = std::strtod(text.c_str(), &end);
    if (text.empty() || end != text.c_str() + text.size()) {
        refuse("'" + what + "' (" + text + ") is not a number");
    }
    return real;
}

}  // namespace detail

// ── Write: a value's saved form ──────────────────────────────────────────────

inline JsonValue savedWriteUint8(std::uint8_t value) {
    return JsonNumber{std::to_string(value)};
}

inline JsonValue savedWriteUint16(std::uint16_t value) {
    return JsonNumber{std::to_string(value)};
}

inline JsonValue savedWriteUint32(std::uint32_t value) {
    return JsonNumber{std::to_string(value)};
}

inline JsonValue savedWriteInt8(std::int8_t value) {
    return JsonNumber{std::to_string(static_cast<int>(value))};
}

inline JsonValue savedWriteInt16(std::int16_t value) {
    return JsonNumber{std::to_string(value)};
}

inline JsonValue savedWriteInt32(std::int32_t value) {
    return JsonNumber{std::to_string(value)};
}

/// A 64-bit integer is written as a text: a reader that holds JSON numbers as doubles would
/// lose its low bits, and a saved state outlives the backend that wrote it.
inline JsonValue savedWriteUint64(std::uint64_t value) {
    return JsonValue(std::to_string(value));
}

inline JsonValue savedWriteInt64(std::int64_t value) {
    return JsonValue(std::to_string(value));
}

/// A real's saved form: the one number text every engine writes (ARCHITECTURE.md, "JSON
/// Number Text"), and, for a value that is not finite, which JSON has no spelling for, the
/// text every backend reads it back from.
inline JsonValue savedWriteFloat64(double value) {
    if (std::isnan(value)) {
        return JsonValue("NaN");
    }
    if (std::isinf(value)) {
        return JsonValue(value > 0 ? "Infinity" : "-Infinity");
    }
    return JsonNumber{JsonText::numberText(value)};
}

/// A 32-bit real's saved form: that of the 64-bit real it widens to, which is exact, so the
/// number a reader that holds JSON numbers as doubles finds is the number the machine holds.
inline JsonValue savedWriteFloat32(float value) {
    return savedWriteFloat64(static_cast<double>(value));
}

inline JsonValue savedWriteBool(bool value) {
    return JsonValue(value);
}

inline JsonValue savedWriteString(std::string_view value) {
    return JsonValue(std::string(value));
}

/// A byte string's byte-exact Latin-1 text, each byte the character of that code point
/// (docs/adr/0005, decision 2): the spelling it takes on the wire, so one value is one text
/// on every backend, and a JSON reader that has no byte string reads it as a string. The
/// text is UTF-8, as every string is, so a byte past 0x7F is its two-byte form.
inline JsonValue savedWriteBytes(::SCE::Forge::Span<const std::uint8_t> value) {
    return JsonValue(Latin1Bytes::textOf(value));
}

/// A list, each element by `write`: a `std::vector`, or the list a machine holds to its bound
/// in its type (`OwnedList`, docs/adr/0086, section 7.4), the array its elements are either way.
template <typename List, typename Write> JsonValue savedWriteList(const List &value, Write write) {
    JsonArray items;
    items.reserve(value.size());
    for (const auto &item : value) {
        items.push_back(write(item));
    }
    return JsonValue(std::move(items));
}

/// A value that may be absent (docs/adr/0055, section 4): null where it is absent, and what
/// `write` makes of the value where it is present.
template <typename T, typename Write> JsonValue savedWriteOptional(const std::optional<T> &value, Write write) {
    if (!value.has_value()) {
        return JsonValue();
    }
    return write(*value);
}

/// The writer of a value that may be absent, a present one written by `write`
/// (`savedWriteOptional`): what the writer of the value that holds one is handed.
template <typename Write> auto savedOptionalWriter(Write write) {
    return [write](const auto &value) -> JsonValue { return savedWriteOptional(value, write); };
}

/// The writer of a list, each element written by `write` (`savedWriteList`).
template <typename Write> auto savedListWriter(Write write) {
    return [write](const auto &value) -> JsonValue { return savedWriteList(value, write); };
}

// ── Read: a value back from its saved form ───────────────────────────────────

inline std::uint8_t savedReadUint8(const JsonValue &value, const std::string &what) {
    return static_cast<std::uint8_t>(detail::savedWhole(value, what, 0, 0xFF));
}

inline std::uint16_t savedReadUint16(const JsonValue &value, const std::string &what) {
    return static_cast<std::uint16_t>(detail::savedWhole(value, what, 0, 0xFFFF));
}

inline std::uint32_t savedReadUint32(const JsonValue &value, const std::string &what) {
    return static_cast<std::uint32_t>(detail::savedWhole(value, what, 0, 0xFFFFFFFFLL));
}

inline std::int8_t savedReadInt8(const JsonValue &value, const std::string &what) {
    return static_cast<std::int8_t>(detail::savedWhole(value, what, -128, 127));
}

inline std::int16_t savedReadInt16(const JsonValue &value, const std::string &what) {
    return static_cast<std::int16_t>(detail::savedWhole(value, what, -32768, 32767));
}

inline std::int32_t savedReadInt32(const JsonValue &value, const std::string &what) {
    return static_cast<std::int32_t>(detail::savedWhole(value, what, INT32_MIN, INT32_MAX));
}

inline std::uint64_t savedReadUint64(const JsonValue &value, const std::string &what) {
    const std::string &text = detail::savedWideText(value, what);
    const auto n = detail::parseUint64(text);
    if (!n.has_value()) {
        detail::refuse("'" + what + "' (" + text + ") is not a whole number its type can hold");
    }
    return *n;
}

inline std::int64_t savedReadInt64(const JsonValue &value, const std::string &what) {
    const std::string &text = detail::savedWideText(value, what);
    const auto n = detail::parseInt64(text);
    if (!n.has_value()) {
        detail::refuse("'" + what + "' (" + text + ") is not a whole number its type can hold");
    }
    return *n;
}

inline float savedReadFloat32(const JsonValue &value, const std::string &what) {
    return static_cast<float>(detail::savedReal(value, what));
}

inline double savedReadFloat64(const JsonValue &value, const std::string &what) {
    return detail::savedReal(value, what);
}

inline bool savedReadBool(const JsonValue &value, const std::string &what) {
    if (!value.isBool()) {
        detail::notA(value, what, "a truth value");
    }
    return value.asBool();
}

inline std::string savedReadString(const JsonValue &value, const std::string &what) {
    if (!value.isString()) {
        detail::notA(value, what, "a text");
    }
    return value.asString();
}

/// A text read back only if it holds no more than the `capacity` UTF-8 bytes the machine
/// bounds it by: a machine never holds more, and a restored one must not be the first to.
inline std::string savedReadBoundedString(const JsonValue &value, const std::string &what, std::size_t capacity) {
    std::string text = savedReadString(value, what);
    if (text.size() > capacity) {
        detail::refuse("'" + what + "' holds " + std::to_string(text.size()) + " UTF-8 bytes, past the " +
                       std::to_string(capacity) + " it is bounded by");
    }
    return text;
}

/// A byte string read back from its Latin-1 text (savedWriteBytes), only if it holds no more
/// than the `capacity` bytes the machine bounds it by. A character past U+00FF is no byte,
/// and is refused rather than cut.
inline std::vector<std::uint8_t> savedReadBytes(const JsonValue &value, const std::string &what, std::size_t capacity) {
    const std::string text = savedReadString(value, what);
    std::vector<std::uint8_t> bytes;
    bytes.reserve(text.size());
    std::size_t at = 0;
    while (at < text.size()) {
        const std::uint32_t point = SessionId::detail::nextCodePoint(text, at);
        if (point > 0xFF) {
            char hex[16];
            std::snprintf(hex, sizeof hex, "%04X", static_cast<unsigned>(point));
            detail::refuse("'" + what + "' holds U+" + hex + ", which is past U+00FF and so no byte");
        }
        bytes.push_back(static_cast<std::uint8_t>(point));
    }
    if (bytes.size() > capacity) {
        detail::refuse("'" + what + "' holds " + std::to_string(bytes.size()) + " bytes, past the " +
                       std::to_string(capacity) + " it is bounded by");
    }
    return bytes;
}

/// The reader of a byte string held to `capacity` bytes, for a place whose type holds no
/// bound: a function value that answers the bytes.
inline auto savedBoundedBytes(std::size_t capacity) {
    return
        [capacity](const JsonValue &value, const std::string &what) { return savedReadBytes(value, what, capacity); };
}

/// A regular expression read back (docs/adr/0149, D3): a text held to `capacity` UTF-8 bytes,
/// as savedReadBoundedString reads one, that is an I-Regexp whose automaton has at most
/// `states` states. A machine never holds another, and a restored one must not be the first to.
inline std::string savedReadRegexp(const JsonValue &value, const std::string &what, std::size_t capacity,
                                   std::uint64_t states) {
    std::string text = savedReadBoundedString(value, what, capacity);
    const std::string why = ::SCE::Common::IRegexp::why(::SCE::Common::IRegexp::check(text), states);
    if (!why.empty()) {
        detail::refuse("'" + what + "' " + why);
    }
    return text;
}

// ── Read into a place: a value back into where it stands ─────────────────────
//
// A machine holds a text, a byte string and a list in a type that holds its bound and the
// storage its elements lie in (docs/adr/0086, sections 7.4 and 16.12), and a value made of
// them is as large as its bounds. So each is read back into the place that holds it, whose
// type says what it is held to, and nothing as large stands anywhere else while it is read. A
// place holds the value saved only where no refusal is thrown.
//
// A reader is a function value of the saved value and of what holds it, as a refusal names it.
// One of a scalar or an enum answers what it read (`savedReadUint8`, an enum's `FromSaved`);
// one of every other type is handed the place as well, and writes it (a record's and a union's
// `FromSaved`, and those the functions below answer). `savedReadInto` runs either.

/// `value`, saved for `what`, read by `read` into `out`.
template <typename T, typename Read>
void savedReadInto(const JsonValue &value, const std::string &what, T &out, const Read &read) {
    if constexpr (std::is_invocable_v<const Read &, const JsonValue &, const std::string &, T &>) {
        read(value, what, out);
    } else {
        out = read(value, what);
    }
}

namespace detail {

/// `list`, read within the bound of `out`'s type, held in `out`. What the place can still
/// refuse is a text that is not well-formed UTF-8, which no text its type holds is.
template <typename Read, typename L, std::size_t Max, std::size_t Min>
void savedHold(const std::string &what, Read list, ::SCE::Forge::Bounded<L, Max, Min> &out) {
    if (!out.assign(std::move(list))) {
        refuse("'" + what + "' is not well-formed UTF-8");
    }
}

}  // namespace detail

/// The reader of a text into the place that holds it to its bound: refused past that bound in
/// UTF-8 bytes (`savedReadBoundedString`), and where it is not well-formed UTF-8.
inline auto savedOwnedText() {
    return [](const JsonValue &value, const std::string &what, auto &out) -> void {
        detail::savedHold(what, savedReadBoundedString(value, what, std::decay_t<decltype(out)>::most), out);
    };
}

/// The reader of a regular expression into the place that holds it to its bound: refused unless
/// it is one of at most `states` states (`savedReadRegexp`).
inline auto savedOwnedRegexp(std::uint64_t states) {
    return [states](const JsonValue &value, const std::string &what, auto &out) -> void {
        detail::savedHold(what, savedReadRegexp(value, what, std::decay_t<decltype(out)>::most, states), out);
    };
}

/// The reader of a byte string into the place that holds it to its bound, refused past it
/// (`savedReadBytes`).
inline auto savedOwnedBytes() {
    return [](const JsonValue &value, const std::string &what, auto &out) -> void {
        detail::savedHold(what, savedReadBytes(value, what, std::decay_t<decltype(out)>::most), out);
    };
}

/// The reader of a list whose type states a lower count (docs/adr/0086, section 15) into the
/// place that holds it to its bound, each element by `element` where it stands in the list. The
/// list is refused unless it holds at least `least` elements, a count no type holds, and at most
/// the bound of its place: a machine never holds more or fewer, and a restored one must not be
/// the first to. Both counts are held before any element is read.
template <typename Element> auto savedOwnedListWithin(std::size_t least, Element element) {
    return [least, element](const JsonValue &value, const std::string &what, auto &out) -> void {
        constexpr std::size_t most = std::decay_t<decltype(out)>::most;
        if (!value.isArray()) {
            detail::notA(value, what, "an array");
        }
        const JsonArray &items = value.asArray();
        const auto refuseCount = [&] {
            detail::refuse("'" + what + "' holds " + std::to_string(items.size()) + " elements, past the " +
                           std::to_string(most) + " it is bounded by");
        };
        if (items.size() < least) {
            detail::refuse("'" + what + "' holds " + std::to_string(items.size()) + " elements, fewer than the " +
                           std::to_string(least) + " its type declares");
        }
        if (items.size() > most) {
            refuseCount();
        }
        out.clear();
        for (std::size_t at = 0; at < items.size(); ++at) {
            const std::string place = what + "[" + std::to_string(at) + "]";
            if (!out.pushWritten([&](auto &into) { savedReadInto(items[at], place, into, element); })) {
                refuseCount();
            }
        }
    };
}

/// The reader of a list into the place that holds it to its bound, of a type that states no
/// lower count.
template <typename Element> auto savedOwnedList(Element element) {
    return savedOwnedListWithin(0, element);
}

/// The reader of a value that may be absent (docs/adr/0055, section 4) into its place: absent
/// where the saved state holds null, and otherwise the value `present` reads, where it stands.
/// Only a place the machine declares optional reads through this, so a null saved where the
/// machine holds a value of `T` is refused by the reader of `T`, naming what holds it.
template <typename Present> auto savedOptional(Present present) {
    return [present](const JsonValue &value, const std::string &what, auto &out) -> void {
        if (value.isNull()) {
            out.reset();
        } else {
            savedReadInto(value, what, out.emplace(), present);
        }
    };
}

/// An enum value read back from the name its document declares for the variant: refused
/// unless it is a text and one of `variants`, by that name. `alias` is the enum, as the
/// document imports it, which a refusal names.
template <typename T>
T savedReadVariant(const JsonValue &value, const std::string &what, const std::string &alias,
                   const std::map<std::string, T> &variants) {
    const std::string declared = savedReadString(value, what);
    const auto found = variants.find(declared);
    if (found == variants.end()) {
        detail::refuse("'" + what + "' (" + declared + ") is not a variant of " + alias);
    }
    return found->second;
}

/// A union (docs/adr/0092, section 6.1 item 7): one object, the tag under the key `tag` as
/// the declared name `variant`, before the members of `record`, the record of the case as it
/// writes itself, or none for an empty case. What a generated union writes each case with.
inline JsonValue savedWriteUnion(const std::string &tag, const std::string &variant,
                                 const std::optional<JsonValue> &record) {
    JsonObject saved;
    saved.set(tag, JsonValue(variant));
    if (record.has_value() && record->isObject()) {
        const JsonObject &members = record->asObject();
        for (std::size_t at = 0; at < members.size(); ++at) {
            saved.set(members.keys()[at], members.valueAt(at));
        }
    }
    return JsonValue(std::move(saved));
}

/// The field `name` of a saved record value: what a generated record reads each field with.
inline const JsonValue &savedField(const JsonValue &value, const std::string &record, const std::string &name) {
    if (!value.isObject()) {
        detail::refuse("'" + record + "' is not an object");
    }
    const JsonValue *field = value.asObject().get(name);
    if (field == nullptr) {
        detail::refuse("'" + record + "' has no field '" + name + "'");
    }
    return *field;
}

/// `value`, saved for `what`, read as a value of `T` that is held apart from the stack: what
/// a restore reads each variable into before it judges the whole of the state, so a value as
/// large as its bounds never stands on the stack of the call that restores it.
template <typename T, typename Read>
std::unique_ptr<const T> savedReadHeld(const JsonValue &value, const std::string &what, const Read &read) {
    auto held = std::make_unique<T>();
    savedReadInto(value, what, *held, read);
    return held;
}

/// Refuse `value`, saved for `what`, unless it is a value of `T`, and keep nothing of it.
template <typename T, typename Read>
void savedJudge(const JsonValue &value, const std::string &what, const Read &read) {
    const auto judged = std::make_unique<T>();
    savedReadInto(value, what, *judged, read);
}

/// The field `name` of the record `value` saved for `what`, read by `read` into `out`, where
/// it stands in the record read: how a generated record reads each field.
template <typename T, typename Read>
void savedReadField(const JsonValue &value, const std::string &what, const std::string &name, T &out,
                    const Read &read) {
    savedReadInto(savedField(value, what, name), what + "." + name, out, read);
}

/// The declared name of the case a saved union value is in: the text under its tag's key
/// `tag`, read before any field of the case, since the tag says which fields follow
/// (docs/adr/0092, section 4). A value that is no object, that has no tag, or whose tag is not
/// a text is refused naming `what`; a name the union has no case for is the generated
/// reader's to refuse.
inline std::string savedReadUnionTag(const JsonValue &value, const std::string &what, const std::string &tag) {
    return savedReadString(savedField(value, what, tag), what + "." + tag);
}

}  // namespace SCE::Saved

#endif  // SCE_CPP_SAVED_SAVED_VALUES_H
