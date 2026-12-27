// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The program of a generated suite linked with a system adapter (docs/adr/0247, D1),
// which does what a script says: what an exchange of the protocol `sce-test-run.v1`
// says its adapter does, or what a live link and a process of its own do to a run.
// tests/CMakeLists.txt registers the two tests that start it:
// `suite_programs_hold_the_exchanges_of_a_test_manager` and
// `the_example_of_a_manager_runs_the_programs_of_the_suites`.
//
// A command line has `--managed` alone, so the variable `SCE_SCRIPTED_ADAPTER` names
// the script. The script says the suite too. Where it opens a test link,
// `SCE_SCRIPTED_LINK` is the address it listens at.
//
//     SCE_SCRIPTED_ADAPTER=<script> scripted_adapter_runner --managed
//
// The Rust twin is backends/rust/suite-runners/src/bin/scripted_adapter_runner.rs, whose
// scripts these are. It is of a POSIX system: on any other a program refuses a test
// manager (D11).

#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <spawn.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <unistd.h>

#include <cerrno>
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <functional>
#include <iostream>
#include <iterator>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <thread>
#include <utility>
#include <vector>

#include "answers_the_job.h"
#include "bench_suite.h"
#include "completes_in_time.h"
#include "job_suite.h"
#include "nested_case.h"
#include "nested_suite.h"
#include "runtime_suite.h"
#include "test/RealClock.h"
#include "test/Runner.h"
#include "test/SystemAdapter.h"
#include "test/Trace.h"

extern char **environ;

namespace {

using SCE::Test::AdapterFactory;
using SCE::Test::AdapterFailure;
using SCE::Test::Clock;
using SCE::Test::Crossing;
using SCE::Test::Instant;
using SCE::Test::RealClock;
using SCE::Test::Stop;
using SCE::Test::StopCallback;
using SCE::Test::Suite;
using SCE::Test::SystemAdapter;
using SCE::Test::TestBed;
using SCE::Test::TestCase;
using SCE::Test::TestSystemFailure;
using SCE::Test::Trace;
using SCE::Test::TraceAdapter;

/// The variable that names the script.
constexpr const char *SCRIPT = "SCE_SCRIPTED_ADAPTER";

/// The variable that has the address the test link of a script listens at.
constexpr const char *LINK = "SCE_SCRIPTED_LINK";

/// The longest a script waits for what ends it, so that a run nobody ends leaves no
/// process behind. The tests wait for less.
constexpr std::chrono::seconds AT_MOST{150};

/// How long the system under test takes to answer, on the clock of the machine.
constexpr std::chrono::milliseconds ANSWERS_AFTER{30};

/// The trace `name` of the corpus, under the fixtures of the test profile.
Trace traceOfTheCorpus(const std::string &name) {
    const std::string path = std::string(SCE_TEST_PROFILE_FIXTURES) + "/" + name;
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        throw std::runtime_error(path + " cannot be read");
    }
    return Trace::parse(std::string(std::istreambuf_iterator<char>(file), {}));
}

/// When a wait until `until` is over: as `clock` says that instant has come, or, where
/// there is none, after as long as a script may wait.
std::chrono::steady_clock::time_point overAt(const RealClock &clock, std::optional<Instant> until) {
    return until ? clock.timeOf(*until) : std::chrono::steady_clock::now() + AT_MOST;
}

/// An adapter that takes what it is sent and does what its script says. One that is told
/// nothing takes everything and never answers.
class Scripted : public SystemAdapter {
public:
    /// What it does in a wait once it has handed the run all of its inputs.
    using Then = std::function<void(const Scripted &, std::optional<Instant>)>;

    explicit Scripted(const TestBed &bed) : stop_(bed.stop) {}

    /// Has its link fail with `words` once it has taken `count` messages.
    void takesOnly(std::size_t count, const std::string &words) {
        takes_ = Takes{count, TestSystemFailure(AdapterFailure::AdapterFailed, words).on("sut")};
    }

