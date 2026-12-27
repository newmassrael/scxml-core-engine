// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a caller of a run sees of it beside its result: the recorder, a system
// adapter that records what crosses another (docs/adr/0102, section 3;
// test/Recorder.h), and the sink that is handed each record of the test log as
// the run writes it (docs/SCE_TEST_PROFILE.md §12.5;
// TestCaseRun::withRecordSink()). The twins are the Rust runtime's tests of
// backends/rust/runtime/src/test/recorder.rs and the module `the_record_sink` of
// backends/rust/runtime/tests/a_test_case_runs_as_the_test_profile_says.rs.

#include <gtest/gtest.h>

#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "test/Canonical.h"
#include "test/Failure.h"
#include "test/Recorder.h"
#include "test/TestCaseRun.h"
#include "test/Trace.h"

namespace {

using SCE::Test::AdapterFailure;
using SCE::Test::Clock;
using SCE::Test::ComponentContext;
using SCE::Test::ComponentMachine;
using SCE::Test::Crossing;
using SCE::Test::EncodedMessage;
using SCE::Test::Instant;
using SCE::Test::LogKind;
using SCE::Test::Message;
using SCE::Test::Record;
using SCE::Test::Recorded;
using SCE::Test::RecordingAdapter;
using SCE::Test::SystemAdapter;
using SCE::Test::TestCaseResult;
using SCE::Test::TestCaseRun;
using SCE::Test::TestLogRecord;
using SCE::Test::TestSystemFailure;
using SCE::Test::Trace;
using SCE::Test::Verdict;

using ScriptedComponents::askingTheSut;
using ScriptedComponents::asksTheSut;
using ScriptedComponents::kinds;
using ScriptedComponents::Machines;
using ScriptedComponents::mapped;
using ScriptedComponents::message;
using ScriptedComponents::mtcAndEcho;
using ScriptedComponents::Scripted;
using ScriptedComponents::TraceAdapter;

using Inputs = std::vector<std::pair<std::string, Crossing>>;
using Names = std::vector<std::string>;

/// A message of the event schema `reading`, whose value is a count.
Message reading(std::uint32_t count) {
    return Message{"reading", SCE::Test::messageValue(count, "reading", [](const std::uint32_t &held) {
                       return SCE::Test::Canonical::integer(held);
                   })};
}

/// The octets of a message of the codec type `frame`.
EncodedMessage frame(std::vector<std::uint8_t> octets) {
    return EncodedMessage{"frame", std::move(octets)};
}

// ── The recorder (docs/adr/0102, section 3) ─────────────────────────

/// The adapter a recorder wraps: it hands the run its inputs at their instants and
/// keeps what it is sent, but for what is sent to the system port `lost`, which it
/// cannot take. Its close fails.
class Played : public SystemAdapter {
public:
    struct Input {
        Instant at;
        std::string systemPort;
        Crossing crossing;
    };

    Played(std::vector<Input> inputs, Names &sent) : inputs_(std::move(inputs)), sent_(sent) {}

    Clock start() override {
        return Clock::virtualTime();
    }

    void send(const std::string &systemPort, const Crossing &crossing, Instant) override {
        if (systemPort == "lost") {
            throw TestSystemFailure(AdapterFailure::AdapterFailed, "the link of the port is gone").on(systemPort);
        }
        sent_.push_back(systemPort + " " + SCE::Test::typeNameOf(crossing));
    }

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        if (inputs_.empty()) {
            return std::nullopt;
        }
        return inputs_.front().at;
    }

    Inputs takeInputsDue(Instant now) override {
        Inputs due;
        while (!inputs_.empty() && inputs_.front().at <= now) {
            due.emplace_back(inputs_.front().systemPort, inputs_.front().crossing);
            inputs_.erase(inputs_.begin());
        }
        return due;
    }

    void close() override {
        throw TestSystemFailure(AdapterFailure::AdapterFailed, "nothing it played was kept");
    }

private:
    std::vector<Input> inputs_;
    Names &sent_;
};

