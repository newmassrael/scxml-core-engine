// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The program of a suite as a test manager runs it (docs/adr/0247): the use
// `--managed` makes of the `main` of a generated suite (test/Runner.h), the protocol
// `sce-test-run.v1`.
//
// The program speaks first and the manager asks once. The program says `hello` on its
// standard output, reads one request from its standard input, a `describe`, a `check`
// or a `run`, and answers it with frames, the last of which, `end`, says how the
// exchange ended. A `run` tells its records and what crossed its system adapter as it
// makes them, and is stopped by a `stop` on the standard input or by the end of it,
// which is also what a manager that died leaves. The two forms are
// `schemas/sce-test-run-frame.v1.schema.json` and
// `schemas/sce-test-run-request.v1.schema.json`.
//
// A process serves one exchange. It ends with status 0 where its `end` was written
// whole, whatever that says, so the status is no verdict; with 2 where there was no
// exchange, because the first line of the input was no request of a protocol the program
// speaks or because the program serves no test manager on this system (D11); and with 1
// where it could not speak to the end, its manager gone among the causes.
//
// The Rust sibling is `sce_rust_runtime::test`'s module `managed`, whose frames,
// statuses and words these are.

#ifndef SCE_CPP_TEST_MANAGED_H
#define SCE_CPP_TEST_MANAGED_H

#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <memory>
#include <mutex>
#include <optional>
#include <ostream>
#include <set>
#include <stdexcept>
#include <string>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Clock.h"
#include "test/Crossing.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Port.h"
#include "test/Refusal.h"
#include "test/Stop.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"
#include "test/TestCaseRun.h"
#include "test/TestLog.h"
#include "test/Trace.h"
#include "test/managed/Frame.h"
#include "test/managed/Outlet.h"
#include "test/managed/Request.h"
#include "test/managed/Streams.h"

namespace SCE::Test::Managed {

/// The status of a program whose `end` was written whole.
inline constexpr int SAID = 0;
/// The status of a program that could not say how its exchange ended.
inline constexpr int UNSAID = 1;
/// The status of a program that had no exchange.
inline constexpr int NO_EXCHANGE = 2;

namespace detail {

/// How a manager had a run stopped.
enum class StoppedBy : std::uint8_t {
    /// It wrote a `stop`.
    Request,
    /// Its end of the input is closed, or it is gone.
    EndOfInput
};

constexpr const char *nameOf(StoppedBy by) {
    switch (by) {
    case StoppedBy::Request:
        return "request";
    case StoppedBy::EndOfInput:
        break;
    }
    return "end-of-input";
}

/**
 * @brief The first thing that came after the request, which is why the stop of the run
 *        is raised
 *
 * It is said before the stop is, so whoever sees the stop raised and finds nothing here
 * knows that the manager did not raise it. The thread that listens writes it, and the
 * thread of the run reads it.
 */
class Hearing {
public:
    /// What came is a `stop`, the end of the input, or a line that is neither: what that
    /// one asks for cannot be done.
    enum class Heard : std::uint8_t { Nothing, Stop, EndOfInput, OtherLine };

    void hear(Heard heard) {
        heard_.store(heard, std::memory_order_release);
    }

    bool anything() const {
        return heard_.load(std::memory_order_acquire) != Heard::Nothing;
    }

    /// How a run ended whose stop was raised: as the manager asked, or by the failure of
    /// the test system the stop was raised for.
    std::variant<StoppedBy, RunFailure> stopped() const {
        switch (heard_.load(std::memory_order_acquire)) {
        case Heard::Stop:
            return StoppedBy::Request;
        case Heard::EndOfInput:
            return StoppedBy::EndOfInput;
        case Heard::OtherLine:
            return RunFailure{RuntimeFailure::RequestBroken, std::nullopt, "the line after the request is no stop"};
        case Heard::Nothing:
            break;
        }
        return RunFailure{AdapterFailure::AdapterFailed, std::nullopt, "the system adapter raised the stop of its run"};
    }

