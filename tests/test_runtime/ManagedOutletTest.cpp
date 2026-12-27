// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The frames of a run on their way to the test manager (docs/adr/0247, D9 and D11;
// test/managed/Outlet.h, test/managed/Streams.h): what is written, in which order, what
// a frame that finds no room comes to on each clock, and what a manager that is gone
// is. The twins are the Rust runtime's tests of
// backends/rust/runtime/src/test/managed/outlet.rs; what is held of the descriptors
// themselves is this runtime's own, where Rust's standard library has it.

#include <gtest/gtest.h>

#include <chrono>
#include <cstddef>
#include <future>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Clock.h"
#include "test/Failure.h"
#include "test/Stop.h"
#include "test/managed/Frame.h"
#include "test/managed/Outlet.h"
#include "test/managed/Streams.h"

namespace {

using SCE::Saved::JsonValue;
using SCE::Test::Clock;
using SCE::Test::RunFailure;
using SCE::Test::RuntimeFailure;
using SCE::Test::Stop;
using SCE::Test::Managed::Counts;
using SCE::Test::Managed::FrameKind;
using SCE::Test::Managed::NotWritten;
using SCE::Test::Managed::Outlet;
using SCE::Test::Managed::Output;
using SCE::Test::Managed::Told;

using Lines = std::vector<std::string>;

/// How long a test waits for what is to come before it says it did not.
constexpr std::chrono::seconds AT_MOST{30};

/// An output that takes nothing until it is opened, and then keeps each line.
class Shut : public Output {
public:
    void write(const std::string &line) override {
        if (opened_.valid()) {
            EXPECT_EQ(opened_.wait_for(AT_MOST), std::future_status::ready) << "it is opened";
            opened_ = std::future<void>();
        }
        written.push_back(line);
    }

    void open() {
        opens_.set_value();
    }

    Lines written;

private:
    std::promise<void> opens_;
    std::future<void> opened_ = opens_.get_future();
};

/// An output that takes every line at once.
class Taking : public Output {
public:
    void write(const std::string &line) override {
        written.push_back(line);
    }

    Lines written;
};

/// The output of a manager that is gone.
class Gone : public Output {
public:
    void write(const std::string &) override {
        throw NotWritten("nobody reads it");
    }
};

/// How many bytes the line of the frame @p text takes up.
std::size_t bytesOf(const std::string &text) {
    return SCE::Test::Managed::Frame::line(JsonValue(text)).size();
}

bool isLoss(const std::optional<RunFailure> &told) {
    return told && told->failureClass == SCE::Test::FailureClass(RuntimeFailure::FramesNotTaken) &&
           !told->systemPort.has_value();
}

/// What is handed over is written whole and in its order, a line a frame, and counted by
/// its kind.
TEST(TheOutlet, WritesWhatIsToldInItsOrderAndCountsIt) {
    Taking output;
    Outlet outlet(output, 100, Stop());
    outlet.start(Clock::real(1), "started");
    const std::vector<std::pair<FrameKind, const char *>> frames = {
        {FrameKind::Record, "a"}, {FrameKind::Crossing, "b"}, {FrameKind::Record, "c"}, {FrameKind::Unsent, "d"}};
    for (const auto &[kind, text] : frames) {
        EXPECT_FALSE(outlet.tell(kind, text).has_value()) << text;
    }
    const Told told = outlet.finish();
    EXPECT_EQ(output.written, (Lines{"\"started\"\n", "\"a\"\n", "\"b\"\n", "\"c\"\n", "\"d\"\n"}));
    EXPECT_TRUE(told.started);
    EXPECT_TRUE(told.counts == (Counts{2, 1, 1, 0}));
}

/// A run on a real clock waits for nobody: the first frame that finds no room is its
/// failure, and neither it nor one after it is written, though one that is shorter would
/// fit. The first frame of all is not of the bound.
TEST(TheOutlet, EndsTheStreamAtAFrameThatFindsNoRoomOnARealClock) {
    Shut output;
    Outlet outlet(output, bytesOf("the first"), Stop());
    outlet.start(Clock::real(1), "started");
    EXPECT_FALSE(outlet.tell(FrameKind::Record, "the first").has_value());
    EXPECT_TRUE(isLoss(outlet.tell(FrameKind::Crossing, "x")));
    output.open();
    EXPECT_FALSE(outlet.tell(FrameKind::Record, "y").has_value()) << "the run has its failure";
    const Told told = outlet.finish();
    EXPECT_EQ(output.written, (Lines{"\"started\"\n", "\"the first\"\n"}));
    EXPECT_TRUE(told.counts == (Counts{1, 0, 0, 2}));
}

/// A frame that is longer than all that may wait would wait for ever, so it is refused on
/// either clock.
TEST(TheOutlet, RefusesAFrameLongerThanTheBoundOnEitherClock) {
    for (const Clock &clock : {Clock::virtualTime(), Clock::real(1)}) {
        Taking output;
        Outlet outlet(output, bytesOf("longer") - 1, Stop());
        outlet.start(clock, "started");
        EXPECT_TRUE(isLoss(outlet.tell(FrameKind::Record, "longer")));
        EXPECT_TRUE(outlet.finish().counts == (Counts{0, 0, 0, 1}));
    }
}

/// A run on a virtual clock that is told to a shut output, which has room for one frame
/// and is given two, the second on a thread of its own.
class Waiting {
public:
    explicit Waiting(const Stop &stop) : outlet_(output, bytesOf("the first"), stop) {
        outlet_.start(Clock::virtualTime(), "started");
        EXPECT_FALSE(outlet_.tell(FrameKind::Record, "the first").has_value());
        second_ = std::async(std::launch::async, [this] { return outlet_.tell(FrameKind::Record, "the next"); });
        // It has not come to anything while the output is shut. A thread that has not run
        // yet has not either, so this never fails for want of time.
        EXPECT_EQ(second_.wait_for(std::chrono::milliseconds(50)), std::future_status::timeout);
    }

