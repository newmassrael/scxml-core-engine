// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The suite a run reads from a suite image (docs/adr/0242, D4), and the
// messages of a record whose C++ type the host names (docs/adr/0247, D6), over
// an image written here by hand.

#include <gtest/gtest.h>

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "test/ImageSuite.h"

namespace {

namespace Image = SCE::Test::Image;
namespace Canonical = SCE::Test::Canonical;
using SCE::Saved::JsonValue;
using SCE::Test::Crossing;
using SCE::Test::Instant;
using SCE::Test::TestCaseResult;
using SCE::Test::TestCaseRun;
using SCE::Test::Verdict;

constexpr std::uint16_t ABSENT = 0x3FFF;
constexpr std::uint16_t FINAL = 0xC000;

/// The types a host names for the records of the image below.
struct Request {
    std::uint32_t n = 0;
};

struct Reply {
    std::uint32_t n = 0;
};

template <typename Record> JsonValue writeRecord(const Record &value) {
    return Canonical::record({{"n", Canonical::integer(static_cast<std::uint64_t>(value.n))}});
}

template <typename Record> Record readRecord(const JsonValue &value) {
    return Record{static_cast<std::uint32_t>(std::stoul(value.asObject().get("n")->asString()))};
}

Image::HostRecords hosts() {
    return {{"request", Image::hostRecord<Request>("request", &readRecord<Request>, &writeRecord<Request>)},
            {"reply", Image::hostRecord<Reply>("reply", &readRecord<Reply>, &writeRecord<Reply>)}};
}

Image::Instr node(Image::Op op, std::vector<Image::Instr> args = {}) {
    Image::Instr out;
    out.op = op;
    out.args = std::move(args);
    return out;
}

Image::Instr integer(std::uint64_t value) {
    Image::Instr out = node(Image::Op::Int);
    out.cls = {1, 32};
    out.number.low = value;
    return out;
}

Image::Instr named(Image::Op op, const std::string &name, std::vector<Image::Instr> args = {}) {
    Image::Instr out = node(op, std::move(args));
    out.text = name;
    return out;
}

Image::Instr equals(Image::Instr left, Image::Instr right) {
    Image::Instr out = node(Image::Op::Binary, {std::move(left), std::move(right)});
    out.code = 5;
    out.cls = {1, 32};
    out.result = {0, 0};
    return out;
}

Image::Content verdict(std::uint8_t number) {
    Image::Content out;
    out.statement.op = Image::StmtOp::SetVerdict;
    out.statement.verdict = number;
    return out;
}

/// A component that sends a request on `p` as it starts and passes where the
/// reply it takes there carries 7.
Image::Component asker() {
    Image::Component out;
    out.name = "Asker";
    out.events = {"sce.test.snapshot"};
    out.states = {{"a", ABSENT, 0, ABSENT}, {"b", ABSENT, 1, FINAL | ABSENT}};
    out.transitions = {{0 | 0x4000, 1}, {ABSENT, 0}};
    out.initial = 1;
    out.bounds = {1, 1, 0, 1, 4};
    out.ceiling = 4;
    out.firstWritten = {0, 1, 1};
    out.triggers = {0, ABSENT};
    out.triggerEvents = {1, 1};
    out.program.variables = {{"v", {integer(0)}, std::nullopt}};
    out.program.states.resize(2);
    out.program.transitions.resize(2);

    Image::Content send;
    send.op = Image::ContentOp::Send;
    send.port = "p";
    send.message = {"Ask", "job.request", {}};
    out.program.states[0].entry = {{send}};

    Image::Content judged;
    judged.op = Image::ContentOp::If;
    judged.arms = {{equals(named(Image::Op::Field, "v"), integer(7)), {verdict(0)}}};
    judged.body = {verdict(2)};
    out.program.states[1].entry = {{judged}};

    out.program.transitions[0].branch = Image::Branch{
        Image::BranchKind::Receive, "p", Image::TemplateRef{"Answer", "Answer", "job.reply", {}, std::nullopt}};
    Image::Content keep;
    keep.statement.op = Image::StmtOp::Assign;
    keep.statement.args = {named(Image::Op::Field, "v"), named(Image::Op::Member, "n", {node(Image::Op::Payload)})};
    out.program.transitions[0].content = {keep};
    return out;
}

/// The image of one test case of asker(), its request's value 5, with a suite
/// of one execution.
Image::SuiteImage askedImage() {
    Image::SuiteImage image;
    image.documents = "dd";

    Image::Type number;
    number.kind = Image::TypeKind::Int;
    number.integer = {32, false};
    Image::Type request;
    request.kind = Image::TypeKind::Record;
    request.name = "request";
    request.fields = {{"n", 0}};
    Image::Type reply = request;
    reply.name = "reply";
    image.types = {number, request, reply};
    image.components = {asker()};

    Image::Template ask;
    ask.name = "Ask";
    ask.type = 1;
    Image::Instr made = node(Image::Op::Record, {integer(5)});
    made.names = {"n"};
    ask.value = {std::move(made)};
    Image::Template answer;
    answer.name = "Answer";
    answer.type = 2;
    answer.matcher.op = Image::MatcherOp::Compare;
    answer.matcher.operands = {named(Image::Op::Member, "n", {node(Image::Op::Subject)}), integer(7)};
    image.templates = {ask, answer};

    Image::Configuration configuration;
    configuration.name = "Asking";
    configuration.componentTypes = {{0, {"p"}, {{"p", 4}}, {}}};
    configuration.mappings = {{{"mtc", "p"}, "sut"}};
    configuration.moduleParameters = {"limit"};
    Image::SystemPort port;
    port.id = "sut";
    port.inputs = {{"reply", "job.reply", 2}};
    port.outputs = {{"request", "job.request", 1}};
    Image::Value fixed;
    fixed.kind = Image::ValueKind::Integer;
    fixed.number.low = 9;
    port.parameters = {{"from", 0, "limit", std::nullopt}, {"fixed", 0, std::nullopt, fixed}};
    configuration.systemPorts = {port};
    image.configurations = {configuration};
    image.testCases = {{"Asks", std::string("asks and is answered"), 0}};

    Image::Suite suite;
    suite.name = "Suite";
    suite.version = "2";
    suite.features = {{"x", {}}, {"y", {"x"}}};
    Image::Value byDefault;
    byDefault.kind = Image::ValueKind::Integer;
    byDefault.number.low = 3;
    suite.parameters = {{"limit", 0, byDefault, std::nullopt, true}};
    suite.executes = {{0, 50, 8, std::nullopt}};
    image.suite = std::move(suite);
    return image;
}

/// A system under test that answers the request with a reply of 7, and keeps
/// what it was sent.
class Answers : public SCE::Test::SystemAdapter {
public:
    explicit Answers(Crossing reply) : reply_(std::move(reply)) {}

