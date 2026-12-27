// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The failures of the test system (docs/adr/0247, D6; docs/SCE_TEST_PROFILE.md
// §12.4): what keeps a run from being carried out on this test bed, and says
// nothing of the test case nor of the system under test. A run that meets one
// has no verdict.
//
// A system adapter throws a TestSystemFailure, whose class is one an adapter can
// state (AdapterFailure). A run that failed says its RunFailure, whose class
// (FailureClass) is the adapter's or one the runtime states itself. A program
// reads the class by its name; what a class cannot say, the detail does, in the
// words of who states it. The Rust sibling is `sce_rust_runtime::test::failure`,
// whose names these are.

#ifndef SCE_CPP_TEST_FAILURE_H
#define SCE_CPP_TEST_FAILURE_H

#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <variant>

namespace SCE::Test {

/**
 * @brief The class of a failure an adapter states
 *
 * What the system under test does to a link is its behaviour and no failure: a
 * close, a reset, a refusal in the middle of a run, or nothing at all. An
 * adapter hands it over as the input the suite declares for it, or as none.
 * What the test bed itself cannot do is a failure.
 */
enum class AdapterFailure : std::uint8_t {
    /// The upper tester did not answer, so the test case cannot start.
    UpperTesterUnreachable,
    /// The connection to the upper tester broke before the test case ended,
    /// whoever ended it.
    UpperTesterLost,
    /// A link to the system under test cannot be opened, and the test bed is
    /// why: the address is in use, there is no such interface, no route or no
    /// permission; or the connection is refused before the test case has
    /// started.
    TestLinkUnavailable,
    /// The part of the test bed that records the octets failed, while it
    /// recorded or as it closed.
    RecorderFailed,
    /// Some of what the adapter was to observe is lost, a buffer that was full
    /// among the causes, so the absence of a message can no longer be judged.
    ObservationIncomplete,
    /// Any other failure of the adapter, among them a message that asks it for
    /// something it does not know.
    AdapterFailed
};

/// The class of a failure the runtime states itself. It gains members as the
/// runtime finds more to state.
enum class RuntimeFailure : std::uint8_t {
    /// The trace to replay is not one of the test case: there is none, it is
    /// another suite's or another test case's, or an input of it does not fit
    /// the test case's configuration (docs/SCE_TTCN3_LANE.md §10.2).
    TraceUnfit,
    /// There is no system adapter for the test case, and no trace to replay in
    /// place of one.
    AdapterMissing,
    /// What the run says of itself did not reach the test manager that asked for it:
    /// the frames that waited for the manager to read them were more than may wait.
    FramesNotTaken,
    /// The test manager that asked for the run wrote, while it went on, something
    /// that is no request a run takes.
    RequestBroken,
    /// The program stopped on a fault of its own, an exception nothing took: of the
    /// system adapter, of a component or of the runtime.
    ProgramFault
};

/// The class of the failure a run ended by: the adapter's, or the runtime's own.
using FailureClass = std::variant<AdapterFailure, RuntimeFailure>;

/// The name a program reads the class by.
constexpr const char *nameOf(AdapterFailure failure) {
    switch (failure) {
    case AdapterFailure::UpperTesterUnreachable:
        return "upper-tester-unreachable";
    case AdapterFailure::UpperTesterLost:
        return "upper-tester-lost";
    case AdapterFailure::TestLinkUnavailable:
        return "test-link-unavailable";
    case AdapterFailure::RecorderFailed:
        return "recorder-failed";
    case AdapterFailure::ObservationIncomplete:
        return "observation-incomplete";
    case AdapterFailure::AdapterFailed:
        break;
    }
    return "adapter-failed";
}

/// The name a program reads the class by.
constexpr const char *nameOf(RuntimeFailure failure) {
    switch (failure) {
    case RuntimeFailure::TraceUnfit:
        return "trace-unfit";
    case RuntimeFailure::AdapterMissing:
        return "adapter-missing";
    case RuntimeFailure::FramesNotTaken:
        return "frames-not-taken";
    case RuntimeFailure::RequestBroken:
        return "request-broken";
    case RuntimeFailure::ProgramFault:
        break;
    }
    return "program-fault";
}

/// The name a program reads the class by.
inline const char *nameOf(const FailureClass &failure) {
    return std::visit([](auto held) { return nameOf(held); }, failure);
}

/// Why a run failed.
struct RunFailure {
    /// Its class.
    FailureClass failureClass;
    /// The system port it is of, where it is of one.
    std::optional<std::string> systemPort;
    /// Words for a person.
    std::string detail;

    /// The failure in one line for a person: its class, its system port and its
    /// words.
    std::string text() const {
        const std::string port = systemPort ? "system port '" + *systemPort + "': " : std::string();
        return std::string(nameOf(failureClass)) + ": " + port + detail;
    }

    bool operator==(const RunFailure &other) const {
        return failureClass == other.failureClass && systemPort == other.systemPort && detail == other.detail;
    }
};

/**
 * @brief What a system adapter throws from a call it cannot carry out, and what
 *        makes one throws where it cannot make it (SystemAdapter)
 *
 * The exception's text is RunFailure::text().
 */
class TestSystemFailure : public std::runtime_error {
public:
    /// A failure of the class @p failure and of no one system port, for the
    /// reason @p detail, words for a person and never empty.
    TestSystemFailure(AdapterFailure failure, std::string detail)
        : TestSystemFailure(RunFailure{failure, std::nullopt, std::move(detail)}) {}

    /// This failure, as one of the system port @p systemPort.
    TestSystemFailure on(std::string systemPort) const {
        RunFailure stated = *failure_;
        stated.systemPort = std::move(systemPort);
        return TestSystemFailure(std::move(stated));
    }

    /// The failure, as the run it ends says it.
    const RunFailure &failure() const noexcept {
        return *failure_;
    }

private:
    explicit TestSystemFailure(RunFailure stated)
        : std::runtime_error(stated.text()), failure_(std::make_shared<const RunFailure>(std::move(stated))) {}

    // Shared, so that the exception is copied without a throw.
    std::shared_ptr<const RunFailure> failure_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_FAILURE_H
