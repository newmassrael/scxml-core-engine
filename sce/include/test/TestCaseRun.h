// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The run of one test case of the test profile (docs/SCE_TEST_PROFILE.md §2 to
// §5, §12): its entities, its ports and timers, the round scheduler on the
// logical clock, and the test case verdict.
//
// A component's machine is generated from its `test-component` and reaches
// this run only through its ComponentContext (§12.3): the snapshot its
// branches' guards read, the statement each taken branch runs first, the
// statements of the profile, and the doors of a send and of a PTC. The run
// knows nothing of the engine or of the record types, so it is written once
// for every suite and tested on its own.
//
// A run has three ends (docs/adr/0247, D6): the test case ends, with its verdict;
// or a stop ends the run from outside; or the test system fails, which the
// system adapter says as it is asked. A run looks in one order for what ended
// it, so that one that could have had two ends has the first (TestCaseEnd). A
// caller may be handed each record of the test log as the run writes it
// (TestCaseRun::withRecordSink()), which changes nothing the run does; the
// program a test manager runs is told of what crosses the system adapter as well
// (RunObserver).

#ifndef SCE_CPP_TEST_TEST_CASE_RUN_H
#define SCE_CPP_TEST_TEST_CASE_RUN_H

#include <algorithm>
#include <cstdint>
#include <exception>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "test/Configuration.h"
#include "test/Crossing.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Port.h"
#include "test/Stop.h"
#include "test/SystemAdapter.h"
#include "test/TestLog.h"
#include "test/Timer.h"
#include "test/Verdict.h"

namespace SCE::Test {

/// What a line of the run's log records (§12.5): the run as a reader follows
/// it, with the removals of PTCs and the cause of an `error` in the runtime's
/// words. The test log, which two runtimes compare, is TestCaseResult::records.
enum class LogKind { Start, Create, Send, Receive, Timeout, Done, Kill, Verdict, Log, Error };

/// One line of the run's log.
struct LogRecord {
    Instant at;
    std::string component;
    LogKind kind;
    std::string detail;
};

/// What of its documents a test case could not be carried out by, which gives it
/// the verdict `error` (P13).
enum class ErrorCause : std::uint8_t {
    /// A dynamic error.
    DynamicError,
    /// The guard of the test case was reached (§4.11).
    Guard,
    /// No branch can fire and nothing is left to wait for.
    NeverEnds
};

/// The name a program reads the cause by.
constexpr const char *nameOf(ErrorCause cause) {
    switch (cause) {
    case ErrorCause::DynamicError:
        return "dynamic-error";
    case ErrorCause::Guard:
        return "guard";
    case ErrorCause::NeverEnds:
        break;
    }
    return "never-ends";
}

/// The error of a test case: the one its run ended by, which is the first.
struct TestCaseError {
    /// Its cause.
    ErrorCause cause;
    /// The component it is of; the MTC, where it is of the whole test case.
    std::string component;
    /// Words for a person.
    std::string detail;

    /// The error in one line for a person: a dynamic error with the component it is
    /// of.
    std::string text() const {
        return cause == ErrorCause::DynamicError ? component + ": " + detail : detail;
    }
};

/// The outcome of one test case: its verdict, the instant it ended at, the
/// lines of its log, and its test log.
struct TestCaseResult {
    Verdict verdict = Verdict::None;
    /// Why the verdict is Verdict::Error; none of any other.
    std::optional<TestCaseError> error;
    Instant endedAt = 0;
    /// The lines of the run's log, for a reader.
    std::vector<LogRecord> log;
    /// The test log (docs/adr/0091, C3): the records of TCI's test logging
    /// interface, in the order the run produced them, which canonicalLog()
    /// writes.
    std::vector<TestLogRecord> records;

    /// The test log of this run of the test case @p testCase of the suite
    /// @p suite, in its one canonical text (writeTestLog()).
    std::string canonicalLog(const std::string &suite, const std::string &testCase) const {
        return writeTestLog(suite, testCase, verdict, records);
    }
};

/**
 * @brief What a stopped run had written, and where its clock stood
 *
 * It holds no verdict, because a test case that did not end has none: the local
 * verdicts its components set so far are in the records and say nothing of what
 * the rest of the test case would have set. For the same reason it has no
 * canonicalLog(), whose text states a verdict.
 */
struct StoppedRun {
    /// `NOW` where the run was stopped: the instant of its last round, on the
    /// logical clock; 0 where the test case never started, of which there is no
    /// record.
    Instant stoppedAt = 0;
    /// The lines of the run's log up to the stop, for a reader. The removal of the
    /// components by the stop is no step of the test case and writes none.
    std::vector<LogRecord> log;
    /// The records of the test log up to the stop, in the order the run produced
    /// them. The last is not TestLog::TestCaseEnded, since the test case did not
    /// end; there is none at all where the stop was raised before the test case
    /// started.
    std::vector<TestLogRecord> records;
};

/**
 * @brief What a run the test system failed in had written, where its clock
 *        stood, and the failure
 *
 * It holds no verdict: a failure of the test system says nothing of the test case
 * nor of the system under test. It has no canonicalLog() either, whose text
 * states one.
 */
struct FailedRun {
    /// `NOW` where the run stood; 0 where the test case never started, of which
    /// there is no record.
    Instant failedAt = 0;
    /// The lines of the run's log until then, for a reader.
    std::vector<LogRecord> log;
    /// The records of the test log until then, in the order the run produced
    /// them. The last is TestLog::TestCaseEnded only where the adapter failed to
    /// close, and says the verdict the test case had come to, which may have been
    /// drawn from what the close lost and counts for nothing.
    std::vector<TestLogRecord> records;
    /// What failed first.
    RunFailure failure;
    /// What failed as the adapter was closed, where that did as well.
    std::optional<RunFailure> closeFailure;
};

/**
 * @brief How a run came to its end (TestCaseRun::runUnlessStopped())
 *
 * One of three, and the first cause stands. At the boundary of a round the run
 * asks first whether the test system failed, since a test case that ended with a
 * message its adapter could not send did not have the exchange its verdict is
 * about; then whether the test case ended; then for the stop. When the adapter
 * has answered, the run asks for the stop before it looks at the answer, a
 * failure among them. The adapter is closed last, and a failure of its close
 * outranks a verdict and a stop.
 */
class TestCaseEnd {
public:
    /// The test case ended, with its verdict and its logs.
    TestCaseEnd(TestCaseResult result) : end_(std::move(result)) {}