/// The recorder hands the run what the adapter it wraps gives, at the instant the
/// run takes it, and records it as it crossed: the value of an event schema and the
/// octets of a codec type. What the run sends reaches the wrapped adapter and is
/// recorded as it crossed.
TEST(TheRecorder, RecordsWhatCrossesAsItCrossed) {
    Names sent;
    RecordingAdapter recorder(std::make_unique<Played>(
        std::vector<Played::Input>{{5, "sut", reading(3)}, {5, "sut", frame({0xAA, 0xBB})}, {9, "sut", reading(300)}},
        sent));
    const Record record = recorder.record();
    EXPECT_TRUE(recorder.start() == Clock::virtualTime());
    EXPECT_EQ(recorder.nextInput(std::nullopt), Instant{5});
    EXPECT_EQ(recorder.takeInputsDue(6).size(), 2u) << "both inputs due by 6 are handed on";
    EXPECT_EQ(recorder.nextInput(std::nullopt), Instant{9});
    recorder.send("sut", frame({0x01}), 7);
    recorder.send("other", reading(4), 8);
    EXPECT_EQ(recorder.takeInputsDue(9).size(), 1u);
    EXPECT_FALSE(recorder.nextInput(std::nullopt).has_value());
    EXPECT_EQ(sent, (Names{"sut frame", "other reading"})) << "each send reaches the wrapped adapter";
    const std::string text = record->trace("suite", "case").canonicalText();
    EXPECT_EQ(text, "{\"inputs\":["
                    "{\"at\":\"6\",\"port\":\"sut\",\"type\":\"reading\",\"value\":\"3\"},"
                    "{\"at\":\"6\",\"octets\":\"AABB\",\"port\":\"sut\",\"type\":\"frame\"},"
                    "{\"at\":\"9\",\"port\":\"sut\",\"type\":\"reading\",\"value\":\"300\"}"
                    "],\"outputs\":["
                    "{\"at\":\"7\",\"octets\":\"01\",\"port\":\"sut\",\"type\":\"frame\"},"
                    "{\"at\":\"8\",\"port\":\"other\",\"type\":\"reading\",\"value\":\"4\"}"
                    "],\"schema\":\"sce-test-trace.v1\",\"suite\":\"suite\",\"test_case\":\"case\"}");
    EXPECT_EQ(Trace::parse(text).canonicalText(), text) << "a record is a trace its reader reads back";
}

/// docs/adr/0247, D8: an output the wrapped adapter failed to take has not crossed,
/// so it is not recorded, and one it took is, whatever became of the others. The
/// run is answered as the adapter answered, its close too.
TEST(TheRecorder, AnOutputTheAdapterDidNotTakeIsNotRecorded) {
    Names sent;
    RecordingAdapter recorder(std::make_unique<Played>(std::vector<Played::Input>{}, sent));
    const Record record = recorder.record();
    recorder.send("sut", reading(1), 3);
    EXPECT_THROW(recorder.send("lost", reading(2), 4), TestSystemFailure);
    ASSERT_EQ(record->outputs.size(), 1u);
    EXPECT_EQ(record->outputs[0].port, "sut");
    EXPECT_EQ(record->outputs[0].at, 3);
    EXPECT_THROW(recorder.close(), TestSystemFailure);
}

/// A run that crosses nothing is recorded as a trace with no input and no output,
/// which says no output was sent.
TEST(TheRecorder, ARunThatCrossesNothingRecordsEmptyLists) {
    const Trace trace = Recorded{}.trace("suite", "case");
    EXPECT_TRUE(trace.inputs.empty());
    ASSERT_TRUE(trace.outputs.has_value());
    EXPECT_TRUE(trace.outputs->empty());
    EXPECT_NE(trace.canonicalText().find("\"outputs\":[]"), std::string::npos);
}

// ── The sink of the test log (docs/SCE_TEST_PROFILE.md §12.5) ───────

/// The canonical log of @p result with the records @p records in place of its own.
std::string logOf(TestCaseResult result, const std::vector<TestLogRecord> &records) {
    result.records = records;
    return result.canonicalLog("suite", "case");
}

/// The sink is given each record of the result once, in the result's order, and the
/// result is the one a run without a sink gives.
TEST(TheRecordSink, IsGivenTheRecordsOfTheResultInTheirOrder) {
    std::vector<TestLogRecord> given;
    TraceAdapter adapter({{500, "sut", "pong"}});
    const TestCaseResult result =
        TestCaseRun(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt)
            .withRecordSink([&given](const TestLogRecord &record) { given.push_back(record); })
            .run();
    EXPECT_EQ(result.verdict, Verdict::Pass);
    const std::string told = logOf(result, result.records);
    EXPECT_EQ(logOf(result, given), told);
    TraceAdapter again({{500, "sut", "pong"}});
    const TestCaseResult untold = TestCaseRun(askingTheSut(), asksTheSut().factory(), again, std::nullopt).run();
    EXPECT_EQ(logOf(untold, untold.records), told);
}

/// The system under test that never answers, and notes what the sink holds when the
/// run asks it for its next input.
class Watching : public TraceAdapter {
public:
    explicit Watching(const std::vector<TestLogRecord> &given) : given_(given) {}

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        for (const std::string &kind : kinds(given_)) {
            held.push_back(kind);
        }
        return std::nullopt;
    }

    Names held;

private:
    const std::vector<TestLogRecord> &given_;
};

/// The sink is given a record as it is written and not when the run ends: while the
/// run waits for an input, it holds what the MTC's start wrote.
TEST(TheRecordSink, HoldsWhatWasWrittenWhileTheRunAsksForItsNextInput) {
    std::vector<TestLogRecord> given;
    Watching adapter(given);
    const TestCaseResult result =
        TestCaseRun(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt)
            .withRecordSink([&given](const TestLogRecord &record) { given.push_back(record); })
            .run();
    EXPECT_EQ(result.verdict, Verdict::Fail) << "nothing answered in time";
    EXPECT_EQ(adapter.held, (Names{"test-case-started", "component-created", "message-sent", "timer-started"}));
}

/// The system under test that plays a trace, and notes each message it is sent and
/// each it hands the run in the list the sink notes its records in.
class Noting : public TraceAdapter {
public:
    Noting(std::vector<Input> trace, Names &notes) : TraceAdapter(std::move(trace)), notes_(notes) {}

