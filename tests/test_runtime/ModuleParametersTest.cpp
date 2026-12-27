// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The judgement of a module parameter's value by the type its suite declares
// (docs/adr/0247, D4; docs/SCE_TEST_PROFILE.md §12.4; test/ModuleParameters.h):
// what a value of each type becomes, and what each type refuses, in which
// words. Each case is the twin of the Rust runtime's of the same subject, in
// backends/rust/runtime/src/test/module_parameters.rs, with the same words but
// for a text that is not UTF-8, which no Rust text can be. The judgement of a
// whole run is in TestCaseRunTest.cpp, beside the runner it stands before.

#include <gtest/gtest.h>

#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "saved/SavedValues.h"
#include "test/Canonical.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"

namespace {

namespace Canonical = SCE::Test::Canonical;
namespace ParameterType = SCE::Test::ParameterType;
using SCE::Saved::JsonValue;
using SCE::Saved::writeCanonical;
using SCE::Test::GivenValues;
using SCE::Test::ModuleParameter;
using SCE::Test::ModuleParameterType;
using SCE::Test::ModuleParameterValue;
using SCE::Test::Refusal;

/// What the parameter `p` of the type @p type is judged to be with @p given:
/// the saved value a component reads, as text, or the line of the refusal.
std::string judged(const ModuleParameterType &type, const GivenValues &given) {
    const auto judgement = ModuleParameter{"p", type, std::nullopt}.judged(given);
    if (const auto *value = std::get_if<ModuleParameterValue>(&judgement)) {
        return writeCanonical(*value);
    }
    if (const auto *refusal = std::get_if<Refusal>(&judgement)) {
        return refusal->text();
    }
    ADD_FAILURE() << "a value is given";
    return "";
}

/// judged() of @p value, given in the canonical form.
std::string canonically(const ModuleParameterType &type, JsonValue value) {
    GivenValues given;
    given.give("p", std::move(value));
    return judged(type, given);
}

/// judged() of @p literal, given as a command line gives one.
std::string literally(const ModuleParameterType &type, const std::string &literal) {
    GivenValues given;
    given.giveLiteral("p", literal);
    return judged(type, given);
}

ModuleParameterType mode() {
    return ParameterType::Enum{"device_mode", {"idle", "active"}};
}

/// The refusal of the parameter `p` for @p why, in one line.
std::string refused(const std::string &why) {
    return "module-parameter p: " + why;
}

/// docs/adr/0247, D4: a value in the canonical form of its type becomes the
/// value a component's variable of that type is restored from: a 64-bit integer
/// as its text and a narrower one as a number, a byte string as its Latin-1
/// text, and the rest as they are.
TEST(AModuleParameter, OfItsTypeIsTheSavedValueAComponentReads) {
    using Integer = ParameterType::Integer;

    struct Read {
        Integer type;
        std::string digits;
        JsonValue saved;
    };

    const std::vector<Read> integers = {
        {Integer::Int8, "-128", SCE::Saved::savedWriteInt8(std::numeric_limits<std::int8_t>::min())},
        {Integer::Int16, "32767", SCE::Saved::savedWriteInt16(std::numeric_limits<std::int16_t>::max())},
        {Integer::Int32, "-2147483648", SCE::Saved::savedWriteInt32(std::numeric_limits<std::int32_t>::min())},
        {Integer::Int64, "-9223372036854775808", SCE::Saved::savedWriteInt64(std::numeric_limits<std::int64_t>::min())},
        {Integer::Uint8, "0", SCE::Saved::savedWriteUint8(0)},
        {Integer::Uint16, "65535", SCE::Saved::savedWriteUint16(std::numeric_limits<std::uint16_t>::max())},
        {Integer::Uint32, "4294967295", SCE::Saved::savedWriteUint32(std::numeric_limits<std::uint32_t>::max())},
        {Integer::Uint64, "18446744073709551615",
         SCE::Saved::savedWriteUint64(std::numeric_limits<std::uint64_t>::max())},
    };
    for (const Read &read : integers) {
        EXPECT_EQ(canonically(read.type, Canonical::text(read.digits)), writeCanonical(read.saved));
        EXPECT_EQ(literally(read.type, read.digits), writeCanonical(read.saved));
    }
    EXPECT_EQ(canonically(ParameterType::Bool{}, Canonical::boolean(true)), "true");
    EXPECT_EQ(literally(ParameterType::Bool{}, "true"), "true");
    EXPECT_EQ(canonically(ParameterType::Bool{}, Canonical::boolean(false)), "false");
    EXPECT_EQ(literally(ParameterType::Bool{}, "false"), "false");
    // A bound of a text counts its bytes: two letters of two bytes each.
    const std::string accented = "\xc3\xa9\xc3\xa8";
    EXPECT_EQ(canonically(ParameterType::Text{4}, Canonical::text(accented)),
              writeCanonical(SCE::Saved::savedWriteString(accented)));
    const std::string octets = writeCanonical(SCE::Saved::savedWriteBytes(std::vector<std::uint8_t>{0x0a, 0xff}));
    EXPECT_EQ(canonically(ParameterType::Bytes{2}, Canonical::text("0AFF")), octets);
    EXPECT_EQ(literally(ParameterType::Bytes{2}, "0aFF"), octets) << "a literal writes a hex digit in either case";
    EXPECT_EQ(canonically(mode(), Canonical::text("active")), "\"active\"");
    EXPECT_EQ(literally(mode(), "idle"), "\"idle\"");
}

/// docs/adr/0247, D4: an integer past an end of its type is refused as out of
/// range, by the end it is past, however many digits it has.
TEST(AModuleParameter, PastAnEndOfItsIntegerTypeIsOutOfRange) {
    using Integer = ParameterType::Integer;

    struct Range {
        Integer type;
        std::string name;
        std::string below;
        std::string least;
        std::string most;
        std::string above;
    };

    const std::vector<Range> ranges = {
        {Integer::Int8, "an int8", "-129", "-128", "127", "128"},
        {Integer::Int16, "an int16", "-32769", "-32768", "32767", "32768"},
        {Integer::Int32, "an int32", "-2147483649", "-2147483648", "2147483647", "2147483648"},
        {Integer::Int64, "an int64", "-9223372036854775809", "-9223372036854775808", "9223372036854775807",
         "9223372036854775808"},
        {Integer::Uint8, "a uint8", "-1", "0", "255", "256"},
        {Integer::Uint16, "a uint16", "-1", "0", "65535", "65536"},
        {Integer::Uint32, "a uint32", "-1", "0", "4294967295", "4294967296"},
        {Integer::Uint64, "a uint64", "-1", "0", "18446744073709551615", "18446744073709551616"},
    };
    const std::string wide(60, '9');
    for (const Range &range : ranges) {
        const std::string low = refused("out-of-range: " + range.name + " is at least " + range.least);
        const std::string high = refused("out-of-range: " + range.name + " is at most " + range.most);
        EXPECT_EQ(canonically(range.type, Canonical::text(range.below)), low);
        EXPECT_EQ(canonically(range.type, Canonical::text("-" + wide)), low);
        EXPECT_EQ(canonically(range.type, Canonical::text(range.above)), high);
        EXPECT_EQ(canonically(range.type, Canonical::text(wide)), high);
        for (const std::string &end : {range.least, range.most}) {
            const std::string held = canonically(range.type, Canonical::text(end));
            EXPECT_EQ(held.find("module-parameter"), std::string::npos) << held;
        }
    }
}

/// docs/adr/0247, D4: what is not of the form, the bound or the variants of its
/// type is refused by what the type takes, whether it is given in the canonical
/// form or as a literal, and the words never repeat the value.
TEST(AModuleParameter, OfNoTypeIsRefusedByWhatTheTypeTakes) {
    const ModuleParameterType count = ParameterType::Integer::Uint32;
    for (const std::string given : {"", "-", "+5", "05", "-0", "5 ", "5.0", "five", "\xd9\xa5"}) {
        EXPECT_EQ(literally(count, given), refused("wrong-form: a uint32 is the text of its decimal digits"))
            << "'" << given << "'";
    }
    const std::string pairs = refused("wrong-form: octets are written as pairs of upper-case hex digits");
    for (const JsonValue &value : {JsonValue(), JsonValue(SCE::Saved::JsonNumber{"5"}), JsonValue(true)}) {
        EXPECT_EQ(canonically(count, value), refused("wrong-form: a uint32 is the text of its decimal digits"));
        EXPECT_EQ(canonically(ParameterType::Text{8}, value), refused("wrong-form: a string[8] is a text"));
        EXPECT_EQ(canonically(ParameterType::Bytes{8}, value), pairs);
        EXPECT_EQ(canonically(mode(), value), refused("wrong-form: a device_mode is the name of its variant"));
    }
    const std::string truth = refused("wrong-form: a bool is a truth value, true or false");
    EXPECT_EQ(canonically(ParameterType::Bool{}, Canonical::text("true")), truth) << "the text is no truth value";
    EXPECT_EQ(literally(ParameterType::Bool{}, "yes"), truth);
    EXPECT_EQ(literally(ParameterType::Text{3}, "\xc3\xa9\xc3\xa8"),
              refused("too-long: a string[3] holds at most 3 bytes of UTF-8"));
    for (const char *hex : {"0a", "0AF", "0G", "+A"}) {
        EXPECT_EQ(canonically(ParameterType::Bytes{2}, Canonical::text(hex)), pairs) << hex;
    }
    EXPECT_EQ(canonically(ParameterType::Bytes{2}, Canonical::text("0A0B0C")),
              refused("too-long: a bytes[2] holds at most 2 octets"));
    EXPECT_EQ(canonically(mode(), Canonical::text("sleeping")),
              refused("no-such-variant: a device_mode is one of idle, active"));
}

/// §12.5: a command line hands a C++ program octets, which are a text only where
/// they are UTF-8; a log, which is one text of UTF-8, holds no others.
TEST(AModuleParameter, OfOctetsThatAreNoUtf8IsNoText) {
    const std::string why = refused("wrong-form: a string[8] is a text of well-formed UTF-8");
    for (const std::string given : {"\xff", "caf\xe9", "\xc3", "\xed\xa0\x80"}) {
        EXPECT_EQ(literally(ParameterType::Text{8}, given), why);
    }
}

/// -1 §8.2.1: the value given stands in place of the default; the default is
/// judged as a value given is; and where there is neither there is nothing to
/// judge.
TEST(AModuleParameter, IsJudgedAtItsDefaultWhereNothingIsGiven) {
    const ModuleParameter seven{"p", ParameterType::Integer::Uint32, Canonical::integer(std::uint32_t{7})};
    GivenValues nine;
    nine.giveLiteral("p", "9");
    const auto given = seven.judged(nine);
    ASSERT_TRUE(std::holds_alternative<ModuleParameterValue>(given));
    EXPECT_EQ(writeCanonical(std::get<ModuleParameterValue>(given)), "9");
    const auto standing = seven.judged(GivenValues());
    ASSERT_TRUE(std::holds_alternative<ModuleParameterValue>(standing));
    EXPECT_EQ(writeCanonical(std::get<ModuleParameterValue>(standing)), "7");
    const ModuleParameter wide{"p", ParameterType::Integer::Uint8, Canonical::integer(std::uint32_t{256})};
    EXPECT_TRUE(std::holds_alternative<Refusal>(wide.judged(GivenValues())));
    const ModuleParameter bare{"p", ParameterType::Integer::Uint32, std::nullopt};
    EXPECT_TRUE(std::holds_alternative<std::monostate>(bare.judged(GivenValues())));
}

}  // namespace
