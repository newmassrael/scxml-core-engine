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
#include "test/ImageMachine.h"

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
    out.program.variables = {{"v", {integer(1)}}};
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

}  // namespace
