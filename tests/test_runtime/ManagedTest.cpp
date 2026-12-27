// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The exchange of a test manager and the program of a suite (docs/adr/0247;
// test/Managed.h): a manager and the program it runs in one process, over streams of
// its own, with a suite written by hand and an adapter that does what each case is of.
// The twins are the Rust runtime's tests of backends/rust/runtime/src/test/managed.rs.
// The requests and the frames are in ManagedRequestTest.cpp, and what waits for the
// manager in ManagedOutletTest.cpp.

#include <gtest/gtest.h>

#include <chrono>
#include <condition_variable>
#include <deque>
#include <fstream>
#include <future>
#include <memory>
#include <mutex>
#include <optional>
#include <sstream>
#include <stdexcept>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

#include "ScriptedComponents.h"
#include "saved/SavedJson.h"
#include "test/Clock.h"
#include "test/Crossing.h"
#include "test/Failure.h"
#include "test/Managed.h"
#include "test/ModuleParameters.h"
#include "test/Stop.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"

#ifndef SCE_PROJECT_ROOT
#define SCE_PROJECT_ROOT "."
#endif

namespace {

namespace Managed = SCE::Test::Managed;
using SCE::Saved::JsonValue;
using SCE::Test::AdapterFactory;
using SCE::Test::AdapterFailure;
using SCE::Test::Clock;
using SCE::Test::Crossing;
using SCE::Test::Execute;
using SCE::Test::Features;
using SCE::Test::Instant;
using SCE::Test::Stop;
using SCE::Test::Suite;
using SCE::Test::SystemAdapter;
using SCE::Test::TestBed;
using SCE::Test::TestSystemFailure;

using Names = std::vector<std::string>;

/// How long a test waits for what is to come before it says it did not.
constexpr std::chrono::seconds AT_MOST{30};

/// The JSON document in the file of the repository @p path names.
JsonValue schemaOf(const std::string &path) {
    std::ifstream in(std::string(SCE_PROJECT_ROOT) + "/" + path);
    EXPECT_TRUE(in.is_open()) << "not readable: " << path;
    std::ostringstream buffer;
    buffer << in.rdbuf();
    return SCE::Saved::parseJson(buffer.str());
}

/// The text at @p members of @p value, each a member of the one before; empty, and a
/// failure, where there is none.
std::string text(const JsonValue &value, const Names &members) {
    const JsonValue *held = &value;
    for (const std::string &member : members) {
        held = held->isObject() ? held->asObject().get(member) : nullptr;
        if (held == nullptr) {
            ADD_FAILURE() << "there is no member '" << member << "' in " << SCE::Saved::writeCanonical(value);
            return "";
        }
    }
    if (!held->isString()) {
        ADD_FAILURE() << "no text at '" << members.back() << "' of " << SCE::Saved::writeCanonical(value);
        return "";
    }
    return held->asString();
}

/// Each wire schema says the status this runtime states of it, and that a request is of
/// the protocol the program speaks.
TEST(TheSchemasOfAManagedRun, DeclareTheirStatus) {
    const JsonValue frames = schemaOf("schemas/sce-test-run-frame.v1.schema.json");
    const JsonValue requests = schemaOf("schemas/sce-test-run-request.v1.schema.json");
    EXPECT_EQ(text(frames, {"x-sce-schema-status"}), Managed::TEST_RUN_FRAME_SCHEMA_STATUS)
        << "SCE_WIRE_CONTRACTS.md requires one commit to move both";
    EXPECT_EQ(text(requests, {"x-sce-schema-status"}), Managed::TEST_RUN_REQUEST_SCHEMA_STATUS)
        << "SCE_WIRE_CONTRACTS.md requires one commit to move both";
    EXPECT_NE(
        SCE::Saved::writeCanonical(requests).find("\"const\":\"" + std::string(Managed::TEST_RUN_PROTOCOL) + "\""),
        std::string::npos);
}

// ── A manager in this process ───────────────────────────────────────

/// Lines on their way from one side to the other. Either side may end it.
class Way {
public:
    /// Hands @p line over; false where the way has ended.
    bool put(std::string line) {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            if (ended_) {
                return false;
            }
            lines_.push_back(std::move(line));
        }
        changed_.notify_all();
        return true;
    }