    /// Has it hand the run the first input of the trace `name`, a trace of `testCase`.
    void answers(const std::string &name, const TestCase &testCase) {
        Trace trace = traceOfTheCorpus(name);
        trace.inputs.erase(trace.inputs.begin() + 1, trace.inputs.end());
        inputs_ = std::make_unique<TraceAdapter>(trace, testCase.inputs);
    }

    void then(Then then) {
        then_ = std::move(then);
    }

    /// Has it answer its next wait with `failure`.
    void thenFails(TestSystemFailure failure) {
        then([failure = std::move(failure)](const Scripted &, std::optional<Instant>) { throw failure; });
    }

    /// Has it answer `failure` as it closes.
    void failsToClose(TestSystemFailure failure) {
        closes_ = std::move(failure);
    }

    /// Waits until `until` has come, or for as long as a script may, and no longer than
    /// until the run is stopped.
    void waitUntil(std::optional<Instant> until) const {
        std::mutex mutex;
        std::condition_variable raises;
        bool raised = false;
        // Taken back with the lock free, since the lock is the later of the two.
        const StopCallback onStop = stop_.onStop([&] {
            {
                const std::lock_guard<std::mutex> lock(mutex);
                raised = true;
            }
            raises.notify_all();
        });
        std::unique_lock<std::mutex> lock(mutex);
        // By the time and by the stop alike, the wait is over.
        raises.wait_until(lock, overAt(clock_, until), [&raised] { return raised; });
    }

    Clock start() override {
        clock_ = RealClock::start();
        return clock_.clock();
    }

    void send(const std::string &, const Crossing &, Instant) override {
        if (!takes_) {
            return;
        }
        if (takes_->left == 0) {
            throw takes_->failure;
        }
        --takes_->left;
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        if (inputs_ != nullptr) {
            if (const std::optional<Instant> at = inputs_->nextInput(until)) {
                waitUntil(at);
                return at;
            }
        }
        then_(*this, until);
        return std::nullopt;
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        if (inputs_ == nullptr) {
            return {};
        }
        return inputs_->takeInputsDue(now);
    }

    void close() override {
        if (closes_) {
            throw *closes_;
        }
    }

private:
    /// How many messages it takes, and the failure the next one meets.
    struct Takes {
        std::size_t left;
        TestSystemFailure failure;
    };

    RealClock clock_ = RealClock::start();
    Stop stop_;
    /// None where it takes every message.
    std::optional<Takes> takes_;
    /// What it hands the run, each at its instant; none where it has nothing.
    std::unique_ptr<TraceAdapter> inputs_;
    /// Has nothing more for the run, and says so when the instant it is asked for has
    /// come or the run is stopped.
    Then then_ = [](const Scripted &adapter, std::optional<Instant> until) { adapter.waitUntil(until); };
    /// None where it closes without a failure.
    std::optional<TestSystemFailure> closes_;
};

/// What makes a Scripted that does what `tells` tells it.
AdapterFactory scripted(std::function<void(Scripted &)> tells) {
    return [tells = std::move(tells)](const TestBed &bed) {
        auto adapter = std::make_unique<Scripted>(bed);
        tells(*adapter);
        return adapter;
    };
}

/// What makes no adapter, and says `failure`.
AdapterFactory failing(TestSystemFailure failure) {
    return [failure = std::move(failure)](const TestBed &) -> std::unique_ptr<SystemAdapter> { throw failure; };
}

/// Prints on the standard output and reads the standard input to its end, itself and by
/// a child, which has the two its parent has.
void printAndRead() {
    std::cout << "the adapter prints" << std::endl;
    const std::string read(std::istreambuf_iterator<char>(std::cin), {});
    std::cout << "the adapter read " << read.size() << " bytes" << std::endl;
    if (std::system("echo 'a child prints'; cat; echo 'a child read to the end'") != 0) {
        throw std::runtime_error("the child did not come to its end");
    }
}