    /// The stop ended the run before the test case ended, so it has no verdict.
    TestCaseEnd(StoppedRun run) : end_(std::move(run)) {}

    /// The test system failed, so the run has no verdict, whatever the test case
    /// had come to.
    TestCaseEnd(FailedRun run) : end_(std::move(run)) {}

    /// The result of the test case, where it ended.
    const TestCaseResult *result() const {
        return std::get_if<TestCaseResult>(&end_);
    }

    /// The run, where the stop ended it.
    const StoppedRun *stopped() const {
        return std::get_if<StoppedRun>(&end_);
    }

    /// The run, where the test system failed.
    const FailedRun *failed() const {
        return std::get_if<FailedRun>(&end_);
    }

    /// The lines of the run's log, however it ended.
    const std::vector<LogRecord> &log() const {
        return std::visit([](const auto &end) -> const std::vector<LogRecord> & { return end.log; }, end_);
    }

private:
    std::variant<TestCaseResult, StoppedRun, FailedRun> end_;
};

/// What TestCaseRun::run() throws where the test system failed: the run has no
/// verdict. The exception's text is the failure.
class RunFailed : public std::runtime_error {
public:
    explicit RunFailed(FailedRun run)
        : std::runtime_error(run.failure.text()), run_(std::make_shared<const FailedRun>(std::move(run))) {}

    /// The run that failed.
    const FailedRun &run() const noexcept {
        return *run_;
    }

private:
    // Shared, so that the exception is copied without a throw.
    std::shared_ptr<const FailedRun> run_;
};

class TestCaseRun;
class ComponentContext;

/**
 * @brief A component's machine, as the run drives it (§12.3)
 *
 * Generated from a `test-component`: the backend's statechart machine, with
 * each branch a transition on the round's snapshot event.
 */
class ComponentMachine {
public:
    virtual ~ComponentMachine() = default;

    /// Enter the initial configuration and complete the first macrostep. Every
    /// call the machine makes goes to @p context, which outlives it.
    virtual void start(ComponentContext &context) = 0;

    /// Deliver the round's snapshot event: the machine takes the first branch
    /// whose guard holds on the snapshot (P3) and completes its macrostep (P4),
    /// or takes none.
    virtual void deliverSnapshot() = 0;

    /// The machine has entered a top-level `<final>` (P10).
    virtual bool terminated() const = 0;

    /// A macrostep of the machine was stopped before it ended, which ends the
    /// test case with `error` (docs/adr/0242, D6): the ceiling is the length
    /// the document is proven to take, so no accepted document meets it. A
    /// component that runs no macrostep of its own answers no.
    virtual bool macrostepCut() const {
        return false;
    }
};

/// Builds the machine of a component type, or none for a type it does not make,
/// which ends the run with `error` where a component of that type is created.
using MachineFactory = std::function<std::unique_ptr<ComponentMachine>(const std::string &componentType)>;

/**
 * @brief What a component's machine reads and does through the run (§12.3)
 *
 * One per component; its address does not change while the component lives.
 */
class ComponentContext {
public:
    ComponentContext(TestCaseRun &run, std::string name) : run_(run), name_(std::move(name)) {}

    ComponentContext(const ComponentContext &) = delete;
    ComponentContext &operator=(const ComponentContext &) = delete;

    const std::string &name() const {
        return name_;
    }

    // ── The snapshot, read by the branches' guards (P2) ──────────────

    /// The message the snapshot saw at the head of @p port, or none.
    const Message *snapshotOf(const std::string &port) const;
    /// The snapshot saw @p timer timed out.
    bool timedOut(const std::string &timer) const;
    /// The snapshot saw the PTC @p ptc in `DONE`.
    bool done(const std::string &ptc) const;

    // ── Taking a branch (P4 step 1), the first statement of each ─────

    /// A receive branch: remove the head of @p port, which its content reads
    /// as `_event.data`.
    Message receive(const std::string &port);
    /// A timeout branch: @p timer becomes idle.
    void timeout(const std::string &timer);
    /// A done branch on the PTC @p ptc: nothing is removed (-4 §9.16).
    void doneTaken(const std::string &ptc);

    // ── Statements of the profile ────────────────────────────────────

    void setverdict(Verdict verdict, const std::string &reason);
    void startTimer(const std::string &timer, Duration duration);
    /// `<sce:start-timer durationexpr>` (P7), for @p numerator / @p denominator
    /// seconds from `NOW`, the one fraction a duration's expression of the
    /// module parameters is (docs/SCE_TEST_PROFILE.md §4.7): its microseconds,
    /// truncated toward zero. A denominator of zero is a division by zero and a
    /// negative duration a negative timer value, each a dynamic error (P13) that
    /// starts nothing. The generator proved @p numerator microseconds within
    /// `std::int64_t`.
    void startTimerSeconds(const std::string &timer, std::int64_t numerator, std::int64_t denominator);
    void stopTimer(const std::string &timer);
    void log(const std::string &text);
    /// A dynamic error a statement of the component meets (P13), which its
    /// machine finds itself: the send of a template whose `<sce:replace>`
    /// writes past the end of the byte string it replaces into
    /// (docs/SCE_TEST_PROFILE.md §11.4). The run ends with `error`; @p why is
    /// the machine's own prose, which the test log does not record.
    void dynamicError(const std::string &why);

    // ── Doors (§12.3) ────────────────────────────────────────────────

    /// A send on @p port (P6).
    void send(const std::string &port, Message message);
    /// The start of the invocation that creates the PTC @p ptc (P9).
    void create(const std::string &ptc);
    /// The cancel of that invocation: the PTC is removed (P9).
    void kill(const std::string &ptc);

    // ── Module parameters (§11.5, §11.8) ─────────────────────────────

    /// Hands @p read the module parameters of the run, which it reads into the
    /// variables the component declares as module parameters, before the
    /// component's machine starts. A value the run was not given, or one @p read
    /// refuses as not of the type the component declares, is a dynamic error
    /// (P13): the run ends with `error` and false is returned, so the machine is
    /// not started on a value made up in its place.
    template <typename Read> bool readModuleParameters(Read &&read);

    Instant now() const;

private:
    friend class TestCaseRun;