    /// The next line, however long it takes; none once the way has ended and every line
    /// of it was taken.
    std::optional<std::string> take() {
        std::unique_lock<std::mutex> lock(mutex_);
        changed_.wait(lock, [this] { return ended_ || !lines_.empty(); });
        if (lines_.empty()) {
            return std::nullopt;
        }
        std::string line = std::move(lines_.front());
        lines_.pop_front();
        return line;
    }

    void end() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            ended_ = true;
        }
        changed_.notify_all();
    }

private:
    std::mutex mutex_;
    std::condition_variable changed_;
    std::deque<std::string> lines_;
    bool ended_ = false;
};

/// What the manager writes, as the program reads it: each line as it was written, and
/// the end once the manager writes no more.
class Input : public Managed::Input {
public:
    explicit Input(std::shared_ptr<Way> from) : from_(std::move(from)) {}

    std::string line() override {
        return from_->take().value_or("");
    }

    void drain() override {
        while (from_->take()) {
        }
    }

private:
    std::shared_ptr<Way> from_;
};

/// What the program writes, as the manager reads it.
class Output : public Managed::Output {
public:
    explicit Output(std::shared_ptr<Way> to) : to_(std::move(to)) {}

    ~Output() override {
        to_->end();
    }

    void write(const std::string &line) override {
        if (!to_->put(line)) {
            throw Managed::NotWritten("nobody reads it");
        }
    }

private:
    std::shared_ptr<Way> to_;
};

/// What a manager is told of a request: every frame after `hello`, and the status of the
/// program.
struct Answer {
    std::vector<JsonValue> frames;
    int status = -1;
};

/// A manager, and the program it runs on a thread of this process.
class Manager {
public:
    /// A manager that has started the program of @p suite, and has written @p request,
    /// a line, or nothing.
    Manager(Suite suite, AdapterFactory adapters, const std::string &request) {
        writes_->put(request);
        program_ = std::async(std::launch::async, [this, suite = std::move(suite), adapters = std::move(adapters)] {
            Managed::Streams streams{std::make_shared<Input>(writes_), std::make_unique<Output>(reads_)};
            return Managed::exchange(suite, adapters, std::move(streams), said_);
        });
    }

    /// The program is not left waiting for a manager a failed test has left.
    ~Manager() {
        writes_->end();
        reads_->end();
        if (program_.valid()) {
            program_.wait();
        }
    }

    Manager(const Manager &) = delete;
    Manager &operator=(const Manager &) = delete;

    void write(const std::string &line) {
        EXPECT_TRUE(writes_->put(line));
    }

    /// The manager writes no more.
    void closes() {
        writes_->end();
    }

    /// The manager reads no more.
    void leaves() {
        reads_->end();
    }

    /// The status of the program, once it has ended.
    int status() {
        if (program_.wait_for(AT_MOST) != std::future_status::ready) {
            ADD_FAILURE() << "the program does not end";
            return -1;
        }
        return program_.get();
    }

    /// Everything the program says to its end, and its status. The input is held open
    /// until then.
    Answer answer() {
        Answer answer;
        answer.status = status();
        reads_->end();
        while (const std::optional<std::string> line = reads_->take()) {
            EXPECT_EQ(line->find('\n'), line->size() - 1) << "a frame is a whole line";
            answer.frames.push_back(SCE::Saved::parseJson(*line));
        }
        if (!answer.frames.empty()) {
            EXPECT_EQ(text(answer.frames.front(), {"kind"}), "hello");
            answer.frames.erase(answer.frames.begin());
        }
        return answer;
    }

    /// Whether the program has written anything.
    bool isTold() {
        reads_->end();
        return reads_->take().has_value();
    }