/// An adapter whose link has a thread that receives, as one of a real link has: the
/// thread stamps what arrives with the clock of the run, and the adapter waits for it.
class Hearing : public SystemAdapter {
public:
    explicit Hearing(const TestBed &bed) : stop_(bed.stop) {
        const Trace trace = traceOfTheCorpus("runtime/traces/answers_the_job.json");
        const SCE::Test::TraceMessage &input = trace.inputs.front();
        const TestCase testCase = SCE::Generated::AnswersTheJob::testCase();
        answer_ = Answer{input.port, testCase.inputs(input.port, input.messageType, input.payload)};
    }

    ~Hearing() override {
        if (link_.joinable()) {
            link_.join();
        }
    }

    Hearing(const Hearing &) = delete;
    Hearing &operator=(const Hearing &) = delete;

    Clock start() override {
        clock_ = RealClock::start();
        return clock_.clock();
    }

    void send(const std::string &, const Crossing &, Instant) override {
        if (link_.joinable()) {
            throw std::logic_error("one job is asked for");
        }
        link_ = std::thread([this] {
            std::this_thread::sleep_for(ANSWERS_AFTER);
            {
                const std::lock_guard<std::mutex> lock(mutex_);
                heard_ = clock_.now();
            }
            hears_.notify_all();
        });
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        // Taken back with the lock free, since the lock is the later of the two.
        const StopCallback onStop = stop_.onStop([this] {
            {
                const std::lock_guard<std::mutex> lock(mutex_);
                stopped_ = true;
            }
            hears_.notify_all();
        });
        std::unique_lock<std::mutex> lock(mutex_);
        hears_.wait_until(lock, overAt(clock_, until), [this] { return stopped_ || heard_.has_value(); });
        arrived_ = std::exchange(heard_, std::nullopt);
        return arrived_;
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        std::vector<std::pair<std::string, Crossing>> due;
        if (arrived_ && *arrived_ <= now) {
            // For the test, which holds the instant of the crossing to it.
            std::cerr << "arrived at " << *arrived_ << std::endl;
            due.emplace_back(answer_->port, answer_->crossing);
            arrived_.reset();
        }
        return due;
    }

    void close() override {}

private:
    /// The answer to the job.
    struct Answer {
        std::string port;
        Crossing crossing;
    };

    RealClock clock_ = RealClock::start();
    Stop stop_;
    std::optional<Answer> answer_;
    /// Stands for the link.
    std::thread link_;
    std::mutex mutex_;
    std::condition_variable hears_;
    /// The instant the answer arrived at, once it has, as the thread says it; and
    /// whether the run is stopped. Both are read and written under `mutex_`.
    std::optional<Instant> heard_;
    bool stopped_ = false;
    /// The instant of the arrival the run is told of and has not taken.
    std::optional<Instant> arrived_;
};

/// The answer of a call that did what it was asked; std::system_error where it says that
/// it did not.
template <typename Answer> Answer done(Answer answer) {
    if (answer < 0) {
        throw std::system_error(errno, std::generic_category());
    }
    return answer;
}

/// A descriptor, closed as this ends.
class Descriptor {
public:
    explicit Descriptor(int number) : number_(number) {}

    Descriptor(Descriptor &&other) noexcept : number_(std::exchange(other.number_, -1)) {}

    Descriptor &operator=(Descriptor &&other) noexcept {
        std::swap(number_, other.number_);
        return *this;
    }

    ~Descriptor() {
        if (number_ >= 0) {
            ::close(number_);
        }
    }

    int number() const {
        return number_;
    }

private:
    int number_;
};

/// A TCP socket no child inherits, and whose peer that is gone ends no write by a signal.
Descriptor tcpSocket() {
    Descriptor made(done(::socket(AF_INET, SOCK_STREAM, 0)));
    done(::fcntl(made.number(), F_SETFD, FD_CLOEXEC));
#ifdef SO_NOSIGPIPE
    const int on = 1;
    done(::setsockopt(made.number(), SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on));
#endif
    return made;
}