    /// The thread that listens has raised the stop, and @p thrown is what a call of it
    /// threw there, where one did.
    void raisedWith(std::optional<std::string> thrown) {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            thrown_ = std::move(thrown);
            raised_ = true;
        }
        changed_.notify_all();
    }

    /// What a call of the stop threw where this raised it, for a person; it waits until
    /// each of them was made. None where nothing was heard, or none threw.
    std::optional<std::string> thrown() {
        if (!anything()) {
            return std::nullopt;
        }
        std::unique_lock<std::mutex> lock(mutex_);
        changed_.wait(lock, [this] { return raised_; });
        return thrown_;
    }

private:
    std::atomic<Heard> heard_{Heard::Nothing};
    std::mutex mutex_;
    /// Notified as the stop has been raised.
    std::condition_variable changed_;
    bool raised_ = false;
    std::optional<std::string> thrown_;
};

/// The first thing that comes on @p input after the request.
inline Hearing::Heard heardOn(Input &input) {
    try {
        const std::string line = input.line();
        if (line.empty() || line.back() != '\n') {
            // What has no line feed after it is no line: the input ended in it.
            return Hearing::Heard::EndOfInput;
        }
        return isStop(line) ? Hearing::Heard::Stop : Hearing::Heard::OtherLine;
    } catch (const NotRead &) {
        return Hearing::Heard::EndOfInput;
    }
}

/// Reads @p input beside a run, whose stop @p stop the first thing that comes on it
/// raises, the end of it among them (docs/adr/0247, D5). The thread is nobody's to wait
/// for: it reads until the input ends, which may be long after the run.
inline void listen(std::shared_ptr<Input> input, const Stop &stop, std::shared_ptr<Hearing> hearing) {
    std::thread([input = std::move(input), stop, hearing = std::move(hearing)] {
        hearing->hear(heardOn(*input));
        hearing->raisedWith(raised(stop));
        // Whatever else is written changes nothing, and a manager that writes it finds a
        // reader and not a closed pipe.
        input->drain();
    }).detach();
}

/// Tells the manager of a run as it goes.
class Teller final : public RunObserver {
public:
    Teller(Outlet &outlet, std::string testCase, const Hearing &hearing)
        : outlet_(outlet), testCase_(std::move(testCase)), hearing_(hearing) {}

    void started(const Clock &clock) override {
        outlet_.start(clock, Frame::started(testCase_, clock));
    }

    Told recorded(const TestLogRecord &record) override {
        return outlet_.tell(FrameKind::Record, Frame::record(record));
    }

    Told taken(Instant at, const std::string &systemPort, const Crossing &crossing) override {
        return crossed(Direction::Input, at, systemPort, crossing);
    }

    Told sent(Instant at, const std::string &systemPort, const Crossing &crossing) override {
        return crossed(Direction::Output, at, systemPort, crossing);
    }

    Told unsent(Instant at, const std::string &systemPort, const Crossing &crossing) override {
        return outlet_.tell(FrameKind::Unsent, Frame::unsent(TraceMessage::crossed(at, systemPort, crossing)));
    }

    Told stopped() override {
        const std::variant<StoppedBy, RunFailure> how = hearing_.stopped();
        if (const RunFailure *failure = std::get_if<RunFailure>(&how)) {
            return *failure;
        }
        return std::nullopt;
    }

private:
    Told crossed(Direction direction, Instant at, const std::string &systemPort, const Crossing &crossing) {
        return outlet_.tell(FrameKind::Crossing,
                            Frame::crossing(direction, TraceMessage::crossed(at, systemPort, crossing)));
    }