    /// What the program said for a person, once it has ended.
    std::string said() const {
        return said_.str();
    }

private:
    std::shared_ptr<Way> writes_ = std::make_shared<Way>();
    std::shared_ptr<Way> reads_ = std::make_shared<Way>();
    std::ostringstream said_;
    std::future<int> program_;
};

// ── What the frames say ─────────────────────────────────────────────

/// The frame in short: its kind, with what a `record` is of, which way a `crossing`
/// went, and how an `end` says it ended.
std::string shortOf(const JsonValue &frame) {
    const std::string kind = text(frame, {"kind"});
    if (kind == "record") {
        return kind + " " + text(frame, {"record", "kind"});
    }
    if (kind == "crossing") {
        return kind + " " + text(frame, {"direction"});
    }
    if (kind == "end") {
        return kind + " " + text(frame, {"outcome"});
    }
    return kind;
}

Names shorts(const std::vector<JsonValue> &frames) {
    Names said;
    for (const JsonValue &frame : frames) {
        said.push_back(shortOf(frame));
    }
    return said;
}

/// The last frame of @p answer, in its one text.
std::string last(const Answer &answer) {
    if (answer.frames.empty()) {
        ADD_FAILURE() << "the program said nothing";
        return "";
    }
    return SCE::Saved::writeCanonical(answer.frames.back());
}

/// The failure an `end` says, by its class and the words of it, and whether the test
/// case had started by then.
using Failure = std::tuple<std::string, std::string, bool>;

Failure failure(const Answer &answer) {
    if (answer.frames.empty()) {
        ADD_FAILURE() << "the program said nothing";
        return {"", "", false};
    }
    const JsonValue &end = answer.frames.back();
    return {text(end, {"failure", "class"}), text(end, {"failure", "detail"}), end.asObject().has("at")};
}

// ── A suite, and what stands for its system under test ──────────────

/// The `<sce:execute>` of a test case of the name @p name, whose MTC asks as it starts
/// and passes on the answer, or fails when none came in a second.
Execute asks(const std::string &name) {
    return Execute{SCE::Test::TestCase{name,
                                       ScriptedComponents::askingTheSut(),
                                       ScriptedComponents::asksTheSut().factory(),
                                       {},
                                       SCE::Test::noInputs},
                   std::nullopt, nullptr};
}

/// A selection no world has.
bool never(const Features &) {
    return false;
}

Suite suiteOf(std::vector<Execute> executes) {
    Suite suite;
    suite.name = "s";
    suite.sourceHash = std::string(64, '0');
    suite.executes = std::move(executes);
    return suite;
}

const char *const RUN = "{\"protocol\":\"sce-test-run.v1\",\"request\":\"run\",\"world\":[],"
                        "\"test_case\":\"asks\",\"parameters\":{}}\n";

/// What a Standing adapter does.
enum class Does {
    /// Answers what it was sent half a second after it.
    Answers,
    /// Cannot send.
    LosesTheLink,
    /// Cannot send, and cannot keep what it recorded as it is closed.
    LosesTheLinkAndTheRecording,
    /// Throws where it is asked for the next input.
    Throws,
    /// Throws as it is closed.
    ThrowsAsItCloses,
    /// Waits for its stop where it is asked for the next input, and says that it does.
    Waits,
    /// Waits, and throws where the stop wakes it.
    ThrowsAsItIsWoken,
    /// Raises its stop itself, where it is asked for the next input.
    RaisesTheStop
};

/// What stands for the system under test, on the virtual clock.
class Standing : public SystemAdapter {
public:
    Standing(Does does, Stop stop, std::shared_ptr<std::promise<void>> waits)
        : does_(does), stop_(std::move(stop)), waits_(std::move(waits)) {}

    Clock start() override {
        return Clock::virtualTime();
    }