/// An address of this machine alone, with a port the system chooses.
sockaddr_in loopback() {
    sockaddr_in address{};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    return address;
}

/// A socket that listens at `address`; std::system_error where it cannot.
Descriptor listeningAt(const sockaddr_in &address) {
    Descriptor listener = tcpSocket();
    // So that the connections of a run before this one, which the system keeps a while,
    // do not hold the address. A socket that listens there does.
    const int on = 1;
    done(::setsockopt(listener.number(), SOL_SOCKET, SO_REUSEADDR, &on, sizeof on));
    done(::bind(listener.number(), reinterpret_cast<const sockaddr *>(&address), sizeof address));
    done(::listen(listener.number(), 1));
    return listener;
}

/// The address `listener` listens at.
sockaddr_in addressOf(const Descriptor &listener) {
    sockaddr_in address{};
    socklen_t size = sizeof address;
    done(::getsockname(listener.number(), reinterpret_cast<sockaddr *>(&address), &size));
    return address;
}

/// A connection to `peer`; std::system_error where there is none.
Descriptor connectedTo(const sockaddr_in &peer) {
    Descriptor stream = tcpSocket();
    done(::connect(stream.number(), reinterpret_cast<const sockaddr *>(&peer), sizeof peer));
    return stream;
}

/// Writes `octets` to `stream`; std::system_error where they cannot be written.
void writeAll(const Descriptor &stream, std::string_view octets) {
#ifdef MSG_NOSIGNAL
    constexpr int FLAGS = MSG_NOSIGNAL;
#else
    constexpr int FLAGS = 0;
#endif
    while (!octets.empty()) {
        const ssize_t written = done(::send(stream.number(), octets.data(), octets.size(), FLAGS));
        octets.remove_prefix(static_cast<std::size_t>(written));
    }
}

/// The test link of a script, which listens at the address LINK has.
Descriptor openedLink() {
    const char *named = std::getenv(LINK);
    const std::string text = named == nullptr ? "" : named;
    const std::size_t colon = text.rfind(':');
    sockaddr_in address{};
    address.sin_family = AF_INET;
    if (colon == std::string::npos || ::inet_pton(AF_INET, text.substr(0, colon).c_str(), &address.sin_addr) != 1) {
        throw std::invalid_argument(std::string(LINK) + " is no address: '" + text + "'");
    }
    address.sin_port = htons(static_cast<std::uint16_t>(std::stoul(text.substr(colon + 1))));
    try {
        return listeningAt(address);
    } catch (const std::system_error &refused) {
        throw TestSystemFailure(AdapterFailure::TestLinkUnavailable, refused.code().message()).on("sut");
    }
}

/// A child that has `link` open and does not end by itself, as a tool an adapter starts
/// to serve a link does where nobody ends it.
pid_t leftOn(const Descriptor &link) {
    const auto spawned = [](int refused) {
        if (refused != 0) {
            throw std::system_error(refused, std::generic_category(), "a child starts");
        }
    };
    posix_spawn_file_actions_t actions;
    spawned(::posix_spawn_file_actions_init(&actions));
    // The copy is one the child keeps, whatever the first is.
    spawned(::posix_spawn_file_actions_adddup2(&actions, link.number(), STDIN_FILENO));
    std::string program = "sleep";
    std::string seconds = std::to_string(AT_MOST.count());
    char *const args[] = {program.data(), seconds.data(), nullptr};
    pid_t child = 0;
    spawned(::posix_spawnp(&child, program.c_str(), &actions, nullptr, args, environ));
    ::posix_spawn_file_actions_destroy(&actions);
    return child;
}

/// An address of this machine nobody listens at: one a listener has just let go of.
sockaddr_in nobodyListens() {
    return addressOf(listeningAt(loopback()));
}