    TestCaseRun &run_;
    std::string name_;
    std::map<std::string, Port> ports_;
    std::map<std::string, Timer> timers_;
    std::set<std::string> doneSnapshot_;
    Verdict verdict_ = Verdict::None;
    bool branchTaken_ = false;
};

/// What is handed each record of a run's test log as the run writes it
/// (TestCaseRun::withRecordSink()).
using RecordSink = std::function<void(const TestLogRecord &)>;

/**
 * @brief Whoever is told of a run as it goes: what it writes and what crosses its
 *        system adapter, in the order the run makes them
 *
 * Every call is made on the thread that drives the run, and none inside a call of
 * the SystemAdapter. A failure one answers is a failure of the test system: it is
 * kept until the next boundary of a round, as that of a send is, and the first of
 * the two stands. The adapter is asked and handed everything until then. What one
 * throws is no answer: the observer is told no more, and it leaves the run at that
 * boundary.
 */
class RunObserver {
public:
    /// How a call went: none, or the failure of the test system it is.
    using Told = std::optional<RunFailure>;

    virtual ~RunObserver() = default;

    /// The adapter has started the clock of the run, @p clock: the first call of a
    /// run whose test case starts, and none of one whose does not.
    virtual void started(const Clock &clock) = 0;

    /// The run wrote @p record into its test log.
    virtual Told recorded(const TestLogRecord &record) = 0;

    /// @p crossing came in on @p systemPort, as the run takes it at @p at: each
    /// input the adapter handed over in one answer, before the record of any.
    virtual Told taken(Instant at, const std::string &systemPort, const Crossing &crossing) = 0;

    /// The adapter took @p crossing, sent to @p systemPort at @p at: directly after
    /// the record that it was sent.
    virtual Told sent(Instant at, const std::string &systemPort, const Crossing &crossing) = 0;

    /// The adapter did not take @p crossing: the send of it failed, or one before it
    /// had. In the place of sent().
    virtual Told unsent(Instant at, const std::string &systemPort, const Crossing &crossing) = 0;

    /// The run is ending because of the stop: the failure of the test system it was
    /// raised for, or none where whoever raised it asked for the end.
    virtual Told stopped() = 0;
};

namespace detail {

/// The sink of TestCaseRun::withRecordSink(), which is told of the records alone.
class Records final : public RunObserver {
public:
    explicit Records(RecordSink sink) : sink_(std::move(sink)) {}

    void started(const Clock &) override {}

    Told recorded(const TestLogRecord &record) override {
        sink_(record);
        return std::nullopt;
    }

    Told taken(Instant, const std::string &, const Crossing &) override {
        return std::nullopt;
    }

    Told sent(Instant, const std::string &, const Crossing &) override {
        return std::nullopt;
    }

    Told unsent(Instant, const std::string &, const Crossing &) override {
        return std::nullopt;
    }

    Told stopped() override {
        return std::nullopt;
    }

private:
    RecordSink sink_;
};

/// Makes @p call; the failure of the test system it is where the call throws, a
/// fault of the program (docs/adr/0247, D6), and none where it returns.
template <typename Call> std::optional<RunFailure> caught(Call &&call) {
    const std::string stopped = "the program stopped on an exception nothing took";
    try {
        std::forward<Call>(call)();
        return std::nullopt;
    } catch (const std::exception &thrown) {
        return RunFailure{RuntimeFailure::ProgramFault, std::nullopt, stopped + ": " + thrown.what()};
    } catch (...) {
        return RunFailure{RuntimeFailure::ProgramFault, std::nullopt, stopped};
    }
}

}  // namespace detail

/**
 * @brief One run of one test case (§2.3, §3, §4.9 to §4.11, §5)
 *
 * The components run on the calling thread, in the order they were created;
 * §3.2 shows that the order within a round does not change the result.
 */
class TestCaseRun {
public:
    /// @param guard The test case's guard duration (P11), if it has one.
    /// @param moduleParameters The values of the module parameters the
    ///        components read (§11.8): the suite's, with any the caller overrides.
    ///
    /// The run closes @p adapter as it ends (SystemAdapter::close()), so an
    /// adapter is for one run, and it outlives this.
    TestCaseRun(Configuration configuration, MachineFactory factory, SystemAdapter &adapter,
                std::optional<Duration> guard, ModuleParameters moduleParameters = ModuleParameters())
        : configuration_(std::move(configuration)), factory_(std::move(factory)), adapter_(adapter), guard_(guard),
          moduleParameters_(std::move(moduleParameters)) {}

    /// A run an exception left still has its components. Their machines are
    /// destroyed as those of a run that ended are, while what they may write to is
    /// still here, and hand the adapter and the sink nothing.
    ~TestCaseRun() {
        unhanded_ = true;
        const std::unique_ptr<RunObserver> told = std::move(observer_);
        std::exchange(entities_, {}).clear();
    }

    /// Has the run ended with `error` by the round past the most @p maxRounds
    /// states one instant takes (docs/adr/0242, D7); std::nullopt bounds none.
    /// Returns this run.
    TestCaseRun &withMaxRounds(std::optional<std::uint32_t> maxRounds) {
        maxRounds_ = maxRounds;
        return *this;
    }

    TestCaseRun(const TestCaseRun &) = delete;
    TestCaseRun &operator=(const TestCaseRun &) = delete;

    /// Has @p sink handed each record of the test log as the run writes it, in the
    /// order of TestCaseResult::records, which holds the same records as without
    /// it: the sink is given those and no other. Returns this run.
    ///
    /// The sink is called on the thread that called run(), in the middle of what
    /// the run does. So it reaches nothing of the run, and it should not block: the
    /// run waits for it, and on a real clock its timers do not. It is never called
    /// inside a call of the SystemAdapter, nor the adapter inside it, so the two may
    /// share a lock. What it throws leaves the run by its caller as what the adapter
    /// throws that is no TestSystemFailure does: at the next boundary of a round,
    /// the adapter not closed.
    ///
    /// **A message record and the adapter's call of the same message.**
    /// - TestLog::MessageSent on a mapped port comes before SystemAdapter::send() of
    ///   that message, and nothing is written between the two: the last record the
    ///   sink was given when `send` is called is the record of that message.
    /// - TestLog::MessageDetected comes after SystemAdapter::takeInputsDue()
    ///   returned the message, and after it returned every other message due then:
    ///   the records of one answer follow it one by one, in the answer's order.
    ///
    /// A record names the component and its port, not the system port, which is the
    /// one Configuration::mappings maps that port to; a message sent on a port with
    /// no entry there never reaches the adapter. So the n-th `MessageDetected` of a
    /// system port is the n-th message `takeInputsDue` returned for it, and the n-th
    /// `MessageSent` of a system port is the n-th `send` to it, up to the run's first
    /// dynamic error or the first send that failed: a message sent after that has its
    /// record and is not handed on (docs/SCE_TEST_PROFILE.md §12.5).
    TestCaseRun &withRecordSink(RecordSink sink) {
        observer_ = sink ? std::make_unique<detail::Records>(std::move(sink)) : nullptr;
        return *this;
    }