    void send(const std::string &systemPort, const Crossing &, Instant now) override {
        if (does_ == Does::LosesTheLink || does_ == Does::LosesTheLinkAndTheRecording) {
            throw TestSystemFailure(AdapterFailure::TestLinkUnavailable, "the link is gone").on(systemPort);
        }
        answerAt_ = now + 500000;
    }

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        switch (does_) {
        case Does::Throws:
            throw std::runtime_error("the adapter has no answer");
        case Does::Waits:
        case Does::ThrowsAsItIsWoken:
            waitForTheStop();
            return std::nullopt;
        case Does::RaisesTheStop:
            stop_.stop();
            return std::nullopt;
        case Does::Answers:
        case Does::LosesTheLink:
        case Does::LosesTheLinkAndTheRecording:
        case Does::ThrowsAsItCloses:
            break;
        }
        return answerAt_;
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        std::vector<std::pair<std::string, Crossing>> due;
        if (answerAt_ && *answerAt_ <= now) {
            answerAt_.reset();
            due.emplace_back("sut", ScriptedComponents::message("pong"));
        }
        return due;
    }

    void close() override {
        if (does_ == Does::ThrowsAsItCloses) {
            throw std::runtime_error("the adapter cannot let go");
        }
        if (does_ == Does::LosesTheLinkAndTheRecording) {
            throw TestSystemFailure(AdapterFailure::RecorderFailed, "the recording is not kept");
        }
    }

private:
    void waitForTheStop() {
        std::promise<void> raises;
        std::future<void> raised = raises.get_future();
        const SCE::Test::StopCallback onStop = stop_.onStop([this, &raises] {
            raises.set_value();
            if (does_ == Does::ThrowsAsItIsWoken) {
                throw std::runtime_error("the wait was not mine");
            }
        });
        waits_->set_value();
        EXPECT_EQ(raised.wait_for(AT_MOST), std::future_status::ready) << "the stop is raised";
    }

    Does does_;
    Stop stop_;
    /// Kept as the adapter waits.
    std::shared_ptr<std::promise<void>> waits_;
    std::optional<Instant> answerAt_;
};

/// What makes the adapter of one run, which does @p does and says by @p waits that it
/// waits.
AdapterFactory standing(Does does, std::shared_ptr<std::promise<void>> waits = std::make_shared<std::promise<void>>()) {
    return [does, waits](const TestBed &bed) { return std::make_unique<Standing>(does, bed.stop, waits); };
}

/// The answer to RUN of the program whose adapter does @p does.
Answer ran(Does does) {
    return Manager(suiteOf({asks("asks")}), standing(does), RUN).answer();
}

/// A manager whose run waits in its adapter for a stop.
class WaitingRun {
public:
    explicit WaitingRun(Does does = Does::Waits) : manager(suiteOf({asks("asks")}), standing(does, waits_), RUN) {
        EXPECT_EQ(waits_->get_future().wait_for(AT_MOST), std::future_status::ready) << "the adapter waits";
    }

private:
    std::shared_ptr<std::promise<void>> waits_ = std::make_shared<std::promise<void>>();

public:
    Manager manager;
};

// ── The cases ───────────────────────────────────────────────────────

/// A run is told as it goes: a message the adapter took directly after the record that
/// it was sent, and an input as the run takes it, before any record of it. The end counts
/// both.
TEST(AManagedRun, IsToldInTheOrderItMakes) {
    const Answer answer = ran(Does::Answers);
    EXPECT_EQ(answer.status, Managed::SAID);
    ASSERT_EQ(shorts(answer.frames),
              (Names{"started", "record test-case-started", "record component-created", "record message-sent",
                     "crossing output", "record timer-started", "crossing input", "record message-detected",
                     "record message-received", "record timer-stopped", "record verdict-set", "record component-done",
                     "record test-case-ended", "end verdict"}));
    EXPECT_EQ(last(answer), "{\"crossings\":\"2\",\"kind\":\"end\",\"outcome\":\"verdict\",\"records\":\"10\","
                            "\"verdict\":\"pass\"}");
    EXPECT_EQ(text(answer.frames[6], {"crossing", "at"}), "500000");
}

