// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::Saved::JsonValue — the reader and writer a saved state's JSON text goes through.
//
// A saved state is one JSON document, the same on every backend, and what one backend
// saved another reads (docs/adr/0045). That asks two things of the reader that a
// general JSON library does not give: a number keeps the spelling it was written in, so
// a 64-bit value never passes through a double, and an object that names a member twice
// is refused, since a reader that takes the first and one that takes the last would read
// two values from one text. A value is null, a bool, a string, a number (its text), an
// array, or an object whose members stay in the order they were written.
//
// A text is read to a stated depth (JsonText::MAX_DEPTH), judged as each container opens,
// so no caller has to scan a text before it hands it over: the reader descends by recursion,
// and so do the copying, the writing and the destruction of the value it answers, and none
// of them goes deeper than the reader went (docs/adr/0087, "Amendment (2026-12-25)").
//
// The same value model is written in the JSON Canonicalization Scheme (RFC 8785) by
// writeCanonical, which the test profile's runtime writes its test log with
// (docs/SCE_TEST_PROFILE.md §12.5, sce/include/test/TestLog.h).
//
// Header-only and dependency-free, as JsonText.h is, because generated machines compile
// without nlohmann. Cross-language siblings: backends/go/runtime/saved_json.go,
// backends/python/runtime/sce_runtime/saved_json.py, com.sce.runtime.Json (Kotlin) and
// sce_rust_runtime::json (Rust).

#ifndef SCE_CPP_SAVED_SAVED_JSON_H
#define SCE_CPP_SAVED_SAVED_JSON_H

#include "common/JsonText.h"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

namespace SCE::Saved {

/// Why a text is not one JSON value, in the words every backend uses.
class JsonError : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

/// A number kept in the spelling it was written in, so no width is lost.
struct JsonNumber {
    std::string text;

    bool operator==(const JsonNumber &other) const {
        return text == other.text;
    }
};

class JsonValue;
using JsonArray = std::vector<JsonValue>;

/// An object whose members stay in the order they were written, and none of whose names
/// repeats.
class JsonObject {
public:
    JsonObject() = default;

    [[nodiscard]] bool has(std::string_view key) const;
    /// The member `key`, or nullptr.
    [[nodiscard]] const JsonValue *get(std::string_view key) const;
    /// Sets `key`, replacing a member of that name in place and otherwise appending.
    void set(std::string key, JsonValue value);

    [[nodiscard]] const std::vector<std::string> &keys() const {
        return keys_;
    }

    [[nodiscard]] std::size_t size() const {
        return keys_.size();
    }

    [[nodiscard]] const JsonValue &valueAt(std::size_t index) const;

private:
    std::vector<std::string> keys_;
    std::vector<JsonValue> values_;
};

class JsonValue {
public:
    using Null = std::monostate;
    using Storage = std::variant<Null, bool, std::string, JsonNumber, JsonArray, JsonObject>;

    JsonValue() = default;

    JsonValue(std::nullptr_t) {}

    JsonValue(bool value) : storage_(value) {}

    JsonValue(const char *text) : storage_(std::string(text)) {}

    JsonValue(std::string text) : storage_(std::move(text)) {}

    JsonValue(JsonNumber number) : storage_(std::move(number)) {}

    JsonValue(JsonArray array) : storage_(std::move(array)) {}

    JsonValue(JsonObject object) : storage_(std::move(object)) {}

    [[nodiscard]] bool isNull() const {
        return std::holds_alternative<Null>(storage_);
    }

    [[nodiscard]] bool isBool() const {
        return std::holds_alternative<bool>(storage_);
    }

    [[nodiscard]] bool isString() const {
        return std::holds_alternative<std::string>(storage_);
    }

    [[nodiscard]] bool isNumber() const {
        return std::holds_alternative<JsonNumber>(storage_);
    }

    [[nodiscard]] bool isArray() const {
        return std::holds_alternative<JsonArray>(storage_);
    }

    [[nodiscard]] bool isObject() const {
        return std::holds_alternative<JsonObject>(storage_);
    }

    [[nodiscard]] bool asBool() const {
        return std::get<bool>(storage_);
    }

    [[nodiscard]] const std::string &asString() const {
        return std::get<std::string>(storage_);
    }

    [[nodiscard]] const JsonNumber &asNumber() const {
        return std::get<JsonNumber>(storage_);
    }