    /// Has @p observer told of the run as it goes, in place of any other, and its
    /// end be without the lines and the records that were told. Returns this run.
    TestCaseRun &toldTo(std::unique_ptr<RunObserver> observer) {
        observer_ = std::move(observer);
        keeps_ = false;
        return *this;
    }

    /// Runs the test case to its end and returns its verdict and logs. Throws
    /// RunFailed where the test system failed, and std::logic_error where this
    /// was run before.
    TestCaseResult run() {
        const TestCaseEnd end = runUnlessStopped(Stop());
        if (const FailedRun *failed = end.failed()) {
            throw RunFailed(*failed);
        }
        // No one else holds the stop of this run.
        return *end.result();
    }

    /// Runs the test case to its end, or until @p stop is raised or the test
    /// system fails, and closes the adapter (TestCaseEnd). Throws
    /// std::logic_error where this was run before.
    ///
    /// The stop is looked for before the run starts, where it asks the adapter
    /// nothing; once the adapter has started the clock, where the run creates no
    /// component and writes no record; at the boundary of each round, before the
    /// first one too; and each time the system adapter has answered. A component
    /// that has taken its branch completes its macrostep. A test case that has
    /// ended by the time of the look has the verdict it ended with.
    ///
    /// An adapter that waits, in SystemAdapter::nextInput() for an input or before
    /// it starts the clock, holds a copy of @p stop and returns when it is raised
    /// (Stop::onStop()), or the run stops only when the wait is over. Nothing of an
    /// answer given once the stop is raised is used, so what the adapter then
    /// answers does not matter: a stop raised during a wait gives a stopped run,
    /// and never the error or the timeout that a wait with no input would, nor the
    /// failure a wait cut short may be taken for.
    ///
    /// An exception of the adapter that is no TestSystemFailure, and any of the
    /// sink, leaves the run from here, one of a send or of the sink at the next
    /// boundary of a round, and the adapter is not closed.
    TestCaseEnd runUnlessStopped(const Stop &stop) {
        beginOnce();
        TestCaseEnd end = runOver(stop);
        // Last, once the run is over: what the close says is of the whole run.
        const std::optional<RunFailure> failure = closed();
        return failure ? TestCaseEnd(failedToClose(end, *failure)) : end;
    }

    /// runUnlessStopped(), where an exception nothing took is a failure of the test
    /// system as well (RuntimeFailure::ProgramFault, docs/adr/0247, D6). It is no
    /// answer of the adapter, which is then not closed: whoever holds it destroys it
    /// once this run is destroyed.
    ///
    /// What the run held when it was thrown stands as it was left, so of a failed
    /// run its records are the ones written until then. It is for a program that
    /// ends with the run.
    TestCaseEnd runCaught(const Stop &stop) {
        beginOnce();
        std::optional<TestCaseEnd> end;
        if (const std::optional<RunFailure> fault =
                detail::caught([this, &end, &stop] { end.emplace(runOver(stop)); })) {
            TestCaseResult written = std::exchange(result_, TestCaseResult{});
            return FailedRun{now_, std::move(written.log), std::move(written.records), *fault, std::nullopt};
        }
        std::optional<RunFailure> failure;
        const std::optional<RunFailure> fault = detail::caught([this, &failure] { failure = closed(); });
        if (fault) {
            failure = fault;
        }
        return failure ? TestCaseEnd(failedToClose(*end, *failure)) : std::move(*end);
    }

private:
    friend class ComponentContext;

    struct Entity {
        /// Which creation this is: a PTC removed and created again in one
        /// round is a new component, which took no snapshot in it.
        std::uint64_t serial = 0;
        std::string type;
        std::unique_ptr<ComponentContext> context;
        std::unique_ptr<ComponentMachine> machine;
        bool terminated = false;
    };

    // ── The run, and what ends it (§12.4) ────────────────────────────

    void beginOnce() {
        if (std::exchange(ran_, true)) {
            throw std::logic_error("a run of a test case is made once, and a second is another TestCaseRun");
        }
    }

    /// Runs the test case until the run is over, the adapter still to be closed.
    TestCaseEnd runOver(const Stop &stop) {
        TestCaseEnd end = endOf(drive(stop));
        if (fault_) {
            // The observer's, of what it was told as the run ended.
            std::rethrow_exception(fault_);
        }
        return end;
    }

    /// Closes the adapter: how that failed, or none.
    std::optional<RunFailure> closed() {
        try {
            adapter_.close();
            return std::nullopt;
        } catch (const TestSystemFailure &stated) {
            return stated.failure();
        }
    }

    /// What ended a run (TestCaseEnd).
    enum class Cause : std::uint8_t { End, Stop, Failure };

    /// Runs the test case until it ends, @p stop is raised or the test system
    /// fails, and answers which.
    Cause drive(const Stop &stop) {
        // Before anything is done, not only before the first round: the start of
        // the MTC may already send to the system under test.
        if (stop.isStopped()) {
            return Cause::Stop;
        }
        const std::optional<Clock> clock = answerOf([this] { return adapter_.start(); }, stop);
        if (!clock) {
            return failure_ ? Cause::Failure : Cause::Stop;
        }
        // What moves `NOW` changes nothing the run does: it goes to the instants
        // the adapter answers, however they come. Whoever is told of the run may
        // have to know.
        tell([&clock](RunObserver &observer) -> RunObserver::Told {
            observer.started(*clock);
            return std::nullopt;
        });
        trace(TestLog::TestCaseStarted{});
        createEntity(MTC_NAME, configuration_.mtcType);
        while (true) {
            if (fault_) {
                std::rethrow_exception(fault_);
            }
            // In this order (TestCaseEnd): a failure outranks the end of the test
            // case, and a test case that ended has its verdict, however soon after
            // it the stop was raised.
            if (failure_) {
                return Cause::Failure;
            }
            if (ended()) {
                return Cause::End;
            }
            if (stop.isStopped()) {
                return Cause::Stop;
            }
            round(stop);
        }
    }