/// A message the adapter did not take has its frame where the crossing of it would stand,
/// and is counted apart; the failure says where it arose. What its close then answers
/// is no part of the frame, and is said for a person.
TEST(AManagedRun, SaysAMessageTheAdapterDidNotTakeToBeUnsent) {
    for (const Does does : {Does::LosesTheLink, Does::LosesTheLinkAndTheRecording}) {
        Manager manager(suiteOf({asks("asks")}), standing(does), RUN);
        const Answer answer = manager.answer();
        EXPECT_EQ(answer.status, Managed::SAID);
        EXPECT_EQ(shorts(answer.frames),
                  (Names{"started", "record test-case-started", "record component-created", "record message-sent",
                         "unsent", "record timer-started", "end failed"}));
        EXPECT_EQ(last(answer),
                  "{\"at\":\"0\",\"crossings\":\"0\",\"failure\":{\"class\":\"test-link-unavailable\","
                  "\"detail\":\"the link is gone\",\"system_port\":\"sut\"},\"kind\":\"end\",\"lost\":\"0\","
                  "\"outcome\":\"failed\",\"records\":\"4\",\"unsent\":\"1\"}");
        EXPECT_EQ(manager.said(), does == Does::LosesTheLink
                                      ? ""
                                      : "as the system adapter was closed: recorder-failed: the recording is not "
                                        "kept\n");
    }
}

/// An exception nothing took is a failure of the test system, wherever it is thrown: in
/// the middle of a run, as the adapter closes, and as it is made, where no test case
/// started.
TEST(AManagedRun, HasAFaultOfTheProgramForItsFailure) {
    const std::string words = "the program stopped on an exception nothing took: ";
    const Answer threw = ran(Does::Throws);
    EXPECT_EQ(threw.status, Managed::SAID);
    EXPECT_EQ(failure(threw), (Failure{"program-fault", words + "the adapter has no answer", true}));

    const Answer closed = ran(Does::ThrowsAsItCloses);
    EXPECT_EQ(closed.status, Managed::SAID);
    EXPECT_EQ(failure(closed), (Failure{"program-fault", words + "the adapter cannot let go", true}));
    const Names said = shorts(closed.frames);
    ASSERT_GE(said.size(), 2u);
    EXPECT_EQ(said[said.size() - 2], "record test-case-ended");

    const AdapterFactory makes = [](const TestBed &) -> std::unique_ptr<SystemAdapter> {
        throw std::runtime_error("nothing is made");
    };
    const Answer unmade = Manager(suiteOf({asks("asks")}), makes, RUN).answer();
    EXPECT_EQ(unmade.status, Managed::SAID);
    EXPECT_EQ(shorts(unmade.frames), Names{"end failed"});
    EXPECT_EQ(failure(unmade), (Failure{"program-fault", words + "nothing is made", false}));
}

/// The `end` of a run that waits in its adapter, once the manager wrote @p written and,
/// where it @p closes, no more.
std::string endAfter(const std::string &written, bool closes) {
    WaitingRun run;
    if (!written.empty()) {
        run.manager.write(written);
    }
    if (closes) {
        run.manager.closes();
    }
    const Answer answer = run.manager.answer();
    EXPECT_EQ(answer.status, Managed::SAID);
    return last(answer);
}

/// What the manager writes, or its end of the input that is closed, stops a run whose
/// adapter waits, and says how the run ended. What the input ends in with no line feed
/// after it is no line. One that is no stop is a failure of the test system, since what
/// it asks for cannot be done.
TEST(AManagedRun, EndsByWhatComesAfterTheRequest) {
    const auto said = [](const std::string &by) {
        return "{\"at\":\"0\",\"by\":\"" + by +
               "\",\"crossings\":\"1\",\"kind\":\"end\",\"lost\":\"0\",\"outcome\":\"stopped\",\"records\":\"4\"}";
    };
    const std::string stop = "{\"request\":\"stop\"}";
    EXPECT_EQ(endAfter(stop + "\n", false), said("request"));
    EXPECT_EQ(endAfter("", true), said("end-of-input"));
    EXPECT_EQ(endAfter(stop, true), said("end-of-input"));
    const std::string other = endAfter("{\"request\":\"describe\"}\n", false);
    EXPECT_NE(other.find("\"class\":\"request-broken\""), std::string::npos) << other;
}