    Outlet &outlet_;
    std::string testCase_;
    const Hearing &hearing_;
};

/// The end of a run that failed by @p failure before its test case started.
inline TestCaseEnd notStarted(RunFailure failure) {
    return FailedRun{0, {}, {}, std::move(failure), std::nullopt};
}

/// The status of a program whose manager does not take what it says, as @p why says.
inline int unsaid(const std::string &why, std::ostream &err) {
    err << "a frame is not written, so the test manager is not told how this ended: " << why << "\n";
    return UNSAID;
}

/// Writes @p frames, the last of an exchange, to @p output; the status that says whether
/// that was done.
inline int sayLast(Output &output, const std::vector<SCE::Saved::JsonValue> &frames, std::ostream &err) {
    try {
        for (const SCE::Saved::JsonValue &frame : frames) {
            output.write(Frame::line(frame));
        }
        return SAID;
    } catch (const NotWritten &error) {
        return unsaid(error.what(), err);
    }
}

/// The adapter of a run, or how the run ended for want of one.
using Made = std::variant<std::unique_ptr<SystemAdapter>, TestCaseEnd>;

/// The adapter a run of @p execute with @p parameters is made against, which @p stop
/// stops: the player of the trace @p replay, where there is one, or what @p adapters
/// makes.
inline Made adapterFor(const Suite &suite, const AdapterFactory &adapters, const Execute &execute,
                       const std::optional<Trace> &replay, const ModuleParameters &parameters, const Stop &stop,
                       const Hearing &hearing) {
    if (replay) {
        SCE::Test::detail::Adapted player =
            SCE::Test::detail::played(suite, execute.testCase, [&replay](const std::string &) { return *replay; });
        if (auto *failure = std::get_if<RunFailure>(&player)) {
            return notStarted(std::move(*failure));
        }
        return Made(std::move(std::get<std::unique_ptr<SystemAdapter>>(player)));
    }
    if (!adapters) {
        return notStarted(RunFailure{RuntimeFailure::AdapterMissing, std::nullopt,
                                     "this program was built with no system adapter, and the request holds no trace "
                                     "to replay"});
    }
    try {
        if (std::unique_ptr<SystemAdapter> adapter = adapters(execute.testBed(parameters, stop))) {
            return Made(std::move(adapter));
        }
        return notStarted(
            RunFailure{RuntimeFailure::AdapterMissing, std::nullopt, "no system adapter is given for the test case"});
    } catch (const TestSystemFailure &stated) {
        if (!stop.isStopped() || !hearing.anything()) {
            return notStarted(stated.failure());
        }
    }
    // What a wait the manager ended answered is no failure of the test system, as it is
    // none of an adapter's.
    std::variant<StoppedBy, RunFailure> how = hearing.stopped();
    if (auto *broken = std::get_if<RunFailure>(&how)) {
        return notStarted(std::move(*broken));
    }
    return TestCaseEnd(StoppedRun{});
}

/// Runs what @p asked names with @p parameters, which are judged, and tells @p outlet of
/// it.
inline TestCaseEnd carriedOut(const Suite &suite, const AdapterFactory &adapters, const RunRequest &asked,
                              const ModuleParameters &parameters, Outlet &outlet, const Stop &stop,
                              const Hearing &hearing) {
    const Execute *execute = nullptr;
    for (const Execute *known : suite.testCases(asked.world)) {
        if (known->testCase.name == asked.testCase) {
            execute = known;
        }
    }
    if (execute == nullptr) {
        throw std::logic_error("a run of a test case the suite does not have is refused before it");
    }
    Made made = adapterFor(suite, adapters, *execute, asked.replay, parameters, stop, hearing);
    if (auto *end = std::get_if<TestCaseEnd>(&made)) {
        return std::move(*end);
    }
    // Made before the run, which is then destroyed first.
    const std::unique_ptr<SystemAdapter> adapter = std::move(std::get<std::unique_ptr<SystemAdapter>>(made));
    const TestCase &testCase = execute->testCase;
    TestCaseRun run(testCase.configuration, testCase.machines, *adapter, execute->guard, parameters);
    run.withMaxRounds(execute->maxRounds);
    run.toldTo(std::make_unique<Teller>(outlet, testCase.name, hearing));
    return run.runCaught(stop);
}

/// The `end` of the run that ended as @p end says, of which the manager was told
/// @p told.
inline SCE::Saved::JsonValue ended(const TestCaseEnd &end, const Told &told, const Hearing &hearing) {
    const Counts &counts = told.counts;
    const auto at = [&told](Instant instant) { return told.started ? std::optional<Instant>(instant) : std::nullopt; };
    if (const FailedRun *failed = end.failed()) {
        return Frame::failed(failed->failure, at(failed->failedAt), counts);
    }
    const TestCaseResult *result = end.result();
    if (result != nullptr && counts.lost == 0) {
        return Frame::verdict(*result, counts);
    }
    // Stopped; or the stop ended a wait for room, so the manager was not given all that
    // the verdict is of (docs/adr/0247, D9).
    const std::optional<Instant> stoppedAt = at(result != nullptr ? result->endedAt : end.stopped()->stoppedAt);
    const std::variant<StoppedBy, RunFailure> how = hearing.stopped();
    if (const StoppedBy *by = std::get_if<StoppedBy>(&how)) {
        return Frame::stopped(nameOf(*by), stoppedAt, counts);
    }
    return Frame::failed(std::get<RunFailure>(how), stoppedAt, counts);
}

/// The answer of a `run`, and the status of the process.
inline int run(const Suite &suite, const AdapterFactory &adapters, const RunRequest &asked,
               std::shared_ptr<Input> input, Output &output, std::ostream &err) {
    ModuleParameters parameters;
    std::vector<SCE::Saved::JsonValue> refused;
    const std::optional<RunFailure> unjudged = SCE::Test::detail::caught([&] {
        try {
            parameters = suite.judgedFor(asked.world, {asked.testCase}, asked.parameters);
        } catch (const Refusals &refusals) {
            refused.push_back(Frame::refused(refusals));
        }
    });
    if (unjudged) {
        return sayLast(output, {Frame::failed(*unjudged, std::nullopt, Counts())}, err);
    }
    if (!refused.empty()) {
        return sayLast(output, refused, err);
    }
    const Stop stop;
    const auto hearing = std::make_shared<Hearing>();
    std::optional<TestCaseEnd> end;
    Told told;
    {
        Outlet outlet(output, asked.bufferBytes, stop);
        listen(std::move(input), stop, hearing);
        if (std::optional<RunFailure> fault = SCE::Test::detail::caught(
                [&] { end.emplace(carriedOut(suite, adapters, asked, parameters, outlet, stop, *hearing)); })) {
            end.emplace(notStarted(std::move(*fault)));
        }
        if (const FailedRun *failed = end->failed(); failed != nullptr && failed->closeFailure) {
            err << "as the system adapter was closed: " << failed->closeFailure->text() << "\n";
        }
        if (const std::optional<std::string> thrown = hearing->thrown()) {
            err << "as the run was stopped, what the stop woke threw: " << *thrown << "\n";
        }
        try {
            told = outlet.finish();
        } catch (const NotWritten &error) {
            return unsaid(error.what(), err);
        }
    }
    return sayLast(output, {ended(*end, told, *hearing)}, err);
}

/// The frames that answer @p request, a `describe` or a `check`.
struct Answer {
    const Suite &suite;