    /// Whether the second frame has come to something, and to no failure.
    bool secondIsNoFailure() {
        return second_.wait_for(AT_MOST) == std::future_status::ready && !second_.get().has_value();
    }

    Told finish() {
        return outlet_.finish();
    }

    Shut output;

private:
    Outlet outlet_;
    std::future<std::optional<RunFailure>> second_;
};

/// A run on a virtual clock waits for room, and then nothing is lost.
TEST(TheOutlet, HasARunOnAVirtualClockWaitForRoom) {
    Waiting run{Stop()};
    run.output.open();
    EXPECT_TRUE(run.secondIsNoFailure());
    const Told told = run.finish();
    EXPECT_EQ(run.output.written, (Lines{"\"started\"\n", "\"the first\"\n", "\"the next\"\n"}));
    EXPECT_TRUE(told.counts == (Counts{2, 0, 0, 0}));
}

/// The stop of the run ends its wait for room. The frame is lost and no failure is, since
/// the run ends by the stop.
TEST(TheOutlet, EndsTheWaitForRoomByTheStop) {
    const Stop stop;
    Waiting run(stop);
    stop.stop();
    EXPECT_TRUE(run.secondIsNoFailure());
    run.output.open();
    const Told told = run.finish();
    EXPECT_EQ(run.output.written, (Lines{"\"started\"\n", "\"the first\"\n"}));
    EXPECT_TRUE(told.counts == (Counts{1, 0, 0, 1}));
}

/// A manager that is gone is the end of the run: the stop is raised, a run that waits for
/// room waits no more, and what the output answered is what the end of the writing says,
/// with what a call of the stop threw, which nobody else would hear.
TEST(TheOutlet, StopsTheRunOfAManagerThatIsGone) {
    const Stop stop;
    std::promise<void> raises;
    std::future<void> raised = raises.get_future();
    const SCE::Test::StopCallback woken = stop.onStop([&raises] {
        raises.set_value();
        throw std::runtime_error("the wait was not mine");
    });
    Gone output;
    Outlet outlet(output, bytesOf("a frame"), stop);
    outlet.start(Clock::virtualTime(), "started");
    for (int frame = 0; frame < 3; ++frame) {
        EXPECT_FALSE(outlet.tell(FrameKind::Record, "a frame").has_value());
    }
    EXPECT_EQ(raised.wait_for(AT_MOST), std::future_status::ready);
    try {
        (void)outlet.finish();
        ADD_FAILURE() << "nobody reads the output";
    } catch (const NotWritten &why) {
        EXPECT_STREQ(why.what(), "nobody reads it; and what the stop of the run woke threw: the wait was not mine");
    }
}

#if SCE_TEST_STREAMS_MOVE

/// The two ends of a pipe: what the program has, on its own type, and the manager's
/// descriptor.
std::pair<SCE::Test::Managed::detail::Descriptor, SCE::Test::Managed::detail::Descriptor> piped() {
    int ends[2] = {-1, -1};
    EXPECT_EQ(::pipe(ends), 0);
    return {SCE::Test::Managed::detail::Descriptor(ends[0]), SCE::Test::Managed::detail::Descriptor(ends[1])};
}

/// A line is read as it was written, however it was cut on the way, and what the input
/// ended in has no line feed. A thread of its own writes: a pipe holds no more than one
/// page where the user's pipes take much of the machine's memory (pipe(7)), and a write
/// longer than that waits for the reader.
TEST(TheStreams, AreReadALineAtATime) {
    auto [reads, writes] = piped();
    // Longer than one read takes.
    const std::string longer(10000, 'x');
    std::future<void> written = std::async(std::launch::async, [&longer, end = std::move(writes)]() mutable {
        SCE::Test::Managed::detail::DescriptorOutput output(std::move(end));
        output.write("a\n\n" + longer + "\nthe rest");
    });
    SCE::Test::Managed::detail::DescriptorInput input(std::move(reads));
    EXPECT_EQ(input.line(), "a\n");
    EXPECT_EQ(input.line(), "\n");
    EXPECT_EQ(input.line(), longer + "\n");
    EXPECT_EQ(input.line(), "the rest");
    EXPECT_EQ(input.line(), "") << "the input has ended";
    EXPECT_NO_THROW(written.get());
    input.drain();
}

/// A write to a manager that is gone is refused, and not the end of the process: the
/// signal it raises reaches nobody. The thread has the signals it had before it.
TEST(TheStreams, SayThatTheManagerIsGoneAndDoNotEndTheProcess) {
    auto [reads, writes] = piped();
    SCE::Test::Managed::detail::DescriptorOutput output(std::move(writes));
    {
        const SCE::Test::Managed::detail::Descriptor closed(std::move(reads));
    }
    EXPECT_THROW(output.write("a frame\n"), NotWritten);
    EXPECT_THROW(output.write("a frame\n"), NotWritten) << "none of the first waits for the second";
    sigset_t pending;
    sigpending(&pending);
    EXPECT_EQ(sigismember(&pending, SIGPIPE), 0) << "none waits for whoever comes next";
    sigset_t mask;
    pthread_sigmask(SIG_SETMASK, nullptr, &mask);
    EXPECT_EQ(sigismember(&mask, SIGPIPE), 0) << "the thread is sent it again";
}

#endif  // SCE_TEST_STREAMS_MOVE

}  // namespace