    /// The run is over by @p cause: how it ended, with what it wrote.
    ///
    /// What the run wrote is taken before its components' machines are destroyed,
    /// and the adapter is handed nothing more, so one that logs or sends as it is
    /// destroyed adds nothing to a run that is over.
    TestCaseEnd endOf(Cause cause) {
        unhanded_ = true;
        std::vector<Entity> removed;
        if (cause == Cause::End) {
            // The end of the test case is a record too, which whoever is told of the
            // run may have been the first to fail at.
            removed = finish();
        } else if (cause == Cause::Stop) {
            tell([](RunObserver &observer) { return observer.stopped(); });
        }
        // The observer goes with what was written, and last: letting go of what it
        // holds is a call into its owner.
        const std::unique_ptr<RunObserver> told = std::move(observer_);
        TestCaseResult written = std::exchange(result_, TestCaseResult{});
        removed.clear();
        // Taken out of the run before one is destroyed, so that a machine that
        // looks for another as it goes finds none.
        std::exchange(entities_, {}).clear();
        if (failure_) {
            return FailedRun{now_, std::move(written.log), std::move(written.records), *failure_, std::nullopt};
        }
        if (cause == Cause::Stop) {
            return StoppedRun{now_, std::move(written.log), std::move(written.records)};
        }
        return TestCaseEnd(std::move(written));
    }

    /// The run that had the end @p end, where the adapter was then closed and
    /// failed to for @p failure.
    static FailedRun failedToClose(const TestCaseEnd &end, const RunFailure &failure) {
        if (const TestCaseResult *result = end.result()) {
            return FailedRun{result->endedAt, result->log, result->records, failure, std::nullopt};
        }
        if (const StoppedRun *stopped = end.stopped()) {
            return FailedRun{stopped->stoppedAt, stopped->log, stopped->records, failure, std::nullopt};
        }
        FailedRun failed = *end.failed();
        failed.closeFailure = failure;
        return failed;
    }

    /// What the adapter answers @p ask, or none where @p stop was raised by then
    /// or the test system failed, which failure_ then holds.
    ///
    /// An adapter that a stop woke may answer anything, at once, a failure among
    /// it, and what it then hands over may be cut short; an answer of none does
    /// not mean then that no input will come. Going on would time out every timer
    /// due with an input before it left out, or take the test case for one that
    /// can never end. So the look is here, after the answer and before any of it
    /// is used.
    template <typename Ask> auto answerOf(Ask &&ask, const Stop &stop) -> std::optional<decltype(ask())> {
        std::optional<decltype(ask())> answer;
        std::optional<RunFailure> stated;
        try {
            answer.emplace(ask());
        } catch (const TestSystemFailure &failure) {
            stated = failure.failure();
        } catch (...) {
            unhanded_ = true;
            throw;
        }
        if (stop.isStopped()) {
            return std::nullopt;
        }
        if (stated) {
            failed(*stated);
        }
        return answer;
    }

    /// The test system failed. The first failure is the one the run ends by.
    void failed(const RunFailure &failure) {
        if (!failure_) {
            failure_ = failure;
        }
    }

    /// The exception being handled is no answer of whoever threw it. It is kept until
    /// the next boundary of a round, where it leaves the run, so that no component's
    /// machine, inside which it may have been thrown, sees it. The first is kept.
    void faulted() {
        if (!fault_) {
            fault_ = std::current_exception();
        }
    }

    /// Tells whoever is told of the run, if anyone is, by @p call.
    template <typename Call> void tell(Call &&call) {
        if (!observer_) {
            return;
        }
        RunObserver::Told told;
        try {
            told = std::forward<Call>(call)(*observer_);
        } catch (...) {
            faulted();
            observer_ = nullptr;
        }
        if (told) {
            failed(*told);
        }
    }

    // ── The round (§3.2, §12.4) ──────────────────────────────────────

    /// One round. It is cut short where @p stop is raised while the adapter is
    /// asked, or the adapter fails, which the look at the next boundary then sees.
    /// The failure of a send cuts nothing short: each component completes the
    /// macrostep it is owed.
    void round(const Stop &stop) {
        if (!countRound()) {
            return;
        }
        // Step 2, the update: inputs and timer expiries due at NOW.
        auto due = answerOf([this] { return adapter_.takeInputsDue(now_); }, stop);
        if (!due) {
            return;
        }
        // Each of them crossed, the ones a dynamic error keeps from being delivered
        // among them (docs/adr/0247, D8).
        for (const auto &input : *due) {
            tell([this, &input](RunObserver &observer) { return observer.taken(now_, input.first, input.second); });
        }
        for (auto &[systemPort, crossing] : *due) {
            // docs/adr/0102, section 2.3: nothing more is delivered once a dynamic
            // error ended the run.
            if (result_.error) {
                break;
            }
            deliverInput(systemPort, std::move(crossing));
        }
        for (auto &[name, entity] : entities_) {
            for (auto &[id, timer] : entity.context->timers_) {
                timer.update(now_);
            }
        }
        // Step 3, the snapshot: every waiting component at once.
        std::vector<std::pair<std::string, std::uint64_t>> waiting;
        for (const auto &name : order_) {
            auto found = entities_.find(name);
            if (found == entities_.end() || found->second.terminated) {
                continue;
            }
            ComponentContext &context = *found->second.context;
            for (auto &[id, port] : context.ports_) {
                port.takeSnapshot();
            }
            for (auto &[id, timer] : context.timers_) {
                timer.takeSnapshot();
            }
            context.doneSnapshot_ = done_;
            waiting.emplace_back(name, found->second.serial);
        }
        // Steps 4 and 5: one component at a time, in creation order, each
        // selects on its own snapshot and runs the macrostep of the branch it
        // took. A component removed or terminated earlier in the round does
        // not select, and nothing does once the MTC has terminated (§3.2).
        bool anyTaken = false;
        for (const auto &[name, serial] : waiting) {
            if (ended()) {
                break;
            }
            auto found = entities_.find(name);
            if (found == entities_.end() || found->second.serial != serial || found->second.terminated) {
                continue;
            }
            Entity &entity = found->second;
            entity.context->branchTaken_ = false;
            entity.machine->deliverSnapshot();
            anyTaken = anyTaken || entity.context->branchTaken_;
            failCutMacrostep(name, *entity.machine);
            settle(name);
        }
        if (fault_ || failure_ || ended() || anyTaken) {
            return;
        }
        advance(stop);
    }

    /// Counts the round about to begin at NOW. False where it is one past the
    /// most the test case allows an instant, which ends the run with `error`
    /// before anything of the round is delivered (docs/adr/0242, D7).
    bool countRound() {
        if (!maxRounds_) {
            return true;
        }
        if (roundsAt_ != now_) {
            roundsAt_ = now_;
            rounds_ = 0;
        }
        if (rounds_ == *maxRounds_) {
            failBy(ErrorCause::DynamicError, MTC_NAME,
                   "the instant took more than the " + std::to_string(*maxRounds_) +
                       " rounds the test case allows one");
            return false;
        }
        ++rounds_;
        return true;
    }