/// An adapter whose link is a TCP connection, to a peer that never answers.
class Link : public SystemAdapter {
public:
    /// One that opens its link to `peer` with the first message.
    Link(const TestBed &bed, const sockaddr_in &peer) : silence_(bed), peer_(peer) {}

    /// One whose link `stream` is open.
    Link(const TestBed &bed, Descriptor stream) : silence_(bed), peer_(), stream_(std::move(stream)) {}

    Clock start() override {
        return silence_.start();
    }

    /// What the system under test does to the link is its behaviour: the message is
    /// taken, whether it is refused or its end is closed (docs/adr/0247, D6). Every other
    /// error is the test bed's.
    void send(const std::string &systemPort, const Crossing &, Instant) override {
        try {
            if (!stream_) {
                stream_.emplace(connectedTo(peer_));
            }
            writeAll(*stream_, "a job");
        } catch (const std::system_error &error) {
            const std::error_code code = error.code();
            if (code == std::errc::connection_refused || code == std::errc::connection_reset ||
                code == std::errc::connection_aborted || code == std::errc::broken_pipe) {
                // For the test, which holds the script to have met the peer's end.
                std::cerr << "the peer took nothing: " << code.message() << std::endl;
                return;
            }
            throw TestSystemFailure(AdapterFailure::AdapterFailed, code.message()).on(systemPort);
        }
        throw std::logic_error("this peer takes nothing");
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        return silence_.nextInput(until);
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        return silence_.takeInputsDue(now);
    }

    void close() override {
        stream_.reset();
    }

private:
    Scripted silence_;
    sockaddr_in peer_;
    /// None before it is opened.
    std::optional<Descriptor> stream_;
};

/// A link whose peer has closed its end, of which the machine has heard.
Descriptor closedByItsPeer() {
    std::optional<Descriptor> listener(listeningAt(loopback()));
    Descriptor stream = connectedTo(addressOf(*listener));
    {
        // It takes the link and is gone.
        const Descriptor peer(done(::accept(listener->number(), nullptr, nullptr)));
    }
    listener.reset();
    char octet = 0;
    if (done(::read(stream.number(), &octet, 1)) != 0) {
        throw std::logic_error("the peer wrote nothing");
    }
    // The first octets after it draw the refusal of the peer's machine, which the next
    // ones meet.
    try {
        while (true) {
            writeAll(stream, "is anybody there?");
            std::this_thread::yield();
        }
    } catch (const std::system_error &) {
        return stream;
    }
}

/// A script: the suite its program is of, and what makes its adapter.
struct Script {
    const char *name;
    Suite (*suite)();
    AdapterFactory adapters;
};