    void send(const std::string &systemPort, const Crossing &crossing, Instant now) override {
        notes_.push_back("sent to " + systemPort);
        TraceAdapter::send(systemPort, crossing, now);
    }

    Inputs takeInputsDue(Instant now) override {
        Inputs due = TraceAdapter::takeInputsDue(now);
        for (const auto &input : due) {
            notes_.push_back("taken from " + input.first);
        }
        return due;
    }

private:
    Names &notes_;
};

/// Where a message's record stands to the adapter's call of it: the record of a
/// send right before the call, and the records of the inputs of one answer right
/// after it, one for each in the answer's order. This is what lets a caller go from
/// the n-th record of a port to the n-th message.
TEST(TheRecordSink, AMessageRecordStandsBesideTheAdaptersCallOfTheMessage) {
    Machines machines;
    machines.types["Asker"] = {[](ComponentContext &context, Scripted &) { context.send("p", message("ping")); },
                               [](ComponentContext &context, Scripted &self) {
                                   if (context.snapshotOf("p") == nullptr) {
                                       return;
                                   }
                                   const bool answered = context.snapshotOf("p")->event == "pong";
                                   context.receive("p");
                                   if (answered) {
                                       context.send("p", message("thanks"));
                                   } else {
                                       self.end();
                                   }
                               }};
    Names notes;
    Noting adapter({{500, "sut", "pong"}, {500, "sut", "bye"}}, notes);
    (void)TestCaseRun(mapped("Asker"), machines.factory(), adapter, std::nullopt)
        .withRecordSink(
            [&notes](const TestLogRecord &record) { notes.emplace_back(SCE::Test::testLogKind(record.event)); })
        .run();
    EXPECT_EQ(notes, (Names{"test-case-started", "component-created", "message-sent", "sent to sut", "taken from sut",
                            "taken from sut", "message-detected", "message-detected", "message-received",
                            "message-sent", "sent to sut", "message-received", "component-done", "test-case-ended"}));
}

/// A machine that writes a record as it is destroyed, through the context it keeps.
class Leaving : public ComponentMachine {
public:
    explicit Leaving(Names &left) : left_(left) {}

    ~Leaving() override {
        if (context_ != nullptr) {
            context_->log("destroyed");
            left_.push_back(context_->name());
        }
    }

    void start(ComponentContext &context) override {
        context_ = &context;
        if (context.name() == "mtc") {
            context.create("echo");
        }
    }

    void deliverSnapshot() override {}

    bool terminated() const override {
        return context_ != nullptr && context_->name() == "mtc";
    }

private:
    Names &left_;
    ComponentContext *context_ = nullptr;
};

/// The machines are destroyed before the run returns, and what one writes then is in
/// neither log, and the sink is not given it.
TEST(TheRecordSink, IsNotGivenWhatAMachineWritesAsItIsDestroyed) {
    Names left;
    std::vector<TestLogRecord> given;
    TraceAdapter adapter;
    const auto factory = [&left](const std::string &) -> std::unique_ptr<ComponentMachine> {
        return std::make_unique<Leaving>(left);
    };
    const TestCaseResult result =
        TestCaseRun(mtcAndEcho(), factory, adapter, std::nullopt)
            .withRecordSink([&given](const TestLogRecord &record) { given.push_back(record); })
            .run();
    EXPECT_EQ(left.size(), 2u) << "both machines are gone";
    EXPECT_EQ(logOf(result, given), logOf(result, result.records));
    EXPECT_EQ(kinds(given).back(), "test-case-ended");
    for (const auto &line : result.log) {
        EXPECT_NE(line.kind, LogKind::Log);
    }
}

/// The system under test that says how often it was asked and closed.
class Counting : public TraceAdapter {
public:
    Inputs takeInputsDue(Instant now) override {
        ++asked;
        return TraceAdapter::takeInputsDue(now);
    }

    void close() override {
        ++closed;
    }

    int asked = 0;
    int closed = 0;
};

/// What the sink throws leaves the run by its caller, whichever record it was
/// handed, the last among them; the sink is told no more, no component sees it, and
/// the adapter is not closed.
TEST(TheRecordSink, WhatItThrowsLeavesTheRunByItsCaller) {
    for (const char *at : {"test-case-started", "message-sent", "test-case-ended"}) {
        Names given;
        Counting adapter;
        TestCaseRun run(askingTheSut(), asksTheSut().factory(), adapter, std::nullopt);
        run.withRecordSink([&given, at](const TestLogRecord &record) {
            given.emplace_back(SCE::Test::testLogKind(record.event));
            if (given.back() == at) {
                throw std::out_of_range("the caller's own");
            }
        });
        EXPECT_THROW((void)run.run(), std::out_of_range) << at;
        EXPECT_EQ(given.back(), at) << "the sink was told more";
        EXPECT_EQ(adapter.closed, 0) << at;
        EXPECT_EQ(adapter.asked > 0, given.back() == "test-case-ended") << at;
    }
}

}  // namespace
