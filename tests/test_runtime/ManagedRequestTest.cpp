// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a test manager and the program of a suite say to each other, a line at a time
// (docs/adr/0247, D2 and D3; test/managed/Request.h, test/managed/Frame.h): the
// requests as they are read, with everything of one that is refused, and the frames
// whose form no exchange shows. The twins are the Rust runtime's tests of
// backends/rust/runtime/src/test/managed/request.rs and frame.rs. The exchange itself
// is in ManagedTest.cpp.

#include <gtest/gtest.h>

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "common/JsonText.h"
#include "common/SourceDigest.h"
#include "saved/SavedJson.h"
#include "test/Canonical.h"
#include "test/Clock.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/TestCaseRun.h"
#include "test/Trace.h"
#include "test/managed/Frame.h"
#include "test/managed/Request.h"

namespace {

namespace Managed = SCE::Test::Managed;
namespace Frame = SCE::Test::Managed::Frame;
namespace ParameterType = SCE::Test::ParameterType;
using SCE::Saved::JsonArray;
using SCE::Saved::JsonNumber;
using SCE::Saved::JsonObject;
using SCE::Saved::JsonValue;
using SCE::Saved::writeCanonical;
using SCE::Test::Features;
using SCE::Test::GivenValues;
using SCE::Test::Refusal;
using SCE::Test::RequestMisfit;

using Misfits = std::vector<std::pair<std::string, RequestMisfit>>;

/// The line of the request with @p members after its protocol.
std::string line(const std::string &members) {
    return "{\"protocol\":\"sce-test-run.v1\"" + members + "}\n";
}

/// What of the request with @p members is refused: each member's name and why.
Misfits refused(const std::string &members) {
    Misfits found;
    try {
        (void)Managed::readRequest(line(members));
        ADD_FAILURE() << members << " is read where it should be refused";
    } catch (const SCE::Test::Refusals &refusals) {
        for (const Refusal &refusal : refusals.all()) {
            const auto *misfit = std::get_if<RequestMisfit>(&refusal.misfit);
            if (misfit == nullptr) {
                ADD_FAILURE() << refusal.text() << " is not of the form of a request";
                continue;
            }
            found.emplace_back(refusal.name, *misfit);
        }
    }
    return found;
}

/// The saved value of the module parameter @p id of the type @p type that @p given
/// gives, or the line of the refusal of it.
std::string valueOf(const GivenValues &given, const std::string &id, const SCE::Test::ModuleParameterType &type) {
    const auto judgement = SCE::Test::ModuleParameter{id, type, std::nullopt}.judged(given);
    if (const auto *value = std::get_if<SCE::Test::ModuleParameterValue>(&judgement)) {
        return writeCanonical(*value);
    }
    const auto *refusal = std::get_if<Refusal>(&judgement);
    return refusal != nullptr ? refusal->text() : "none";
}

const char *const TRACE = "{\"schema\": \"sce-test-trace.v1\", \"suite\": \"s\", \"test_case\": \"asks\", "
                          "\"inputs\": []}";

/// Each kind is read with all it holds, in any spelling JSON allows and in any order;
/// what a `run` may leave out is then as the protocol says.
TEST(TheRequest, OfEachKindIsRead) {
    const Managed::Request described = Managed::readRequest(line(",\"request\":\"describe\",\"world\":[]"));
    ASSERT_TRUE(std::holds_alternative<Managed::DescribeRequest>(described));
    EXPECT_TRUE(std::get<Managed::DescribeRequest>(described).world.empty());

    const Managed::Request checked = Managed::readRequest(
        line(", \"parameters\" : {\"job\":\"\\u0037\", \"fast\":true},\"test_cases\":[\"b\",\"a\"], "
             "\"world\":[\"ptcs\"], \"request\":\"check\" "));
    ASSERT_TRUE(std::holds_alternative<Managed::CheckRequest>(checked));
    const auto &check = std::get<Managed::CheckRequest>(checked);
    EXPECT_EQ(check.world, Features{"ptcs"});
    EXPECT_EQ(check.testCases, (std::set<std::string>{"a", "b"}));
    EXPECT_EQ(check.parameters.names(), (std::vector<std::string>{"fast", "job"}));
    EXPECT_EQ(valueOf(check.parameters, "job", ParameterType::Integer::Uint32), "7");
    EXPECT_EQ(valueOf(check.parameters, "fast", ParameterType::Bool{}), "true");

    const std::string members =
        ",\"request\":\"run\",\"world\":[],\"test_case\":\"asks\",\"parameters\":{\"job\":\"7\"}";
    const Managed::Request least = Managed::readRequest(line(members));
    ASSERT_TRUE(std::holds_alternative<Managed::RunRequest>(least));
    const auto &run = std::get<Managed::RunRequest>(least);
    EXPECT_EQ(run.testCase, "asks");
    EXPECT_EQ(valueOf(run.parameters, "job", ParameterType::Integer::Uint32), "7");
    EXPECT_FALSE(run.replay.has_value());
    EXPECT_EQ(run.bufferBytes, std::size_t{16} * 1024 * 1024);

    const Managed::Request most =
        Managed::readRequest(line(members + ",\"replay\":" + TRACE + ",\"buffer_bytes\":\"64\""));
    ASSERT_TRUE(std::holds_alternative<Managed::RunRequest>(most));
    const auto &replaying = std::get<Managed::RunRequest>(most);
    ASSERT_TRUE(replaying.replay.has_value());
    EXPECT_EQ(replaying.replay->suite, "s");
    EXPECT_EQ(replaying.replay->testCase, "asks");
    EXPECT_FALSE(replaying.replay->outputs.has_value());
    EXPECT_EQ(replaying.bufferBytes, 64u);
}

/// A trace stands as deep in a request as it stands alone, and one level more: what is
/// read of a file is read of a request.
TEST(TheRequest, HoldsATraceAsDeepAsAFileDoes) {
    // A value of the most containers a JSON text is read to, in an input.
    std::string value;
    for (std::size_t level = 0; level < SCE::JsonText::MAX_DEPTH; ++level) {
        value += "[";
    }
    value += std::string(SCE::JsonText::MAX_DEPTH, ']');
    const std::string trace = "{\"inputs\":[{\"at\":\"0\",\"port\":\"sut\",\"type\":\"t\",\"value\":" + value +
                              "}],\"schema\":\"sce-test-trace.v1\",\"suite\":\"s\",\"test_case\":\"asks\"}";
    EXPECT_EQ(SCE::Test::Trace::parse(trace).inputs.size(), 1u);
    const Managed::Request request = Managed::readRequest(
        line(",\"request\":\"run\",\"world\":[],\"test_case\":\"asks\",\"parameters\":{},\"replay\":" + trace));
    ASSERT_TRUE(std::holds_alternative<Managed::RunRequest>(request));
    EXPECT_EQ(std::get<Managed::RunRequest>(request).replay->inputs.size(), 1u);
}

/// Everything that is wrong with the form is refused at once: the members of the kind
/// in its order, and then what is none of it, by name.
TEST(TheRequest, IsRefusedWithEverythingWrongWithItsForm) {
    EXPECT_EQ(refused(",\"request\":\"run\",\"zeal\":1,\"buffer_bytes\":64,\"replay\":{},"
                      "\"parameters\":{\"job\":7},\"a\":1,\"world\":[\"x\",\"x\"]"),
              (Misfits{{"world", RequestMisfit::WrongForm},
                       {"test_case", RequestMisfit::Missing},
                       {"parameters", RequestMisfit::WrongForm},
                       {"replay", RequestMisfit::WrongForm},
                       {"buffer_bytes", RequestMisfit::WrongForm},
                       {"a", RequestMisfit::Unknown},
                       {"zeal", RequestMisfit::Unknown}}));
    EXPECT_EQ(refused(",\"request\":\"check\",\"test_cases\":[],\"test_case\":\"asks\""),
              (Misfits{{"world", RequestMisfit::Missing},
                       {"test_cases", RequestMisfit::WrongForm},
                       {"parameters", RequestMisfit::Missing},
                       {"test_case", RequestMisfit::Unknown}}));
    EXPECT_EQ(refused(",\"request\":\"describe\",\"world\":[\"\"],\"parameters\":{}"),
              (Misfits{{"world", RequestMisfit::WrongForm}, {"parameters", RequestMisfit::Unknown}}));
    // Of a kind there is none of, nothing else can be said.
    EXPECT_EQ(refused(",\"request\":\"stop\",\"world\":7"), (Misfits{{"request", RequestMisfit::WrongForm}}));
    EXPECT_EQ(refused(""), (Misfits{{"request", RequestMisfit::Missing}}));
    EXPECT_EQ(refused(",\"request\":[]"), (Misfits{{"request", RequestMisfit::WrongForm}}));
}

/// Whether the member `buffer_bytes` may hold @p value.
bool isACount(const JsonValue &value) {
    try {
        (void)Managed::detail::bytes(value);
        return true;
    } catch (const Managed::detail::WrongForm &) {
        return false;
    }
}

/// Each value that is no form of the member it is given for; and a bound past what the
/// machine counts to, which is as good as none.
TEST(TheRequest, HoldsWhatTheFormOfEachMemberSays) {
    for (const char *bound : {"", "0", "07", "+7", "7 ", "-7", "7.0"}) {
        EXPECT_FALSE(isACount(bound)) << bound;
    }
    EXPECT_FALSE(isACount(JsonNumber{"7"}));
    EXPECT_EQ(Managed::detail::bytes(std::string(40, '9')), std::numeric_limits<std::size_t>::max());
    EXPECT_EQ(Managed::detail::bytes(std::to_string(std::numeric_limits<std::size_t>::max())),
              std::numeric_limits<std::size_t>::max());

    const std::string checks = ",\"request\":\"check\",\"test_cases\":[\"asks\"]";
    for (const char *world : {"\"ptcs\"", "[true]", "[\"\"]", "{}"}) {
        EXPECT_EQ(refused(checks + ",\"parameters\":{},\"world\":" + world),
                  (Misfits{{"world", RequestMisfit::WrongForm}}))
            << world;
    }
    for (const char *parameters :
         {"{\"job\":null}", "{\"job\":7}", "{\"job\":[]}", "{\"job\":{}}", "{\"\":true}", "[]"}) {
        EXPECT_EQ(refused(checks + ",\"world\":[],\"parameters\":" + parameters),
                  (Misfits{{"parameters", RequestMisfit::WrongForm}}))
            << parameters;
    }
}

/// A first line that says no protocol the program speaks is answered in none.
TEST(TheRequest, OfNoProtocolIsNoRequest) {
    const std::vector<std::pair<std::string, std::string>> lines = {
        {"", "the input ended before a request"},
        {"{\"protocol\":\"sce-test-run.v1\"}", "the input ended"},
        {"\xff\n", "not UTF-8"},
        {"describe\n", "the first line is"},
        {"{\"request\":\"describe\"}\n", "names no protocol"},
        {"{\"protocol\":1}\n", "names no protocol"},
        {"[]\n", "names no protocol"},
        {"{\"protocol\":\"sce-test-run.v2\"}\n", "of the protocol 'sce-test-run.v2'"},
        {"{\"protocol\":\"sce-test-run.v1\",\"protocol\":\"sce-test-run.v1\"}\n", "appears twice"},
    };
    for (const auto &[written, why] : lines) {
        try {
            (void)Managed::readRequest(written);
            ADD_FAILURE() << written << " is read: " << why;
        } catch (const Managed::NoProtocol &said) {
            EXPECT_NE(std::string(said.what()).find(why), std::string::npos) << said.what();
        }
    }
}

/// A `stop` is that one member and no more: a line that says something beside it asks
/// for what a run cannot be asked.
TEST(TheRequest, ToStopIsItsOneMember) {
    EXPECT_TRUE(Managed::isStop("{\"request\":\"stop\"}\n"));
    EXPECT_TRUE(Managed::isStop(" { \"request\" : \"stop\" } \r\n"));
    for (const char *other : {"\n", "stop\n", "{}\n", "{\"request\":\"stop\",\"grace\":\"1\"}\n",
                              "{\"protocol\":\"sce-test-run.v1\",\"request\":\"stop\"}\n",
                              "{\"request\":\"describe\"}\n", "{\"request\":true}\n", "\"stop\"\n", "\xff\n"}) {
        EXPECT_FALSE(Managed::isStop(other)) << other;
    }
}

/// The program says who it is: the protocol, its suite, its runtime and the sources
/// that runtime was built from, which a build of this repository always names, so a
/// manager never reads that they are unavailable.
TEST(TheFrame, SaysWhoTheProgramIs) {
    const std::string sources = SCE::sourceDigest();
    EXPECT_EQ(sources.size(), 64u) << sources;
    EXPECT_EQ(sources.find_first_not_of("0123456789abcdef"), std::string::npos) << sources;

    SCE::Test::Suite suite;
    suite.name = "s";
    const std::string rest = "\"generator\":\"" + sources +
                             "\",\"kind\":\"hello\",\"protocols\":[\"sce-test-run.v1\"],\"suite\":{\"name\":\"s\","
                             "\"source_hash\":\"00ff\"";
    EXPECT_EQ(writeCanonical(Frame::hello(suite, "00ff")), "{\"backend\":\"cpp\"," + rest + "}}");
    suite.version = "2.1";
    EXPECT_EQ(writeCanonical(Frame::hello(suite, "00ff")), "{\"backend\":\"cpp\"," + rest + ",\"version\":\"2.1\"}}");
}

/// What a suite asks a person for is said with every word it has for them, and what it
/// has none of is left out.
TEST(TheFrame, SaysWhatASuiteAsksAPersonFor) {
    SCE::Test::ModuleParameter key{"key", ParameterType::Bytes{16}, std::nullopt};
    key.description = "The access key.";
    key.secret = true;
    SCE::Test::Suite suite;
    suite.name = "s";
    suite.features = {{"night", {}}, {"late", {"night"}}};
    suite.moduleParameters = {
        key, SCE::Test::ModuleParameter{"job", ParameterType::Integer::Uint32, SCE::Test::Canonical::text("7")}};
    SCE::Test::Execute execute;
    execute.testCase.name = "asks";
    execute.testCase.description = "It asks.";
    execute.testCase.moduleParameters = {"job"};
    execute.guard = 5;
    suite.executes.push_back(execute);
    EXPECT_EQ(writeCanonical(Frame::suite(suite, {})),
              "{\"features\":[{\"name\":\"night\",\"requires\":[]},{\"name\":\"late\",\"requires\":[\"night\"]}],"
              "\"kind\":\"suite\",\"module_parameters\":["
              "{\"description\":\"The access key.\",\"name\":\"key\",\"secret\":true,"
              "\"type\":{\"base\":\"bytes\",\"bound\":\"16\"}},"
              "{\"default\":\"7\",\"name\":\"job\",\"secret\":false,\"type\":{\"base\":\"uint32\"}}],"
              "\"test_cases\":[{\"description\":\"It asks.\",\"guard_us\":\"5\",\"module_parameters\":[\"job\"],"
              "\"name\":\"asks\",\"selected\":true,\"test_bed_values\":[]}]}");
}

/// Each type a module parameter may have is said with what a person fills it in by:
/// the bound in bytes, or the values an enum has.
TEST(TheFrame, SaysATypeWithWhatHoldsAValueOfIt) {
    const std::vector<std::pair<SCE::Test::ModuleParameterType, std::string>> types = {
        {ParameterType::Bool{}, "{\"base\":\"bool\"}"},
        {ParameterType::Integer::Uint64, "{\"base\":\"uint64\"}"},
        {ParameterType::Text{64}, "{\"base\":\"string\",\"bound\":\"64\"}"},
        {ParameterType::Bytes{16}, "{\"base\":\"bytes\",\"bound\":\"16\"}"},
        {ParameterType::Enum{"mode", {"idle", "active"}},
         "{\"base\":\"enum\",\"name\":\"mode\",\"variants\":[\"idle\",\"active\"]}"},
    };
    for (const auto &[type, said] : types) {
        EXPECT_EQ(writeCanonical(std::visit(Frame::detail::TypeOf{}, type)), said);
    }
}

/// A run on a real clock says the instant of the day it started at; one on a virtual
/// clock has none.
TEST(TheFrame, SaysWhenARealClockStarted) {
    EXPECT_EQ(writeCanonical(Frame::started("asks", SCE::Test::Clock::real(1'700'000'000'000'000))),
              "{\"clock\":\"real\",\"kind\":\"started\",\"test_case\":\"asks\",\"utc_us\":\"1700000000000000\"}");
    EXPECT_EQ(writeCanonical(Frame::started("asks", SCE::Test::Clock::virtualTime())),
              "{\"clock\":\"virtual\",\"kind\":\"started\",\"test_case\":\"asks\"}");
}

/// What an adapter left empty is no member of the frame, whose texts say something: the
/// class stands for the words of it, and a port of no name is none. What it wrote that
/// is no UTF-8 is none of a JSON text either: each such byte stands as the replacement
/// character, and the characters around it as they are.
TEST(TheFrame, SaysAFailureInTextOfItsOwn) {
    Managed::Counts lostOne;
    lostOne.lost = 1;
    const auto said = [&lostOne](std::string port, std::string detail) {
        const SCE::Test::RunFailure failure{SCE::Test::AdapterFailure::AdapterFailed, std::move(port),
                                            std::move(detail)};
        return writeCanonical(Frame::failed(failure, std::nullopt, lostOne));
    };
    const auto expected = [](const std::string &failure) {
        return "{\"crossings\":\"0\",\"failure\":{\"class\":\"adapter-failed\",\"detail\":" + failure +
               "},\"kind\":\"end\",\"lost\":\"1\",\"outcome\":\"failed\",\"records\":\"0\",\"unsent\":\"0\"}";
    };
    EXPECT_EQ(said("", ""), expected("\"adapter-failed\""));
    EXPECT_EQ(said("sut", "caf\xc3\xa9 \xe9t\xc3"),
              expected("\"caf\xc3\xa9 \xef\xbf\xbdt\xef\xbf\xbd\",\"system_port\":\"sut\""));
}

}  // namespace
