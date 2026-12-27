// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The module parameters of a test run (docs/SCE_TEST_PROFILE.md §11.5, §11.8;
// ETSI ES 201 873-1 §8.2): the value a suite gives each, which every component
// that declares a module parameter of that id reads into its variable before
// its machine starts.
//
// The generated table of a suite declares each module parameter with its type
// (ModuleParameter). A value comes from the table, as the default, or from
// whoever runs the suite (GivenValues), in the canonical form the test log
// writes a value of its type in (docs/SCE_TEST_PROFILE.md §12.5) or as the
// literal a command line holds (§11.4). Either is judged whole by the declared
// type before any test case runs (docs/adr/0247, D4): its form, its range, its
// bound and its variant.
//
// What a run hands its components is then held as the one JSON value model a
// saved state is made of (saved/SavedJson.h), written by the writer of the
// declared type (saved/SavedValues.h). A component reads it into its variable
// by the reader a restored variable is held by.

#ifndef SCE_CPP_TEST_MODULE_PARAMETERS_H
#define SCE_CPP_TEST_MODULE_PARAMETERS_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "saved/SavedValues.h"
#include "sce/forge/utf8.h"
#include "test/Canonical.h"
#include "test/FromCanonical.h"
#include "test/Refusal.h"

namespace SCE::Test {

/// A module parameter's value: the saved form of a value of its declared type.
using ModuleParameterValue = SCE::Saved::JsonValue;

/**
 * @brief The module parameters a run hands its components, by id
 *
 * The value of each the suite declares that has one, given or its default, as
 * the component that reads it reads it (-1 §8.2.1). What a suite is run with
 * makes them (Suite::judged()).
 */
class ModuleParameters {
public:
    /// Gives the module parameter @p id the value @p value, in place of any it had.
    void set(const std::string &id, ModuleParameterValue value) {
        values_.insert_or_assign(id, std::move(value));
    }

    /// Whether the module parameter @p id has a value.
    bool has(const std::string &id) const {
        return values_.count(id) != 0;
    }

    /// The value of the module parameter @p id; refused, naming it, when it has
    /// none, since no value is made up in its place.
    const ModuleParameterValue &of(const std::string &id) const {
        auto found = values_.find(id);
        if (found == values_.end()) {
            throw std::out_of_range("no value is given for the module parameter '" + id + "'");
        }
        return found->second;
    }

    /// Every module parameter that has a value, by id.
    const std::map<std::string, ModuleParameterValue> &values() const {
        return values_;
    }

private:
    std::map<std::string, ModuleParameterValue> values_;
};

/// The types a module parameter may have (docs/SCE_TEST_PROFILE.md §11.8), each
/// with what a value of it is held to.
namespace ParameterType {

/// `bool`.
struct Bool {};

/// An integer type of the profile (docs/SCE_TEST_PROFILE.md §8.1).
enum class Integer : std::uint8_t { Int8, Int16, Int32, Int64, Uint8, Uint16, Uint32, Uint64 };

/// The name a document gives the type.
constexpr const char *nameOf(Integer type) {
    switch (type) {
    case Integer::Int8:
        return "int8";
    case Integer::Int16:
        return "int16";
    case Integer::Int32:
        return "int32";
    case Integer::Int64:
        return "int64";
    case Integer::Uint8:
        return "uint8";
    case Integer::Uint16:
        return "uint16";
    case Integer::Uint32:
        return "uint32";
    case Integer::Uint64:
        break;
    }
    return "uint64";
}

/// `string[N]`: a text of at most `bound` bytes of UTF-8.
struct Text {
    std::size_t bound;
};

/// `bytes[N]`: a byte string of at most `bound` octets.
struct Bytes {
    std::size_t bound;
};

/// A value of an enum.
struct Enum {
    /// The enum's name, its document's.
    std::string name;
    /// The names of its variants, in the order its document declares them.
    std::vector<std::string> variants;
};

}  // namespace ParameterType

/// The type of a module parameter.
using ModuleParameterType = std::variant<ParameterType::Bool, ParameterType::Integer, ParameterType::Text,
                                         ParameterType::Bytes, ParameterType::Enum>;

namespace detail {

/// Why a value is none of its type, and what the type takes.
struct Unfit {
    ValueMisfit misfit;
    std::string detail;
};

/// A value read by its type: the saved value a component reads, or why the
/// value is none of the type.
using ReadValue = std::variant<ModuleParameterValue, Unfit>;

/// @p name after the indefinite article it takes.
inline std::string one(const std::string &name) {
    const bool vowel = !name.empty() && std::string("aeio").find(name.front()) != std::string::npos;
    return (vowel ? "an " : "a ") + name;
}

/// The reader of a value in the canonical form (docs/SCE_TEST_PROFILE.md §12.5)
/// by the type it is visited with: the one judgement of a value, whoever gives
/// it.
struct ReadCanonical {
    const SCE::Saved::JsonValue &canonical;