    SCE::Test::Clock start() override {
        return SCE::Test::Clock::virtualTime();
    }

    void send(const std::string &, const Crossing &crossing, Instant) override {
        sent.push_back(std::get<SCE::Test::Message>(crossing).value);
        due_ = true;
    }

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        return due_ ? std::optional<Instant>(0) : std::nullopt;
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant) override {
        if (!due_) {
            return {};
        }
        due_ = false;
        return {{"sut", reply_}};
    }

    void close() override {}

    std::vector<SCE::Test::MessageValue> sent;

private:
    Crossing reply_;
    bool due_ = false;
};

TEST(SuiteImageBindingTest, CarriesTheHostsTypesAcrossTheSystemAdapter) {
    const auto held = std::make_shared<const Image::SuiteImage>(askedImage());
    const Image::HostRecords records = hosts();
    const auto bound = Image::bindRecords(*held, 0, records);
    const SCE::Test::InputReader input = Image::inputsOf(held, 0, bound);
    const SCE::Test::TracePayload payload{SCE::Saved::parseJson(R"({"n":"7"})")};
    const Crossing reply = input("sut", "reply", payload);
    ASSERT_NE(std::get<SCE::Test::Message>(reply).value.as<Reply>(), nullptr);

    Answers adapter(reply);
    const TestCaseResult result =
        TestCaseRun(Image::configurationOf(*held, 0, records), Image::machines(held, bound), adapter, std::nullopt)
            .run();

    EXPECT_EQ(result.verdict, Verdict::Pass);
    ASSERT_EQ(adapter.sent.size(), 1U);
    const Request *request = adapter.sent.front().as<Request>();
    ASSERT_NE(request, nullptr);
    EXPECT_EQ(request->n, 5U);
}