    [[nodiscard]] const JsonArray &asArray() const {
        return std::get<JsonArray>(storage_);
    }

    [[nodiscard]] const JsonObject &asObject() const {
        return std::get<JsonObject>(storage_);
    }

    [[nodiscard]] JsonObject &asObject() {
        return std::get<JsonObject>(storage_);
    }

    [[nodiscard]] JsonArray &asArray() {
        return std::get<JsonArray>(storage_);
    }

    [[nodiscard]] const Storage &storage() const {
        return storage_;
    }

private:
    Storage storage_;
};

inline bool JsonObject::has(std::string_view key) const {
    return get(key) != nullptr;
}

inline const JsonValue &JsonObject::valueAt(std::size_t index) const {
    return values_[index];
}

inline const JsonValue *JsonObject::get(std::string_view key) const {
    for (std::size_t at = 0; at < keys_.size(); ++at) {
        if (keys_[at] == key) {
            return &values_[at];
        }
    }
    return nullptr;
}

inline void JsonObject::set(std::string key, JsonValue value) {
    for (std::size_t at = 0; at < keys_.size(); ++at) {
        if (keys_[at] == key) {
            values_[at] = std::move(value);
            return;
        }
    }
    keys_.push_back(std::move(key));
    values_.push_back(std::move(value));
}

namespace detail {

inline JsonError malformed(const std::string &what) {
    return JsonError("not JSON (" + what + ")");
}

class Reader {
public:
    /// A reader of @p text that stands in at most @p bound containers at once.
    Reader(std::string_view text, std::size_t bound) : text_(text), bound_(bound) {}

    [[nodiscard]] bool atEnd() const {
        return at_ >= text_.size();
    }

    void skipWhitespace() {
        while (at_ < text_.size() &&
               (text_[at_] == ' ' || text_[at_] == '\t' || text_[at_] == '\n' || text_[at_] == '\r')) {
            ++at_;
        }
    }

    JsonValue readValue() {
        skipWhitespace();
        if (atEnd()) {
            throw malformed("it ends where a value was expected");
        }
        const char c = text_[at_];
        if (c == '{' || c == '[') {
            // Refused where the container would stand in more than `bound_` others, before
            // anything of it is read.
            if (level_ >= bound_) {
                throw JsonError("nested deeper than the " + std::to_string(bound_) + " levels a JSON text is read to");
            }
            ++level_;
            JsonValue container = c == '{' ? readObject() : readArray();
            --level_;
            return container;
        }
        if (c == '"') {
            return JsonValue(readString());
        }
        if (c == 't') {
            readKeyword("true");
            return JsonValue(true);
        }
        if (c == 'f') {
            readKeyword("false");
            return JsonValue(false);
        }
        if (c == 'n') {
            readKeyword("null");
            return JsonValue();
        }
        if (c == '-' || (c >= '0' && c <= '9')) {
            return readNumber();
        }
        throw malformed(std::string("unexpected '") + c + "'");
    }

private:
    JsonValue readObject() {
        ++at_;  // '{'
        JsonObject out;
        skipWhitespace();
        if (!atEnd() && text_[at_] == '}') {
            ++at_;
            return JsonValue(std::move(out));
        }
        while (true) {
            skipWhitespace();
            if (atEnd() || text_[at_] != '"') {
                throw malformed("a field name was expected");
            }
            std::string key = readString();
            // An object whose names repeat has no single meaning: a reader that takes the
            // first and one that takes the last would read two values from one text, so it
            // is refused as the other backends refuse it.
            if (out.has(key)) {
                throw malformed("the field \"" + key + "\" appears twice");
            }
            skipWhitespace();
            if (atEnd() || text_[at_] != ':') {
                throw malformed("a ':' was expected");
            }
            ++at_;
            JsonValue value = readValue();
            out.set(std::move(key), std::move(value));
            skipWhitespace();
            if (atEnd()) {
                throw malformed("it ends unclosed");
            }
            const char c = text_[at_];
            if (c == ',') {
                ++at_;
            } else if (c == '}') {
                ++at_;
                return JsonValue(std::move(out));
            } else {
                throw malformed("a ',' or '}' was expected");
            }
        }
    }

