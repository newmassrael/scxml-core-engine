// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A test component run from a suite image (docs/adr/0242, D3 and D4), over an
// image written here by hand and the profile's own run of a test case.

#include <gtest/gtest.h>

#include <cstdint>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "saved/SavedJson.h"
#include "test/ImageMachine.h"
#include "test/ImageSuite.h"

namespace {

namespace Image = SCE::Test::Image;
using SCE::Test::Configuration;
using SCE::Test::LogKind;
using SCE::Test::TestCaseResult;
using SCE::Test::TestCaseRun;
using SCE::Test::Verdict;
using ScriptedComponents::TraceAdapter;

constexpr std::uint16_t ABSENT = 0x3FFF;
constexpr std::uint16_t FINAL = 0xC000;

Image::Instr node(Image::Op op, std::vector<Image::Instr> args = {}) {
    Image::Instr out;
    out.op = op;
    out.args = std::move(args);
    return out;
}

Image::Instr integer(std::uint64_t value) {
    Image::Instr out = node(Image::Op::Int);
    out.cls = {2, 32};
    out.number.low = value;
    return out;
}

Image::Instr field(const std::string &name) {
    Image::Instr out = node(Image::Op::Field);
    out.text = name;
    return out;
}

Image::Stmt statement(Image::StmtOp op, const std::string &text = {}) {
    Image::Stmt out;
    out.op = op;
    out.text = text;
    return out;
}

Image::Content content(Image::Stmt each) {
    Image::Content out;
    out.statement = std::move(each);
    return out;
}

Image::Content verdict(std::uint8_t number) {
    Image::Stmt out = statement(Image::StmtOp::SetVerdict);
    out.verdict = number;
    return content(std::move(out));
}

/// A component of two states: `a`, which starts the timer `T` as it is entered
/// and leaves on its expiry, and the final `b`, which passes where the
/// transition's content ran.
Image::Component waiter() {
    Image::Component out;
    out.name = "Waiter";
    out.events = {"sce.test.snapshot"};
    out.states = {{"a", ABSENT, 0, ABSENT}, {"b", ABSENT, 1, FINAL | ABSENT}};
    out.transitions = {{0 | 0x4000, 1}, {ABSENT, 0}};
    out.initial = 1;
    out.bounds = {1, 1, 0, 1, 4};
    out.ceiling = 4;
    out.firstWritten = {0, 1, 1};
    out.triggers = {0, ABSENT};
    out.triggerEvents = {1, 1};
    out.program.variables = {{"v", {integer(1)}, std::nullopt}};
    out.program.states.resize(2);
    out.program.transitions.resize(2);

    Image::Stmt start = statement(Image::StmtOp::StartTimer, "T");
    start.start = Image::TimerStart::Micros;
    start.micros.low = 10;
    out.program.states[0].entry = {{content(std::move(start))}};

    Image::Content ifTaken;
    ifTaken.op = Image::ContentOp::If;
    Image::Instr equal = node(Image::Op::Binary, {field("v"), integer(2)});
    equal.code = 5;
    equal.cls = {2, 32};
    equal.result = {0, 0};
    ifTaken.arms = {{std::move(equal), {verdict(0)}}};
    ifTaken.body = {verdict(2)};
    out.program.states[1].entry = {{ifTaken}};

    out.program.transitions[0].branch = Image::Branch{Image::BranchKind::Timeout, "T", std::nullopt};
    Image::Stmt assign = statement(Image::StmtOp::Assign);
    assign.args = {field("v"), integer(2)};
    out.program.transitions[0].content = {content(std::move(assign))};
    return out;
}

TestCaseResult run(Image::SuiteImage image, const Configuration &configuration) {
    TraceAdapter adapter;
    const auto held = std::make_shared<const Image::SuiteImage>(std::move(image));
    return TestCaseRun(configuration, Image::machines(held), adapter, std::nullopt).run();
}

TEST(SuiteImageMachineTest, TakesItsBranchAndEndsWhereItsDocumentDoes) {
    Image::SuiteImage image;
    image.components = {waiter()};
    Configuration configuration;
    configuration.mtcType = "Waiter";
    configuration.timersOfType = {{"Waiter", {"T"}}};

    const TestCaseResult result = run(std::move(image), configuration);
    EXPECT_EQ(result.verdict, Verdict::Pass);
    EXPECT_EQ(result.endedAt, 10);
}

TEST(SuiteImageMachineTest, CreatesThePtcItsStateInvokesAndRemovesItAsItLeaves) {
    Image::Component mtc = waiter();
    mtc.invocations = {{0, "helper"}};

    Image::Component helper;
    helper.name = "Helper";
    helper.states = {{"idle", ABSENT, 0, ABSENT}};
    helper.transitions = {{ABSENT, 0}};
    helper.initial = 0;
    helper.bounds = {1, 1, 0, 1, 4};
    helper.ceiling = 4;
    helper.firstWritten = {0, 0};
    helper.triggers = {ABSENT};
    helper.program.states.resize(1);
    helper.program.transitions.resize(1);
    helper.program.states[0].entry = {{verdict(1)}};

    Image::SuiteImage image;
    image.components = {mtc, helper};
    Configuration configuration;
    configuration.mtcType = "Waiter";
    configuration.ptcTypes.emplace("helper", "Helper");
    configuration.timersOfType = {{"Waiter", {"T"}}};

    const TestCaseResult result = run(std::move(image), configuration);
    EXPECT_EQ(result.verdict, Verdict::Inconclusive);
    bool removed = false;
    for (const auto &record : result.log) {
        removed = removed || (record.component == "helper" && record.kind == LogKind::Kill);
    }
    EXPECT_TRUE(removed);
}

TEST(SuiteImageSuiteTest, SelectsByTheFeaturesOfTheImage) {
    Image::SuiteImage image;
    Image::Suite suite;
    suite.features = {{"x", {}}, {"y", {}}};
    Image::Selection x;
    x.feature = 0;
    Image::Selection y;
    y.feature = 1;
    Image::Selection both;
    both.kind = 1;
    both.parts = {x, y};
    Image::Selection either;
    either.kind = 2;
    either.parts = {x, y};
    suite.executes = {{0, std::nullopt, std::nullopt, both},
                      {0, std::nullopt, std::nullopt, either},
                      {0, std::nullopt, std::nullopt, std::nullopt}};
    image.suite = suite;
    const auto held = std::make_shared<const Image::SuiteImage>(std::move(image));

    const SCE::Test::Features one{"x"};
    const SCE::Test::Features two{"x", "y"};
    EXPECT_FALSE(Image::selectionOf(held, 0)(one));
    EXPECT_TRUE(Image::selectionOf(held, 0)(two));
    EXPECT_TRUE(Image::selectionOf(held, 1)(one));
    EXPECT_FALSE(Image::selectionOf(held, 1)({}));
    EXPECT_FALSE(Image::selectionOf(held, 2)) << "an execution with no selection has none";
}

TEST(SuiteImageSuiteTest, ReadsAnInputByTheSystemPortsOfTheImage) {
    Image::SuiteImage image;
    Image::Type number;
    number.kind = Image::TypeKind::Int;
    number.integer = {32, false};
    Image::Type record;
    record.kind = Image::TypeKind::Record;
    record.name = "reply";
    record.fields = {{"n", 0}};
    image.types = {number, record};
    Image::Configuration configuration;
    Image::SystemPort port;
    port.id = "sut";
    port.inputs = {{"reply", "job.reply", 1}};
    configuration.systemPorts = {port};
    image.configurations = {configuration};
    const auto held = std::make_shared<const Image::SuiteImage>(std::move(image));

    const SCE::Test::InputReader read = Image::inputsOf(held, 0);
    const SCE::Test::TracePayload payload{SCE::Saved::parseJson(R"({"n":"7"})")};
    const auto crossing = read("sut", "reply", payload);
    const auto &message = std::get<SCE::Test::Message>(crossing);
    EXPECT_EQ(message.event, "job.reply");
    EXPECT_EQ(message.value.typeName(), "reply");
    EXPECT_EQ(SCE::Saved::writeCanonical(message.value.canonical()), R"({"n":"7"})");
    EXPECT_THROW(read("sut", "other", payload), SCE::Test::TraceRefusal);
    EXPECT_THROW(read("none", "reply", payload), SCE::Test::TraceRefusal);
}

}  // namespace