    ReadValue operator()(ParameterType::Bool) const {
        if (!canonical.isBool()) {
            return Unfit{ValueMisfit::WrongForm, "a bool is a truth value, true or false"};
        }
        return SCE::Saved::savedWriteBool(canonical.asBool());
    }

    ReadValue operator()(ParameterType::Integer type) const {
        const char *name = nameOf(type);
        switch (type) {
        case ParameterType::Integer::Int8:
            return integer(name, &SCE::Saved::savedWriteInt8);
        case ParameterType::Integer::Int16:
            return integer(name, &SCE::Saved::savedWriteInt16);
        case ParameterType::Integer::Int32:
            return integer(name, &SCE::Saved::savedWriteInt32);
        case ParameterType::Integer::Int64:
            return integer(name, &SCE::Saved::savedWriteInt64);
        case ParameterType::Integer::Uint8:
            return integer(name, &SCE::Saved::savedWriteUint8);
        case ParameterType::Integer::Uint16:
            return integer(name, &SCE::Saved::savedWriteUint16);
        case ParameterType::Integer::Uint32:
            return integer(name, &SCE::Saved::savedWriteUint32);
        case ParameterType::Integer::Uint64:
            break;
        }
        return integer(name, &SCE::Saved::savedWriteUint64);
    }

    ReadValue operator()(const ParameterType::Text &type) const {
        const std::string bound = std::to_string(type.bound);
        if (!canonical.isString()) {
            return Unfit{ValueMisfit::WrongForm, "a string[" + bound + "] is a text"};
        }
        const std::string &text = canonical.asString();
        // A command line holds any bytes here, and a text of the log is UTF-8.
        if (!SCE::Forge::is_well_formed_utf8(text.data(), text.size())) {
            return Unfit{ValueMisfit::WrongForm, "a string[" + bound + "] is a text of well-formed UTF-8"};
        }
        if (text.size() > type.bound) {
            return Unfit{ValueMisfit::TooLong, "a string[" + bound + "] holds at most " + bound + " bytes of UTF-8"};
        }
        return SCE::Saved::savedWriteString(text);
    }

    ReadValue operator()(const ParameterType::Bytes &type) const {
        std::optional<std::vector<std::uint8_t>> octets;
        if (canonical.isString()) {
            octets = FromCanonical::detail::upperHex(canonical.asString());
        }
        if (!octets) {
            return Unfit{ValueMisfit::WrongForm, "octets are written as pairs of upper-case hex digits"};
        }
        if (octets->size() > type.bound) {
            const std::string bound = std::to_string(type.bound);
            return Unfit{ValueMisfit::TooLong, "a bytes[" + bound + "] holds at most " + bound + " octets"};
        }
        return SCE::Saved::savedWriteBytes(*octets);
    }

    ReadValue operator()(const ParameterType::Enum &type) const {
        if (!canonical.isString()) {
            return Unfit{ValueMisfit::WrongForm, one(type.name) + " is the name of its variant"};
        }
        const std::string &variant = canonical.asString();
        if (std::find(type.variants.begin(), type.variants.end(), variant) == type.variants.end()) {
            std::string names;
            for (const std::string &name : type.variants) {
                names += (names.empty() ? "" : ", ") + name;
            }
            return Unfit{ValueMisfit::NoSuchVariant, one(type.name) + " is one of " + names};
        }
        return SCE::Saved::JsonValue(variant);
    }

private:
    /// A value of the integer type `Integer`, which a document names @p name,
    /// saved by @p write.
    template <typename Integer> ReadValue integer(const char *name, SCE::Saved::JsonValue (*write)(Integer)) const {
        std::optional<FromCanonical::Decimal> number;
        if (canonical.isString()) {
            // Of any magnitude, so that digits past every type of the profile are
            // out of the range of this one, on the side their sign says.
            number = FromCanonical::spelledDecimal(canonical.asString());
        }
        if (!number) {
            return Unfit{ValueMisfit::WrongForm, one(name) + " is the text of its decimal digits"};
        }
        const std::optional<Integer> held = FromCanonical::held<Integer>(*number);
        if (!held) {
            const Integer end =
                number->negative ? std::numeric_limits<Integer>::min() : std::numeric_limits<Integer>::max();
            return Unfit{ValueMisfit::OutOfRange, one(name) + (number->negative ? " is at least " : " is at most ") +
                                                      Canonical::integer(end).asString()};
        }
        return write(*held);
    }
};

/// The value a literal spells on a command line, a literal of
/// docs/SCE_TEST_PROFILE.md §11.4, in the canonical form of the type it is
/// visited with: the hex digits of a byte string in upper case and a truth value
/// as one. Every other text is what the form writes of it, and one that is no
/// value of the type is none in the form either.
struct CanonicalOfLiteral {
    const std::string &literal;

