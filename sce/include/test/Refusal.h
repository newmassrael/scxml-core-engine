// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a run is asked with that does not fit its suite (docs/adr/0247, D4;
// docs/SCE_TEST_PROFILE.md §12.4): the world it is to run in, the test cases a
// test manager names, and the values its module parameters are given; and what
// of a manager's request has not the form of one.
//
// Every such thing is refused at once, before any test case runs, so whoever
// asks mends all of it and asks again. Nothing of it is a verdict: no test case
// has run. The Rust sibling is `sce_rust_runtime::test::Refusals`, whose words
// these are.

#ifndef SCE_CPP_TEST_REFUSAL_H
#define SCE_CPP_TEST_REFUSAL_H

#include <cstdint>
#include <memory>
#include <stdexcept>
#include <string>
#include <utility>
#include <variant>
#include <vector>

namespace SCE::Test {

/// Why a member of a request a test manager writes is not the one its kind has
/// (docs/adr/0247, D2).
enum class RequestMisfit : std::uint8_t {
    /// The kind of request has no member of the name.
    Unknown,
    /// The kind of request has the member and the request does not.
    Missing,
    /// What the member holds has not the form it is written in.
    WrongForm
};

/// Why a test case a run is asked for does not fit the suite.
enum class TestCaseMisfit : std::uint8_t {
    /// The suite has no test case of the name.
    Unknown,
    /// The world does not select the test case (docs/SCE_TEST_PROFILE.md §11.8).
    NotSelected
};

/// Why a feature of a world does not fit the suite.
enum class FeatureMisfit : std::uint8_t {
    /// The suite has no feature of the name.
    Unknown,
    /// The world has the feature and not every feature it requires
    /// (docs/adr/0057).
    RequirementMissing
};

/// Why the value of a module parameter does not fit the suite.
enum class ValueMisfit : std::uint8_t {
    /// A value is given and the suite declares no module parameter of the name.
    Unknown,
    /// A test case that is to run reads the module parameter, no value is given
    /// for it and it has no default.
    Missing,
    /// The value has not the form its type is written in.
    WrongForm,
    /// An integer is outside the range of its type.
    OutOfRange,
    /// A text or a byte string is longer than its type holds.
    TooLong,
    /// The name is of no variant of the enum.
    NoSuchVariant
};

/// What a refusal is of, by the type of the misfit, and why.
using Misfit = std::variant<RequestMisfit, FeatureMisfit, TestCaseMisfit, ValueMisfit>;

/// What a refusal for @p misfit is of, as every report of one names it.
inline const char *subjectOf(const Misfit &misfit) {
    struct Subject {
        const char *operator()(RequestMisfit) const {
            return "request";
        }

        const char *operator()(FeatureMisfit) const {
            return "feature";
        }

        const char *operator()(TestCaseMisfit) const {
            return "test-case";
        }

        const char *operator()(ValueMisfit) const {
            return "module-parameter";
        }
    };

    return std::visit(Subject{}, misfit);
}

/// Why, as the word a program reads.
constexpr const char *reasonOf(RequestMisfit misfit) {
    switch (misfit) {
    case RequestMisfit::Unknown:
        return "unknown";
    case RequestMisfit::Missing:
        return "missing";
    case RequestMisfit::WrongForm:
        break;
    }
    return "wrong-form";
}

/// Why, as the word a program reads.
constexpr const char *reasonOf(TestCaseMisfit misfit) {
    switch (misfit) {
    case TestCaseMisfit::Unknown:
        return "unknown";
    case TestCaseMisfit::NotSelected:
        break;
    }
    return "not-selected";
}

/// Why, as the word a program reads.
constexpr const char *reasonOf(FeatureMisfit misfit) {
    switch (misfit) {
    case FeatureMisfit::Unknown:
        return "unknown";
    case FeatureMisfit::RequirementMissing:
        break;
    }
    return "requirement-missing";
}

/// Why, as the word a program reads.
constexpr const char *reasonOf(ValueMisfit misfit) {
    switch (misfit) {
    case ValueMisfit::Unknown:
        return "unknown";
    case ValueMisfit::Missing:
        return "missing";
    case ValueMisfit::WrongForm:
        return "wrong-form";
    case ValueMisfit::OutOfRange:
        return "out-of-range";
    case ValueMisfit::TooLong:
        return "too-long";
    case ValueMisfit::NoSuchVariant:
        break;
    }
    return "no-such-variant";
}

/// Why, as the word a program reads.
inline const char *reasonOf(const Misfit &misfit) {
    return std::visit([](auto held) { return reasonOf(held); }, misfit);
}

/// One thing a run is asked with that does not fit its suite.
struct Refusal {
    /// The name of the member, of the feature, of the test case or of the module
    /// parameter.
    std::string name;
    /// What it is, and why it does not fit.
    Misfit misfit;
    /// Words for a person: what the suite or the type takes. They never repeat
    /// a value that was given, which may be a secret.
    std::string detail;

    /// The refusal in one line, `<subject> <name>: <reason>: <detail>`.
    std::string text() const {
        return std::string(subjectOf(misfit)) + " " + name + ": " + reasonOf(misfit) + ": " + detail;
    }

    bool operator==(const Refusal &other) const {
        return name == other.name && misfit == other.misfit && detail == other.detail;
    }
};

/**
 * @brief Everything a run is asked with that does not fit its suite, at least
 *        one thing
 *
 * The features first, then the test cases and then the module parameters, each
 * in the suite's order with what the suite does not declare after them, by name.
 * Of a request that has not the form of one it is what is wrong with its form
 * alone: the members of its kind in the order the kind has them, and after them
 * what is no member of it, by name. The exception's text is each refusal on a
 * line of its own.
 */
class Refusals : public std::invalid_argument {
public:
    /// The refusals @p found, in their order.
    explicit Refusals(std::vector<Refusal> found)
        : std::invalid_argument(lines(found)), all_(std::make_shared<const std::vector<Refusal>>(std::move(found))) {}

    /// Each of them, in their order.
    const std::vector<Refusal> &all() const noexcept {
        return *all_;
    }

private:
    static std::string lines(const std::vector<Refusal> &found) {
        std::string text;
        for (const Refusal &refusal : found) {
            if (!text.empty()) {
                text += "\n";
            }
            text += refusal.text();
        }
        return text;
    }

    // Shared, so that the exception is copied without a throw.
    std::shared_ptr<const std::vector<Refusal>> all_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_REFUSAL_H