    std::vector<SCE::Saved::JsonValue> operator()(const DescribeRequest &asked) const {
        suite.judgedWorld(asked.world);
        return {Frame::suite(suite, asked.world), Frame::described()};
    }

    std::vector<SCE::Saved::JsonValue> operator()(const CheckRequest &asked) const {
        (void)suite.judgedFor(asked.world, asked.testCases, asked.parameters);
        return {Frame::accepted()};
    }
};

/// The frames of @p answer, or the `end` that says what it refuses or that the program
/// has a fault.
template <typename Make> std::vector<SCE::Saved::JsonValue> answered(Make &&answer) {
    std::vector<SCE::Saved::JsonValue> frames;
    const std::optional<RunFailure> fault = SCE::Test::detail::caught([&] {
        try {
            frames = answer();
        } catch (const Refusals &refusals) {
            frames.push_back(Frame::refused(refusals));
        }
    });
    if (fault) {
        return {Frame::failed(*fault, std::nullopt, Counts())};
    }
    return frames;
}

}  // namespace detail

/// The one exchange of a process: the requests of a manager on the input of
/// @p streams and the frames for it on the output, of the program of @p suite against
/// the adapters @p adapters makes, an empty function where it has none. What it says for
/// a person goes to @p err. Returns the status of the process.
inline int exchange(const Suite &suite, const AdapterFactory &adapters, Streams streams, std::ostream &err) {
    if (!suite.sourceHash) {
        err << "the unit of the suite '" << suite.name
            << "' does not say which documents it was generated from, so no test manager can be told which suite "
               "this is\n";
        return UNSAID;
    }
    Output &output = *streams.output;
    if (const int status = detail::sayLast(output, {Frame::hello(suite, *suite.sourceHash)}, err); status != SAID) {
        return status;
    }
    std::string line;
    try {
        line = streams.input->line();
    } catch (const NotRead &error) {
        err << "the request is not read: " << error.what() << "\n";
        return NO_EXCHANGE;
    }
    std::optional<Request> request;
    try {
        request.emplace(readRequest(line));
    } catch (const NoProtocol &why) {
        err << why.what() << "\n";
        return NO_EXCHANGE;
    } catch (const Refusals &refusals) {
        return detail::sayLast(output, {Frame::refused(refusals)}, err);
    }
    if (const auto *asked = std::get_if<RunRequest>(&*request)) {
        return detail::run(suite, adapters, *asked, std::move(streams.input), output, err);
    }
    const detail::Answer answer{suite};
    const auto frames = detail::answered([&] {
        const auto *check = std::get_if<CheckRequest>(&*request);
        return check != nullptr ? answer(*check) : answer(std::get<DescribeRequest>(*request));
    });
    return detail::sayLast(output, frames, err);
}