    SCE::Saved::JsonValue operator()(ParameterType::Bool) const {
        if (literal == "true") {
            return Canonical::boolean(true);
        }
        if (literal == "false") {
            return Canonical::boolean(false);
        }
        return Canonical::text(literal);
    }

    SCE::Saved::JsonValue operator()(ParameterType::Integer) const {
        return Canonical::text(literal);
    }

    SCE::Saved::JsonValue operator()(const ParameterType::Text &) const {
        return Canonical::text(literal);
    }

    SCE::Saved::JsonValue operator()(const ParameterType::Bytes &) const {
        std::string hex = literal;
        for (char &digit : hex) {
            if (digit >= 'a' && digit <= 'z') {
                digit = static_cast<char>(digit - 'a' + 'A');
            }
        }
        return Canonical::text(hex);
    }

    SCE::Saved::JsonValue operator()(const ParameterType::Enum &) const {
        return Canonical::text(literal);
    }
};

}  // namespace detail

/**
 * @brief The values whoever runs a suite gives its module parameters, by id,
 *        each in place of the parameter's default where it has one (-1 §8.2.1)
 *
 * They are what was given and no more: the run judges them against the suite
 * before any test case runs, and refuses everything that does not fit at once
 * (Refusals).
 */
class GivenValues {
public:
    /// Gives the module parameter @p id the value @p canonical, in the canonical
    /// form of its type (docs/SCE_TEST_PROFILE.md §12.5, test/Canonical.h), in
    /// place of any it was given before.
    void give(const std::string &id, SCE::Saved::JsonValue canonical) {
        values_.insert_or_assign(id, Given{std::move(canonical)});
    }

    /// Gives the module parameter @p id the value the literal @p literal spells,
    /// as the `value` of a `<sce:module-parameter>` of its type writes one
    /// (§11.4), in place of any it was given before.
    void giveLiteral(const std::string &id, std::string literal) {
        values_.insert_or_assign(id, Given{Literal{std::move(literal)}});
    }

    /// Whether the module parameter @p id was given a value.
    bool has(const std::string &id) const {
        return values_.count(id) != 0;
    }

    /// The ids of the module parameters that were given a value, by name.
    std::vector<std::string> names() const {
        std::vector<std::string> ids;
        ids.reserve(values_.size());
        for (const auto &given : values_) {
            ids.push_back(given.first);
        }
        return ids;
    }

    /// The value given for the module parameter @p id of the type @p type, in
    /// the canonical form; none where it was given none.
    std::optional<SCE::Saved::JsonValue> canonicalOf(const std::string &id, const ModuleParameterType &type) const {
        const auto found = values_.find(id);
        if (found == values_.end()) {
            return std::nullopt;
        }
        if (const auto *literal = std::get_if<Literal>(&found->second)) {
            return std::visit(detail::CanonicalOfLiteral{literal->text}, type);
        }
        return std::get<SCE::Saved::JsonValue>(found->second);
    }

private:
    /// A literal, as a command line holds one.
    struct Literal {
        std::string text;
    };

    /// A value as it was given: in the canonical form of its type, or a literal.
    using Given = std::variant<SCE::Saved::JsonValue, Literal>;

    std::map<std::string, Given> values_;
};

/// A module parameter a suite declares (docs/SCE_TEST_PROFILE.md §11.8).
struct ModuleParameter {
    /// Its id, which the components and whoever gives it a value name it by.
    std::string id;
    /// Its type, which a value of it is judged by.
    ModuleParameterType parameterType;
    /// Its default, in the canonical form of its type; none where whoever runs a
    /// test case that reads it gives it one.
    std::optional<SCE::Saved::JsonValue> defaultValue;
    /// What it is, for whoever fills it in; none where its document does not say.
    std::optional<std::string> description = std::nullopt;
    /// Whether a value of it is a secret, which whoever asks for one neither shows
    /// nor keeps in the clear (docs/adr/0247, D4 and D12).
    bool secret = false;

    /// What a run hands the components that read the parameter, as they read it:
    /// the value given where @p given has one, and the default where it has none;
    /// nothing where there is neither. A refusal where the value does not belong
    /// to the parameter's type.
    std::variant<std::monostate, ModuleParameterValue, Refusal> judged(const GivenValues &given) const {
        std::optional<SCE::Saved::JsonValue> canonical = given.canonicalOf(id, parameterType);
        if (!canonical) {
            canonical = defaultValue;
        }
        if (!canonical) {
            return std::monostate{};
        }
        detail::ReadValue read = std::visit(detail::ReadCanonical{*canonical}, parameterType);
        if (auto *unfit = std::get_if<detail::Unfit>(&read)) {
            return Refusal{id, unfit->misfit, std::move(unfit->detail)};
        }
        return std::get<ModuleParameterValue>(std::move(read));
    }
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_MODULE_PARAMETERS_H