    /// The instant of the next timer expiry or of the guard, whichever is first;
    /// none where no timer runs and the test case has no guard.
    std::optional<Instant> until() const {
        std::optional<Instant> next = guard_;
        for (const auto &[name, entity] : entities_) {
            if (entity.terminated) {
                continue;
            }
            for (const auto &[id, timer] : entity.context->timers_) {
                if (auto expiry = timer.expiry()) {
                    next = next ? std::min(*next, *expiry) : *expiry;
                }
            }
        }
        return next;
    }

    /// No branch fired: time advances to the next instant something can
    /// happen at (§3.3), or the test case can never end (P13). Neither where
    /// @p stop was raised by the time the adapter answered, or the adapter failed.
    void advance(const Stop &stop) {
        std::optional<Instant> next = until();
        const auto answer = answerOf([this, &next] { return adapter_.nextInput(next); }, stop);
        if (!answer) {
            return;
        }
        if (const std::optional<Instant> &input = *answer) {
            next = next ? std::min(*next, *input) : *input;
        }
        if (!next) {
            failBy(ErrorCause::NeverEnds, MTC_NAME,
                   "no branch can fire and no instant is pending: the test case can never end");
            return;
        }
        // An input read late may have arrived before `NOW`, which does not go back
        // (docs/adr/0247, D6).
        now_ = std::max(now_, *next);
        if (guard_ && now_ >= *guard_) {
            failBy(ErrorCause::Guard, MTC_NAME,
                   "the test case did not end within its guard of " + std::to_string(*guard_) + " microseconds");
        }
    }

    /// The dynamic error of a macrostep of `name` that `machine` cut.
    void failCutMacrostep(const std::string &name, const ComponentMachine &machine) {
        if (machine.macrostepCut()) {
            fail(name,
                 "a macrostep of '" + name + "' did not end within the microsteps its document is proven to take");
        }
    }

    /// A component that has just run: if it terminated, P10 applies.
    void settle(const std::string &name) {
        auto found = entities_.find(name);
        if (found == entities_.end() || found->second.terminated || !found->second.machine->terminated()) {
            return;
        }
        found->second.terminated = true;
        trace(TestLog::ComponentDone{name, found->second.context->verdict_});
        if (name == MTC_NAME) {
            mtcTerminated_ = true;
            return;
        }
        done_.insert(name);
        record(name, LogKind::Done, "");
    }

    bool ended() const {
        return mtcTerminated_ || result_.error;
    }

    /// The MTC terminated or the run ended in error: every PTC still present is
    /// removed, and the test case verdict is the worst local verdict (P10, P14).
    /// Returns the PTCs it removed.
    std::vector<Entity> finish() {
        std::vector<std::string> ptcs;
        for (const auto &[name, entity] : entities_) {
            if (name != MTC_NAME) {
                ptcs.push_back(name);
            }
        }
        std::vector<Entity> removed;
        for (const auto &name : ptcs) {
            if (auto entity = removeEntity(name)) {
                removed.push_back(std::move(*entity));
            }
        }
        Verdict verdict = removedVerdict_;
        if (auto mtc = entities_.find(MTC_NAME); mtc != entities_.end()) {
            verdict = worse(verdict, mtc->second.context->verdict_);
        }
        if (result_.error) {
            verdict = Verdict::Error;
        }
        result_.verdict = verdict;
        result_.endedAt = now_;
        trace(TestLog::TestCaseEnded{verdict});
        return removed;
    }

    // ── Entities (§2.1, P9) ──────────────────────────────────────────

    void createEntity(const std::string &name, const std::string &type) {
        std::unique_ptr<ComponentMachine> machine = factory_(type);
        if (!machine) {
            fail(name, "is of the component type '" + type + "', which the factory of machines does not make");
            return;
        }
        Entity entity;
        entity.serial = ++created_;
        entity.type = type;
        entity.context = std::make_unique<ComponentContext>(*this, name);
        if (auto ports = configuration_.portsOfType.find(type); ports != configuration_.portsOfType.end()) {
            const auto stated = configuration_.capacitiesOfType.find(type);
            for (const auto &port : ports->second) {
                std::uint32_t capacity = DEFAULT_PORT_CAPACITY;
                if (stated != configuration_.capacitiesOfType.end()) {
                    if (auto of = stated->second.find(port); of != stated->second.end()) {
                        capacity = of->second;
                    }
                }
                entity.context->ports_.try_emplace(port, capacity);
            }
        }
        if (auto timers = configuration_.timersOfType.find(type); timers != configuration_.timersOfType.end()) {
            for (const auto &timer : timers->second) {
                entity.context->timers_[timer];
            }
        }
        entity.machine = std::move(machine);
        ComponentContext &context = *entity.context;
        ComponentMachine &started = *entity.machine;
        entities_.emplace(name, std::move(entity));
        order_.push_back(name);
        record(name, name == MTC_NAME ? LogKind::Start : LogKind::Create, type);
        trace(TestLog::ComponentCreated{name, type});
        started.start(context);
        failCutMacrostep(name, started);
        settle(name);
    }

    void create(const std::string &creator, const std::string &ptc) {
        // Nothing a component does after the run ended in error happens.
        if (result_.error) {
            return;
        }
        auto type = configuration_.ptcTypes.find(ptc);
        if (type == configuration_.ptcTypes.end()) {
            fail(creator, "creates '" + ptc + "', which the configuration does not declare");
            return;
        }
        if (entities_.count(ptc) != 0) {
            fail(creator, "creates '" + ptc + "', which is already present");
            return;
        }
        done_.erase(ptc);
        createEntity(ptc, type->second);
    }

    /// The kill of the PTC @p ptc (P9). A PTC that is present is removed and
    /// the test log records its kill (docs/SCE_TEST_PROFILE.md §12.5); the
    /// kill of one that is not present removes nothing and writes nothing.
    void kill(const std::string &ptc) {
        if (const auto removed = removeEntity(ptc)) {
            trace(TestLog::ComponentKilled{ptc});
        }
    }