/// The status of a program that holds @p hold on the streams @p take takes. Where the
/// system does not let them be moved it holds none and writes nothing, so the manager
/// reads an output with no `hello` and has no run whose frames an adapter may have
/// printed among (docs/adr/0247, D11).
template <typename Take, typename Hold> int served(Take &&take, Hold &&hold, std::ostream &err) {
    std::optional<Streams> streams;
    try {
        streams = std::forward<Take>(take)();
    } catch (const std::exception &error) {
        err << "the standard streams are not taken for the protocol: " << error.what() << "\n";
        return UNSAID;
    }
    if (!streams) {
        err << "--managed: platform-unsupported: on this system the program cannot move its standard streams out of "
               "reach of a system adapter, whose output would stand among the frames\n";
        return NO_EXCHANGE;
    }
    int status = UNSAID;
    const std::optional<RunFailure> fault =
        SCE::Test::detail::caught([&] { status = std::forward<Hold>(hold)(std::move(*streams)); });
    if (fault) {
        err << fault->text() << "\n";
        return UNSAID;
    }
    return status;
}

/// The program of @p suite for the test manager that started the process, against the
/// system adapters @p adapters makes, an empty function where it has none. What it says
/// for a person goes to @p err, which writes the standard error.
inline int main(const Suite &suite, const AdapterFactory &adapters, std::ostream &err) {
    // Before any code of the suite or of the adapter runs.
    return served(
        takeStandardStreams, [&](Streams streams) { return exchange(suite, adapters, std::move(streams), err); }, err);
}

}  // namespace SCE::Test::Managed

#endif  // SCE_CPP_TEST_MANAGED_H