TEST(SuiteImageBindingTest, CarriesTheImagesValuesWhereNoHostNamesThem) {
    const auto held = std::make_shared<const Image::SuiteImage>(askedImage());
    const SCE::Test::InputReader input = Image::inputsOf(held, 0);
    const SCE::Test::TracePayload payload{SCE::Saved::parseJson(R"({"n":"7"})")};

    Answers adapter(input("sut", "reply", payload));
    const TestCaseResult result =
        TestCaseRun(Image::configurationOf(*held, 0), Image::machines(held), adapter, std::nullopt).run();

    EXPECT_EQ(result.verdict, Verdict::Pass);
    ASSERT_EQ(adapter.sent.size(), 1U);
    EXPECT_EQ(adapter.sent.front().as<Request>(), nullptr);
    EXPECT_EQ(SCE::Saved::writeCanonical(adapter.sent.front().canonical()), R"({"n":"5"})");
}

TEST(SuiteImageBindingTest, ReadsTheSuiteItsTestCaseAndItsConfiguration) {
    const auto held = std::make_shared<const Image::SuiteImage>(askedImage());
    const SCE::Test::Suite suite = Image::suiteOf(held, {{"Asking", hosts()}});

    EXPECT_EQ(suite.name, "Suite");
    EXPECT_EQ(suite.version, std::optional<std::string>("2"));
    EXPECT_EQ(suite.sourceHash, std::optional<std::string>("dd"));
    ASSERT_EQ(suite.features.size(), 2U);
    EXPECT_EQ(suite.features[1].required, std::vector<std::string>{"x"});
    ASSERT_EQ(suite.moduleParameters.size(), 1U);
    EXPECT_TRUE(suite.moduleParameters[0].secret);
    ASSERT_EQ(suite.executes.size(), 1U);
    const SCE::Test::Execute &execute = suite.executes[0];
    EXPECT_EQ(execute.guard, std::optional<SCE::Test::Duration>(50));
    EXPECT_EQ(execute.maxRounds, std::optional<std::uint32_t>(8));
    EXPECT_FALSE(execute.selection);
    EXPECT_EQ(execute.testCase.name, "Asks");
    EXPECT_EQ(execute.testCase.description, std::optional<std::string>("asks and is answered"));
    EXPECT_EQ(execute.testCase.moduleParameters, std::vector<std::string>{"limit"});

    const SCE::Test::Configuration &configuration = execute.testCase.configuration;
    EXPECT_EQ(configuration.mtcType, "Asker");
    EXPECT_EQ(configuration.portsOfType.at("Asker"), std::vector<std::string>{"p"});
    EXPECT_EQ(configuration.capacitiesOfType.at("Asker").at("p"), 4U);
    EXPECT_EQ(configuration.timersOfType.count("Asker"), 0U);
    ASSERT_EQ(configuration.systemPorts.size(), 1U);
    const SCE::Test::SystemPort &port = configuration.systemPorts[0];
    ASSERT_EQ(port.inputs.size(), 1U);
    EXPECT_TRUE(port.inputs[0].holds(hosts().at("reply").make(SCE::Saved::parseJson(R"({"n":"1"})"))));
    EXPECT_EQ(port.moduleParameters(), std::vector<std::string>{"limit"});
    ASSERT_EQ(port.mapParams.size(), 2U);
    const auto *fixed = std::get_if<SCE::Test::FixedValue>(&port.mapParams[1].given);
    ASSERT_NE(fixed, nullptr);
    EXPECT_EQ(SCE::Saved::writeCanonical(fixed->value), SCE::Saved::writeCanonical(SCE::Saved::savedWriteUint32(9)));

    const SCE::Test::ModuleParameters given = suite.judged({}, {});
    EXPECT_EQ(SCE::Saved::writeCanonical(given.of("limit")),
              SCE::Saved::writeCanonical(SCE::Saved::savedWriteUint32(3)));
}

TEST(SuiteImageBindingTest, RefusesTwoRecordsOfOneNameAndAnImageWithNoSuite) {
    Image::SuiteImage image = askedImage();
    image.suite.reset();
    Image::Type other = image.types[2];
    other.fields.clear();
    image.types.push_back(other);
    image.configurations[0].systemPorts[0].outputs.push_back({"reply", "job.reply", 3});
    const auto held = std::make_shared<const Image::SuiteImage>(std::move(image));

    EXPECT_THROW(Image::bindRecords(*held, 0, hosts()), Image::ImageError);
    EXPECT_THROW(Image::suiteOf(held), Image::ImageError);
}

}  // namespace