    /// Removes a PTC: its local verdict still counts (-4 §9.29a.2), and its
    /// ports are gone, so a send to one of them is an error. Returns it, whose
    /// machine the caller destroys; none when no component of that name is
    /// present.
    std::optional<Entity> removeEntity(const std::string &name) {
        auto found = entities_.find(name);
        if (found == entities_.end()) {
            return std::nullopt;
        }
        std::optional<Entity> removed(std::move(found->second));
        entities_.erase(found);
        removedVerdict_ = worse(removedVerdict_, removed->context->verdict_);
        record(name, LogKind::Kill, "");
        order_.erase(std::remove(order_.begin(), order_.end(), name), order_.end());
        done_.erase(name);
        return removed;
    }

    // ── Ports (§2.2, P6) ─────────────────────────────────────────────

    /// Why an append to the port @p port of @p component, whose queue holds its
    /// @p capacity already, ends the run (docs/adr/0242, D8).
    static std::string fullQueue(const std::string &component, const std::string &port, std::uint32_t capacity) {
        return "the queue of the port '" + port + "' of '" + component + "' holds its " + std::to_string(capacity) +
               " messages and takes no more";
    }

    void send(const std::string &sender, const std::string &port, Message message) {
        // Nothing a component does after the run ended in error happens: a
        // system under test would be sent what no test case says.
        if (result_.error) {
            return;
        }
        const Endpoint from{sender, port};
        record(sender, LogKind::Send, port + " " + message.event);
        trace(TestLog::MessageSent{sender, port, message.value.typeName(), message.value.canonical()});
        for (const auto &[a, b] : configuration_.connections) {
            if (a == from || b == from) {
                const Endpoint &to = a == from ? b : a;
                auto peer = entities_.find(to.component);
                if (peer == entities_.end()) {
                    fail(sender, "sends on '" + port + "', whose peer '" + to.component + "' is not present");
                    return;
                }
                Port &queue = peer->second.context->ports_[to.port];
                if (!queue.enqueue(std::move(message))) {
                    fail(sender, fullQueue(to.component, to.port, queue.capacity()));
                }
                return;
            }
        }
        for (const auto &[endpoint, systemPort] : configuration_.mappings) {
            if (endpoint == from) {
                hand(systemPort, std::move(message));
                return;
            }
        }
        fail(sender, "sends on '" + port + "', which is neither connected nor mapped");
    }

    /// Hands the adapter a message sent to @p systemPort. After a send that failed
    /// the adapter is handed nothing: a system under test that got the second of
    /// two messages and not the first would have seen an exchange no test case
    /// describes (docs/adr/0247, D8).
    void hand(const std::string &systemPort, const Crossing &crossing) {
        if (!unhanded_) {
            try {
                adapter_.send(systemPort, crossing, now_);
            } catch (const TestSystemFailure &stated) {
                unhanded_ = true;
                failed(stated.failure());
            } catch (...) {
                unhanded_ = true;
                faulted();
            }
        }
        // It crossed where the adapter is handed the next one still.
        tell([this, &systemPort, &crossing](RunObserver &observer) {
            return unhanded_ ? observer.unsent(now_, systemPort, crossing) : observer.sent(now_, systemPort, crossing);
        });
    }

    void deliverInput(const std::string &systemPort, Crossing crossing) {
        for (const auto &[endpoint, mapped] : configuration_.mappings) {
            if (mapped != systemPort) {
                continue;
            }
            auto component = entities_.find(endpoint.component);
            if (component == entities_.end()) {
                fail(endpoint.component, "an input on system port '" + systemPort + "' found no component");
                return;
            }
            std::optional<Message> message = readInput(endpoint.component, systemPort, std::move(crossing));
            if (!message) {
                return;
            }
            // docs/adr/0102, section 2.4: the input is recorded as it is queued, before any snapshot of
            // the round.
            TestLog::MessageDetected detected{endpoint.component, endpoint.port, message->value.typeName(),
                                              message->value.canonical()};
            Port &queue = component->second.context->ports_[endpoint.port];
            if (!queue.enqueue(std::move(*message))) {
                fail(endpoint.component, fullQueue(endpoint.component, endpoint.port, queue.capacity()));
                return;
            }
            trace(std::move(detected));
            return;
        }
        fail(MTC_NAME, "an input on system port '" + systemPort + "', which no port maps");
    }

    /// The message an input that crossed as @p crossing on @p systemPort puts into
    /// the queue of its port. None where the input is a dynamic error of
    /// @p component, the component the port is mapped to, which ends the run: octets
    /// of a type that is no codec type of the configuration, and a value of another
    /// C++ type than the configuration's unit gives the message type
    /// (PortMessage), which no template would match and nothing would say why.
    std::optional<Message> readInput(const std::string &component, const std::string &systemPort, Crossing crossing) {
        const std::string type = typeNameOf(crossing);
        const std::string input = "an input of '" + type + "' on system port '" + systemPort + "' ";
        auto *message = std::get_if<Message>(&crossing);
        if (message == nullptr) {
            fail(component, input + "comes as octets, and '" + type + "' is no codec type of the configuration");
            return std::nullopt;
        }
        if (const PortMessage *declared = messageType(type); declared != nullptr && !declared->holds(message->value)) {
            fail(component, input + "is a value of another C++ type than the configuration's unit gives '" + type +
                                "': make the message with the unit");
            return std::nullopt;
        }
        return std::move(*message);
    }

    /// The message type @p typeName of the configuration's system ports, where they
    /// carry it as its value.
    const PortMessage *messageType(const std::string &typeName) const {
        for (const SystemPort &port : configuration_.systemPorts) {
            for (const std::vector<PortMessage> *list : {&port.inputs, &port.outputs}) {
                for (const PortMessage &type : *list) {
                    if (type.typeName == typeName && type.holds != nullptr) {
                        return &type;
                    }
                }
            }
        }
        return nullptr;
    }

    // ── The verdict and the log (§5, §12.5) ──────────────────────────

    /// A dynamic error (P13): the run ends with `error`.
    void fail(const std::string &component, const std::string &why) {
        failBy(ErrorCause::DynamicError, component, why);
    }

    /// The test case cannot be carried out as its documents say, by @p cause: the
    /// run ends with `error`. The test log records the verdict without @p why,
    /// which is this runtime's own prose.
    void failBy(ErrorCause cause, const std::string &component, const std::string &why) {
        record(component, LogKind::Error, why);
        trace(TestLog::VerdictSet{component, Verdict::Error, std::nullopt});
        // Set after the record of it, which is the last the test log holds
        // before the test case ends.
        if (!result_.error) {
            result_.error = TestCaseError{cause, component, why};
        }
    }

    void record(const std::string &component, LogKind kind, std::string detail) {
        if (!keeps_) {
            return;
        }
        result_.log.push_back(LogRecord{now_, component, kind, std::move(detail)});
    }