/// What a call of the stop throws where the manager raised it is said for a person, and
/// the run is stopped as without it.
TEST(AManagedRun, SaysWhatTheStopWokeThrew) {
    WaitingRun run(Does::ThrowsAsItIsWoken);
    run.manager.closes();
    const Answer answer = run.manager.answer();
    EXPECT_EQ(answer.status, Managed::SAID);
    EXPECT_NE(last(answer).find("\"by\":\"end-of-input\""), std::string::npos) << last(answer);
    EXPECT_EQ(run.manager.said(), "as the run was stopped, what the stop woke threw: the wait was not mine\n");
}

/// A stop nobody but the adapter raised is a failure of the adapter: the manager asked
/// for no end.
TEST(AManagedRun, HasTheStopTheAdapterRaisedForItsFailure) {
    const Answer answer = ran(Does::RaisesTheStop);
    EXPECT_EQ(answer.status, Managed::SAID);
    EXPECT_EQ(failure(answer), (Failure{"adapter-failed", "the system adapter raised the stop of its run", true}));
}

/// A frame that may never be written, being longer than all that may wait, ends the run
/// as a failure of the test system, and says how many the manager is not given.
TEST(AManagedRun, FailsWhereAFrameHasNoRoom) {
    const std::string request = "{\"protocol\":\"sce-test-run.v1\",\"request\":\"run\",\"world\":[],"
                                "\"test_case\":\"asks\",\"parameters\":{},\"buffer_bytes\":\"1\"}\n";
    const Answer answer = Manager(suiteOf({asks("asks")}), standing(Does::Answers), request).answer();
    EXPECT_EQ(answer.status, Managed::SAID);
    ASSERT_EQ(shorts(answer.frames), (Names{"started", "end failed"}));
    EXPECT_EQ(std::get<0>(failure(answer)), "frames-not-taken");
    EXPECT_EQ(text(answer.frames.back(), {"records"}), "0");
    EXPECT_NE(text(answer.frames.back(), {"lost"}), "0");
}

/// An adapter that cannot be made is the failure it answers with; a program that has
/// none says so, and so does one whose factory makes none.
TEST(AManagedRun, WithNoAdapterDoesNotStart) {
    const AdapterFactory fails = [](const TestBed &) -> std::unique_ptr<SystemAdapter> {
        throw TestSystemFailure(AdapterFailure::UpperTesterUnreachable, "");
    };
    const Answer unmade = Manager(suiteOf({asks("asks")}), fails, RUN).answer();
    EXPECT_EQ(unmade.status, Managed::SAID);
    EXPECT_EQ(shorts(unmade.frames), Names{"end failed"});
    // No words of it: the frame then says the class again, since a detail is never empty.
    const std::string failureClass = "upper-tester-unreachable";
    EXPECT_EQ(failure(unmade), (Failure{failureClass, failureClass, false}));

    const AdapterFactory makesNone = [](const TestBed &) { return std::unique_ptr<SystemAdapter>(); };
    for (const AdapterFactory &adapters : {AdapterFactory(), makesNone}) {
        const Answer without = Manager(suiteOf({asks("asks")}), adapters, RUN).answer();
        EXPECT_EQ(without.status, Managed::SAID);
        EXPECT_EQ(shorts(without.frames), Names{"end failed"});
        EXPECT_EQ(std::get<0>(failure(without)), "adapter-missing");
    }
}