    JsonValue readArray() {
        ++at_;  // '['
        JsonArray out;
        skipWhitespace();
        if (!atEnd() && text_[at_] == ']') {
            ++at_;
            return JsonValue(std::move(out));
        }
        while (true) {
            out.push_back(readValue());
            skipWhitespace();
            if (atEnd()) {
                throw malformed("it ends unclosed");
            }
            const char c = text_[at_];
            if (c == ',') {
                ++at_;
            } else if (c == ']') {
                ++at_;
                return JsonValue(std::move(out));
            } else {
                throw malformed("a ',' or ']' was expected");
            }
        }
    }

    static void appendUtf8(std::string &out, std::uint32_t point) {
        if (point < 0x80) {
            out += static_cast<char>(point);
        } else if (point < 0x800) {
            out += static_cast<char>(0xC0 | (point >> 6));
            out += static_cast<char>(0x80 | (point & 0x3F));
        } else if (point < 0x10000) {
            out += static_cast<char>(0xE0 | (point >> 12));
            out += static_cast<char>(0x80 | ((point >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (point & 0x3F));
        } else {
            out += static_cast<char>(0xF0 | (point >> 18));
            out += static_cast<char>(0x80 | ((point >> 12) & 0x3F));
            out += static_cast<char>(0x80 | ((point >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (point & 0x3F));
        }
    }

    std::string readString() {
        ++at_;  // '"'
        std::string out;
        while (true) {
            if (atEnd()) {
                throw malformed("a text ends unclosed");
            }
            const char c = text_[at_++];
            if (c == '"') {
                return out;
            }
            if (c != '\\') {
                out += c;
                continue;
            }
            if (atEnd()) {
                throw malformed("an escape ends the text");
            }
            const char escape = text_[at_++];
            switch (escape) {
            case '"':
                out += '"';
                break;
            case '\\':
                out += '\\';
                break;
            case '/':
                out += '/';
                break;
            case 'b':
                out += '\b';
                break;
            case 'f':
                out += '\f';
                break;
            case 'n':
                out += '\n';
                break;
            case 'r':
                out += '\r';
                break;
            case 't':
                out += '\t';
                break;
            case 'u': {
                const std::uint32_t unit = readUnit();
                // A high surrogate followed by a `\u` low one is one character; one on its
                // own is no character, and reads as U+FFFD as the other backends read it.
                if (unit >= 0xD800 && unit <= 0xDFFF) {
                    std::uint32_t low = 0;
                    if (readLowSurrogate(unit, low)) {
                        appendUtf8(out, 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00));
                    } else {
                        appendUtf8(out, 0xFFFD);
                    }
                } else {
                    appendUtf8(out, unit);
                }
                break;
            }
            default:
                throw malformed(std::string("unknown escape '\\") + escape + "'");
            }
        }
    }

    std::uint32_t readUnit() {
        if (text_.size() - at_ < 4) {
            throw malformed("a \\u escape is short");
        }
        std::uint32_t value = 0;
        for (int i = 0; i < 4; ++i) {
            const char d = text_[at_ + static_cast<std::size_t>(i)];
            std::uint32_t nibble = 0;
            if (d >= '0' && d <= '9') {
                nibble = static_cast<std::uint32_t>(d - '0');
            } else if (d >= 'a' && d <= 'f') {
                nibble = static_cast<std::uint32_t>(d - 'a' + 10);
            } else if (d >= 'A' && d <= 'F') {
                nibble = static_cast<std::uint32_t>(d - 'A' + 10);
            } else {
                throw malformed("a \\u escape is not hex");
            }
            value = value * 16 + nibble;
        }
        at_ += 4;
        return value;
    }

    /// The `\u` low surrogate that completes `high`, consumed only when it does.
    bool readLowSurrogate(std::uint32_t high, std::uint32_t &low) {
        if (high >= 0xDC00 || text_.substr(at_, 2) != "\\u") {
            return false;
        }
        const std::size_t saved = at_;
        at_ += 2;
        try {
            low = readUnit();
        } catch (const JsonError &) {
            at_ = saved;
            return false;
        }
        if (low < 0xDC00 || low > 0xDFFF) {
            at_ = saved;
            return false;
        }
        return true;
    }

    JsonValue readNumber() {
        const std::size_t start = at_;
        const auto digits = [this] {
            while (!atEnd() && text_[at_] >= '0' && text_[at_] <= '9') {
                ++at_;
            }
        };
        if (text_[at_] == '-') {
            ++at_;
        }
        digits();
        if (!atEnd() && text_[at_] == '.') {
            ++at_;
            digits();
        }
        if (!atEnd() && (text_[at_] == 'e' || text_[at_] == 'E')) {
            ++at_;
            if (!atEnd() && (text_[at_] == '+' || text_[at_] == '-')) {
                ++at_;
            }
            digits();
        }
        std::string number(text_.substr(start, at_ - start));
        if (number.empty() || number == "-") {
            throw malformed("a number has no digits");
        }
        return JsonValue(JsonNumber{std::move(number)});
    }

    void readKeyword(std::string_view word) {
        if (text_.substr(at_, word.size()) != word) {
            throw malformed("expected '" + std::string(word) + "'");
        }
        at_ += word.size();
    }

    std::string_view text_;
    std::size_t at_ = 0;
    /// The most containers the reader stands in, and how many it stands in now.
    std::size_t bound_;
    std::size_t level_ = 0;
};

inline void writeInto(const JsonValue &value, std::string &out) {
    if (value.isNull()) {
        out += "null";
    } else if (value.isBool()) {
        out += value.asBool() ? "true" : "false";
    } else if (value.isNumber()) {
        out += value.asNumber().text;
    } else if (value.isString()) {
        out += '"';
        JsonText::appendEscaped(out, value.asString());
        out += '"';
    } else if (value.isArray()) {
        out += '[';
        bool first = true;
        for (const JsonValue &item : value.asArray()) {
            if (!first) {
                out += ',';
            }
            first = false;
            writeInto(item, out);
        }
        out += ']';
    } else {
        const JsonObject &object = value.asObject();
        out += '{';
        for (std::size_t at = 0; at < object.size(); ++at) {
            if (at != 0) {
                out += ',';
            }
            out += '"';
            JsonText::appendEscaped(out, object.keys()[at]);
            out += "\":";
            writeInto(object.valueAt(at), out);
        }
        out += '}';
    }
}

}  // namespace detail

/// parseJson for a text that holds, @p above containers below its root, a value another text
/// held at its own root: a trace holds the data of a delivery three below. It is read to
/// JsonText::MAX_DEPTH and @p above more, so a value read where it stood is read where it was
/// put.
inline JsonValue parseJsonAround(std::string_view text, std::size_t above) {
    detail::Reader reader(text, JsonText::MAX_DEPTH + above);
    JsonValue value = reader.readValue();
    reader.skipWhitespace();
    if (!reader.atEnd()) {
        throw JsonError("more than one JSON value");
    }
    return value;
}

/// Reads `text` as exactly one JSON value, surrounding whitespace aside, of at most
/// JsonText::MAX_DEPTH containers one inside another. Throws JsonError, in the words every
/// backend uses, when it is not one.
inline JsonValue parseJson(std::string_view text) {
    return parseJsonAround(text, 0);
}

/// How many containers @p value nests: 0 for a value that is none, 1 for an object or an array
/// that holds none, and one more for each inside another.
[[nodiscard]] inline std::size_t depthOf(const JsonValue &value) {
    std::size_t inner = 0;
    if (value.isArray()) {
        for (const JsonValue &item : value.asArray()) {
            inner = std::max(inner, depthOf(item));
        }
        return 1 + inner;
    }
    if (value.isObject()) {
        const JsonObject &object = value.asObject();
        for (std::size_t at = 0; at < object.size(); ++at) {
            inner = std::max(inner, depthOf(object.valueAt(at)));
        }
        return 1 + inner;
    }
    return 0;
}

/// `value` as compact JSON text. A number is written in the spelling it carries, so a
/// value parseJson read is written back unchanged.
inline std::string writeJson(const JsonValue &value) {
    std::string out;
    detail::writeInto(value, out);
    return out;
}

namespace detail {

/// The UTF-16 code units of `text`, which is UTF-8: what RFC 8785 section 3.2.3 sorts
/// the names of an object's members by. Every SCE text is well-formed UTF-8 (the
/// precondition of test/Length.h); a byte that begins no sequence, or a sequence cut
/// short, stands for U+FFFD, so even a text that is not still has one place in the order.
inline std::u16string utf16Units(std::string_view text) {
    std::u16string units;
    units.reserve(text.size());
    std::size_t at = 0;
    while (at < text.size()) {
        const auto lead = static_cast<unsigned char>(text[at]);
        std::size_t length = 1;
        std::uint32_t point = lead;
        if (lead >= 0xF0u && lead <= 0xF4u) {
            length = 4;
            point = lead & 0x07u;
        } else if (lead >= 0xE0u && lead <= 0xEFu) {
            length = 3;
            point = lead & 0x0Fu;
        } else if (lead >= 0xC2u && lead <= 0xDFu) {
            length = 2;
            point = lead & 0x1Fu;
        } else if (lead >= 0x80u) {
            length = 0;
        }
        for (std::size_t next = 1; length > 1 && next < length; ++next) {
            const auto byte = at + next < text.size() ? static_cast<unsigned char>(text[at + next]) : 0u;
            if ((byte & 0xC0u) != 0x80u) {
                length = 0;
                break;
            }
            point = (point << 6) | (byte & 0x3Fu);
        }
        if (length == 0) {
            units += static_cast<char16_t>(0xFFFDu);
            ++at;
            continue;
        }
        if (point >= 0x10000u) {
            point -= 0x10000u;
            units += static_cast<char16_t>(0xD800u + (point >> 10));
            units += static_cast<char16_t>(0xDC00u + (point & 0x3FFu));
        } else {
            units += static_cast<char16_t>(point);
        }
        at += length;
    }
    return units;
}

inline void writeCanonicalInto(const JsonValue &value, std::string &out) {
    if (value.isNull()) {
        out += "null";
    } else if (value.isBool()) {
        out += value.asBool() ? "true" : "false";
    } else if (value.isNumber()) {
        const std::string &spelling = value.asNumber().text;
        char *end = nullptr;
        const double number = std::strtod(spelling.c_str(), &end);
        if (spelling.empty() || end != spelling.c_str() + spelling.size()) {
            throw JsonError("'" + spelling + "' is not a number");
        }
        if (!std::isfinite(number)) {
            throw JsonError("the number " + spelling +
                            " is past the range of a double, which RFC 8785 writes every number as");
        }
        out += JsonText::numberText(number);
    } else if (value.isString()) {
        out += '"';
        JsonText::appendEscaped(out, value.asString());
        out += '"';
    } else if (value.isArray()) {
        out += '[';
        bool first = true;
        for (const JsonValue &item : value.asArray()) {
            if (!first) {
                out += ',';
            }
            first = false;
            writeCanonicalInto(item, out);
        }
        out += ']';
    } else {
        const JsonObject &object = value.asObject();
        std::vector<std::pair<std::u16string, std::size_t>> order;
        order.reserve(object.size());
        for (std::size_t at = 0; at < object.size(); ++at) {
            order.emplace_back(utf16Units(object.keys()[at]), at);
        }
        std::sort(order.begin(), order.end());
        out += '{';
        for (std::size_t written = 0; written < order.size(); ++written) {
            if (written != 0) {
                out += ',';
            }
            const std::size_t at = order[written].second;
            out += '"';
            JsonText::appendEscaped(out, object.keys()[at]);
            out += "\":";
            writeCanonicalInto(object.valueAt(at), out);
        }
        out += '}';
    }
}

}  // namespace detail

/// `value` in the JSON Canonicalization Scheme (RFC 8785): no whitespace, the members of
/// each object sorted by their names as arrays of UTF-16 code units (section 3.2.3), each
/// text in the one form every engine writes (JsonText::appendEscaped, which is
/// ECMAScript's `JSON.stringify` of a text: section 3.2.2.2), and each number as
/// ECMAScript spells the double it reads as (JsonText::numberText, section 3.2.2.3). Two
/// values equal under the scheme are then written as the same bytes, whatever order their
/// members were set in. An object names each member once by construction
/// (JsonObject::set), which section 3.1 asks.
///
/// Throws JsonError, naming why, for a number past the range of a double, which the
/// scheme has no spelling for, and for a number whose text is no number. The number is
/// read by `std::strtod`, as JsonText.h reads one, under the "C" locale's decimal point.
/// The Rust sibling is `sce_rust_runtime::json::write_canonical`.
inline std::string writeCanonical(const JsonValue &value) {
    std::string out;
    detail::writeCanonicalInto(value, out);
    return out;
}

}  // namespace SCE::Saved

#endif  // SCE_CPP_SAVED_SAVED_JSON_H