/// The scripts, by the names the exchanges and the live checks have.
std::vector<Script> scripts() {
    const auto runtime = &SCE::Generated::RuntimeSuite::suite;
    const auto answersTheJob = [](Scripted &adapter) {
        adapter.answers("runtime/traces/answers_the_job.json", SCE::Generated::AnswersTheJob::testCase());
    };
    const AdapterFactory isSilent = scripted([](Scripted &) {});
    return {
        {"cannot_open_the_test_link", runtime,
         failing(TestSystemFailure(AdapterFailure::TestLinkUnavailable, "the local address is in use").on("sut"))},
        {"does_not_reach_the_upper_tester", runtime,
         failing(
             TestSystemFailure(AdapterFailure::UpperTesterUnreachable, "no answer from the upper tester within 5 s"))},
        {"cannot_send_in_the_middle_of_a_run", &SCE::Generated::BenchSuite::suite,
         scripted([](Scripted &adapter) { adapter.takesOnly(1, "the network interface of the link went down"); })},
        {"fails_in_its_adapter", runtime, scripted([](Scripted &adapter) {
             adapter.takesOnly(0, "the program has no permission to send on the interface");
         })},
        {"is_not_read_fast_enough", runtime, isSilent},
        {"is_stopped_by_a_request", runtime, isSilent},
        {"is_stopped_by_the_end_of_its_input", runtime, isSilent},
        {"is_written_a_line_that_is_no_stop", runtime, isSilent},
        {"loses_its_recorder", runtime, scripted([answersTheJob](Scripted &adapter) {
             answersTheJob(adapter);
             adapter.failsToClose(
                 TestSystemFailure(AdapterFailure::RecorderFailed, "the capture ended before it was written out"));
         })},
        {"loses_the_upper_tester", &SCE::Generated::JobSuite::suite, scripted([](Scripted &adapter) {
             adapter.answers("runs/job_suite/traces/completes_in_time.json",
                             SCE::Generated::CompletesInTime::testCase());
             adapter.thenFails(
                 TestSystemFailure(AdapterFailure::UpperTesterLost, "the upper tester closed its connection"));
         })},
        {"loses_what_it_was_to_observe", &SCE::Generated::NestedSuite::suite, scripted([](Scripted &adapter) {
             adapter.answers("runs/nested_suite/traces/nested_case.json", SCE::Generated::NestedCase::testCase());
             adapter.thenFails(TestSystemFailure(AdapterFailure::ObservationIncomplete,
                                                 "the buffer of the capture was full and 12 messages were dropped")
                                   .on("sut"));
         })},
        {"meets_a_fault_of_its_own", runtime, scripted([](Scripted &adapter) {
             adapter.then(
                 [](const Scripted &, std::optional<Instant>) { throw std::out_of_range("index out of range"); });
         })},
        {"prints_and_starts_a_child", runtime, scripted([answersTheJob](Scripted &adapter) {
             printAndRead();
             answersTheJob(adapter);
         })},
        // Leaves its wait by the stop of its run alone.
        {"outlives_its_manager", runtime, scripted([](Scripted &adapter) {
             adapter.then([](const Scripted &waiting, std::optional<Instant>) { waiting.waitUntil(std::nullopt); });
         })},
        // Waits as one that hears no stop.
        {"does_not_hear_its_stop", runtime, scripted([](Scripted &adapter) {
             adapter.then([](const Scripted &, std::optional<Instant>) { std::this_thread::sleep_for(AT_MOST); });
         })},
        // Ends its program as a fault of the machine does, with nothing said, and leaves
        // the child behind.
        {"crashes_with_a_child_on_its_link", runtime, scripted([](Scripted &adapter) {
             const pid_t child = leftOn(openedLink());
             adapter.then([child](const Scripted &, std::optional<Instant>) {
                 std::cerr << "the child " << child << " is left behind" << std::endl;
                 std::abort();
             });
         })},
        {"opens_its_link", runtime, scripted([answersTheJob](Scripted &adapter) {
             openedLink();
             answersTheJob(adapter);
         })},
        {"hears_an_answer_on_a_thread", runtime, [](const TestBed &bed) { return std::make_unique<Hearing>(bed); }},
        {"is_refused_before_the_test_case", runtime,
         [](const TestBed &) -> std::unique_ptr<SystemAdapter> {
             try {
                 connectedTo(nobodyListens());
             } catch (const std::system_error &refused) {
                 throw TestSystemFailure(AdapterFailure::TestLinkUnavailable, refused.code().message()).on("sut");
             }
             throw std::logic_error("nobody listens there");
         }},
        {"is_refused_in_the_middle_of_a_run", runtime,
         [](const TestBed &bed) { return std::make_unique<Link>(bed, nobodyListens()); }},
        {"sends_to_a_link_its_peer_has_closed", runtime,
         [](const TestBed &bed) { return std::make_unique<Link>(bed, closedByItsPeer()); }},
    };
}

}  // namespace

int main(int argc, char **argv) {
    const char *named = std::getenv(SCRIPT);
    const std::string name = named == nullptr ? "" : named;
    for (const Script &script : scripts()) {
        if (script.name == name) {
            return SCE::Test::Runner::mainWith(script.suite(), argc, argv, script.adapters);
        }
    }
    std::cerr << SCRIPT << " names no script: '" << name << "'" << std::endl;
    return 2;
}