    /// A record of the test log, at `NOW`: told to whoever is told of the run, and
    /// kept where its end is to hold it. The one place a record is written.
    void trace(TestLogEvent event) {
        // Once the run ended in error, the test log holds nothing more of what
        // a component does, only that the test case ended.
        if (result_.error && !std::holds_alternative<TestLog::TestCaseEnded>(event)) {
            return;
        }
        TestLogRecord written{now_, std::move(event)};
        tell([&written](RunObserver &observer) { return observer.recorded(written); });
        if (keeps_) {
            result_.records.push_back(std::move(written));
        }
    }

    Configuration configuration_;
    MachineFactory factory_;
    SystemAdapter &adapter_;
    std::optional<Duration> guard_;
    std::optional<std::uint32_t> maxRounds_;
    /// The rounds begun at roundsAt_, counted where there is a bound.
    std::uint32_t rounds_ = 0;
    Instant roundsAt_ = 0;
    ModuleParameters moduleParameters_;

    Instant now_ = 0;
    std::uint64_t created_ = 0;
    std::map<std::string, Entity> entities_;
    std::vector<std::string> order_;
    std::set<std::string> done_;
    Verdict removedVerdict_ = Verdict::None;
    bool mtcTerminated_ = false;
    /// The failure of the test system the run ends by at the next boundary of a
    /// round: the first.
    std::optional<RunFailure> failure_;
    /// What a send threw that is no failure of the test system, or the observer,
    /// which leaves the run there.
    std::exception_ptr fault_;
    /// The adapter is handed nothing more: a send failed, or the run is over.
    bool unhanded_ = false;
    /// Who is told of the run; none where nobody asked, once it has thrown, and once
    /// the run is over.
    std::unique_ptr<RunObserver> observer_;
    /// The end of the run holds what it wrote.
    bool keeps_ = true;
    /// The run was made.
    bool ran_ = false;
    TestCaseResult result_;
};

// ── ComponentContext, which forwards to its run ──────────────────────

inline const Message *ComponentContext::snapshotOf(const std::string &port) const {
    auto found = ports_.find(port);
    return found == ports_.end() ? nullptr : found->second.snapshot();
}

inline bool ComponentContext::timedOut(const std::string &timer) const {
    auto found = timers_.find(timer);
    return found != timers_.end() && found->second.snapshotTimedOut();
}

inline bool ComponentContext::done(const std::string &ptc) const {
    return doneSnapshot_.count(ptc) != 0;
}

inline Message ComponentContext::receive(const std::string &port) {
    branchTaken_ = true;
    Message message = ports_.at(port).removeHead();
    run_.record(name_, LogKind::Receive, port + " " + message.event);
    run_.trace(TestLog::MessageReceived{name_, port, message.value.typeName(), message.value.canonical()});
    return message;
}

inline void ComponentContext::timeout(const std::string &timer) {
    branchTaken_ = true;
    timers_.at(timer).timeoutTaken();
    run_.record(name_, LogKind::Timeout, timer);
    run_.trace(TestLog::TimerTimedOut{name_, timer});
}

inline void ComponentContext::doneTaken(const std::string &ptc) {
    branchTaken_ = true;
    (void)ptc;
}

inline void ComponentContext::setverdict(Verdict verdict, const std::string &reason) {
    verdict_ = worse(verdict_, verdict);
    run_.record(name_, LogKind::Verdict, std::string(verdictName(verdict)) + (reason.empty() ? "" : " " + reason));
    run_.trace(TestLog::VerdictSet{name_, verdict, reason.empty() ? std::nullopt : std::optional<std::string>(reason)});
}

inline void ComponentContext::startTimer(const std::string &timer, Duration duration) {
    timers_[timer].start(run_.now_, duration);
    run_.trace(TestLog::TimerStarted{name_, timer, duration});
}

inline void ComponentContext::startTimerSeconds(const std::string &timer, std::int64_t numerator,
                                                std::int64_t denominator) {
    constexpr std::int64_t microsecondsPerSecond = 1000000;
    if (denominator == 0) {
        dynamicError("the duration of the timer '" + timer + "' divides by zero");
        return;
    }
    const Duration duration = numerator * microsecondsPerSecond / denominator;
    if (duration < 0) {
        dynamicError("the duration of the timer '" + timer + "' is negative: " + std::to_string(duration) +
                     " microseconds");
        return;
    }
    startTimer(timer, duration);
}

/// The test log records the stop of a running timer; the stop of one that is
/// not running changes nothing.
inline void ComponentContext::stopTimer(const std::string &timer) {
    Timer &binding = timers_[timer];
    const bool running = binding.status() == TimerStatus::Running;
    binding.stop();
    if (running) {
        run_.trace(TestLog::TimerStopped{name_, timer});
    }
}

inline void ComponentContext::log(const std::string &text) {
    run_.record(name_, LogKind::Log, text);
    run_.trace(TestLog::Log{name_, text});
}

inline void ComponentContext::dynamicError(const std::string &why) {
    run_.fail(name_, why);
}

inline void ComponentContext::send(const std::string &port, Message message) {
    run_.send(name_, port, std::move(message));
}

inline void ComponentContext::create(const std::string &ptc) {
    run_.create(name_, ptc);
}

inline void ComponentContext::kill(const std::string &ptc) {
    run_.kill(ptc);
}

template <typename Read> bool ComponentContext::readModuleParameters(Read &&read) {
    try {
        const ModuleParameters &given = run_.moduleParameters_;
        std::forward<Read>(read)(given);
        return true;
    } catch (const std::exception &refused) {
        run_.fail(name_, refused.what());
        return false;
    }
}

inline Instant ComponentContext::now() const {
    return run_.now_;
}

/**
 * @brief Whether a receive branch with a template matches the snapshot of
 *        @p context (P2, docs/SCE_TEST_PROFILE.md §12.3)
 *
 * The snapshot saw a message at the head of @p port, under @p event, the event
 * name of the template's record, whose value is a `Value`, and @p matches, the
 * template's `match` bound to its arguments, holds of that value. A message of
 * another record, or one whose value is of another type, does not match.
 */
template <typename Value, typename Matches>
bool receives(const ComponentContext &context, const std::string &port, const std::string &event, Matches &&matches) {
    const Message *head = context.snapshotOf(port);
    if (head == nullptr || head->event != event) {
        return false;
    }
    const Value *value = head->value.as<Value>();
    return value != nullptr && std::forward<Matches>(matches)(*value);
}

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_TEST_CASE_RUN_H