/// An adapter that cannot be made because the manager stopped the wait for it is no
/// failure: the run is stopped, and its test case did not start.
TEST(AManagedRun, StoppedAsItsAdapterIsMadeIsStopped) {
    const auto waits = std::make_shared<std::promise<void>>();
    const AdapterFactory adapters = [waits](const TestBed &bed) -> std::unique_ptr<SystemAdapter> {
        std::promise<void> raises;
        std::future<void> raised = raises.get_future();
        const SCE::Test::StopCallback onStop = bed.stop.onStop([&raises] { raises.set_value(); });
        waits->set_value();
        EXPECT_EQ(raised.wait_for(AT_MOST), std::future_status::ready) << "the stop is raised";
        throw TestSystemFailure(AdapterFailure::UpperTesterUnreachable, "the wait was cut short");
    };
    Manager manager(suiteOf({asks("asks")}), adapters, RUN);
    ASSERT_EQ(waits->get_future().wait_for(AT_MOST), std::future_status::ready) << "the adapter is being made";
    manager.write("{\"request\":\"stop\"}\n");
    const Answer answer = manager.answer();
    EXPECT_EQ(answer.status, Managed::SAID);
    EXPECT_EQ(last(answer), "{\"by\":\"request\",\"crossings\":\"0\",\"kind\":\"end\",\"lost\":\"0\","
                            "\"outcome\":\"stopped\",\"records\":\"0\"}");
}

/// A manager that is gone in the middle of a run ends it, and the program says by its
/// status that nobody was told how.
TEST(AManagedRun, EndsWhereItsManagerIsGone) {
    WaitingRun run;
    run.manager.leaves();
    run.manager.closes();
    EXPECT_EQ(run.manager.status(), Managed::UNSAID);
}

/// Where the first line is no request there is no exchange, and the status says so; the
/// program had spoken first.
TEST(TheExchange, IsNoneWhereTheFirstLineIsNoRequest) {
    for (const char *line : {"", "describe\n", "{\"protocol\":\"sce-test-run.v2\"}\n"}) {
        Manager manager(suiteOf({asks("asks")}), AdapterFactory(), line);
        manager.closes();
        const Answer answer = manager.answer();
        EXPECT_TRUE(answer.frames.empty()) << line;
        EXPECT_EQ(answer.status, Managed::NO_EXCHANGE) << line;
        EXPECT_FALSE(manager.said().empty()) << line;
    }
}

/// Where the standard streams cannot be moved the program holds no exchange, and where
/// they were not moved though they can be it could say nothing: a manager tells the two
/// apart by the status. An exchange that ends by an exception has said nothing either.
TEST(TheExchange, IsHeldOnStreamsThatWereMovedAlone) {
    std::ostringstream err;
    bool held = false;
    const auto hold = [&held](Managed::Streams) {
        held = true;
        return Managed::SAID;
    };
    EXPECT_EQ(Managed::served([] { return std::optional<Managed::Streams>(Managed::Streams{}); }, hold, err),
              Managed::SAID);
    EXPECT_TRUE(held);
    EXPECT_EQ(err.str(), "");
    held = false;
    EXPECT_EQ(Managed::served([] { return std::optional<Managed::Streams>(); }, hold, err), Managed::NO_EXCHANGE);
    EXPECT_NE(err.str().find("--managed: platform-unsupported: "), std::string::npos) << err.str();
    const auto fails = []() -> std::optional<Managed::Streams> { throw std::runtime_error("they are closed"); };
    EXPECT_EQ(Managed::served(fails, hold, err), Managed::UNSAID);
    EXPECT_NE(err.str().find("they are closed"), std::string::npos) << err.str();
    EXPECT_FALSE(held);
    const auto stops = [](Managed::Streams) -> int { throw std::runtime_error("no thread is made"); };
    EXPECT_EQ(Managed::served([] { return std::optional<Managed::Streams>(Managed::Streams{}); }, stops, err),
              Managed::UNSAID);
    EXPECT_NE(err.str().find("no thread is made"), std::string::npos) << err.str();
}

/// A program whose unit names no documents says nothing: a manager could not tell which
/// suite it is.
TEST(TheExchange, IsNoneOfASuiteThatDoesNotSayItsDocuments) {
    Suite unnamed = suiteOf({asks("asks")});
    unnamed.sourceHash.reset();
    Manager manager(unnamed, AdapterFactory(), RUN);
    EXPECT_EQ(manager.status(), Managed::UNSAID);
    EXPECT_FALSE(manager.isTold());
}

/// The answer to a request whose members after its protocol are @p members.
Answer answered(const Suite &suite, const std::string &members) {
    const Answer answer =
        Manager(suite, AdapterFactory(), "{\"protocol\":\"sce-test-run.v1\"," + members + "}\n").answer();
    EXPECT_EQ(answer.status, Managed::SAID);
    return answer;
}

/// A test case two `<sce:execute>` run is one test case, described by the one the world
/// selects, which is the one a run is made by.
TEST(TheExchange, DescribesATestCaseOnceAsTheWorldSelectsIt) {
    Execute selected = asks("asks");
    selected.guard = 7;
    Execute not_ = asks("asks");
    not_.guard = 5;
    not_.selection = never;
    const Answer answer = answered(suiteOf({not_, selected, asks("asks")}), "\"request\":\"describe\",\"world\":[]");
    ASSERT_EQ(shorts(answer.frames), (Names{"suite", "end described"}));
    const JsonValue *testCases = answer.frames[0].asObject().get("test_cases");
    ASSERT_NE(testCases, nullptr);
    ASSERT_EQ(testCases->asArray().size(), 1u);
    const JsonValue &testCase = testCases->asArray()[0];
    EXPECT_EQ(text(testCase, {"guard_us"}), "7");
    EXPECT_TRUE(testCase.asObject().get("selected")->asBool());
}

/// A `check` is of the test cases it names alone: a value another one reads is not
/// missed. Everything that does not fit is refused at once, the world, then the test
/// cases, then the values.
TEST(TheExchange, ChecksTheTestCasesItIsAskedOf) {
    Execute reads = asks("reads");
    reads.testCase.moduleParameters = {"job"};
    Execute unselected = asks("never");
    unselected.selection = never;
    Suite suite = suiteOf({reads, asks("asks"), unselected});
    suite.moduleParameters = {SCE::Test::ModuleParameter{"job", SCE::Test::ParameterType::Bool{}, std::nullopt}};
    const auto checked = [&suite](const std::string &world, const std::string &testCases) {
        const Answer answer = answered(suite, "\"request\":\"check\",\"world\":[" + world + "],\"test_cases\":[" +
                                                  testCases + "],\"parameters\":{}");
        EXPECT_EQ(answer.frames.size(), 1u);
        return last(answer);
    };
    EXPECT_EQ(checked("", "\"asks\""), "{\"kind\":\"end\",\"outcome\":\"accepted\"}");
    const JsonValue refused = SCE::Saved::parseJson(checked("\"night\"", "\"none\",\"reads\",\"never\",\"asks\""));
    const JsonValue *refusals = refused.asObject().get("refusals");
    ASSERT_NE(refusals, nullptr);
    std::vector<Names> said;
    for (const JsonValue &refusal : refusals->asArray()) {
        said.push_back({text(refusal, {"subject"}), text(refusal, {"name"}), text(refusal, {"reason"})});
    }
    EXPECT_EQ(said, (std::vector<Names>{{"feature", "night", "unknown"},
                                        {"test-case", "never", "not-selected"},
                                        {"test-case", "none", "unknown"},
                                        {"module-parameter", "job", "missing"}}));
}

/// A world the suite does not have is described to nobody.
TEST(TheExchange, RefusesToDescribeAWorldTheSuiteDoesNotHave) {
    const Answer answer = answered(suiteOf({asks("asks")}), "\"request\":\"describe\",\"world\":[\"night\"]");
    EXPECT_EQ(shorts(answer.frames), Names{"end refused"});
}

}  // namespace
