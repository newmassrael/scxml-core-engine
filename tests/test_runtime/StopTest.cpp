// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The stop of a run (test/Stop.h; docs/SCE_TEST_PROFILE.md §12.4): the calls it
// makes, on which thread and how often, and what taking one back waits for. Each
// case is the twin of the Rust runtime's of the same subject, in
// backends/rust/runtime/src/test/stop.rs. What a run does with one is in
// TestCaseEndTest.cpp.

#include <gtest/gtest.h>

#include <atomic>
#include <chrono>
#include <functional>
#include <future>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <thread>
#include <tuple>
#include <utility>
#include <vector>

#include "test/Stop.h"

namespace {

using SCE::Test::Stop;
using SCE::Test::StopCallback;

/// Long past what any step here takes: a wait that ends by it has hung.
constexpr std::chrono::seconds HUNG{30};

/// The calls are made once each, on the thread that raises the stop and before its
/// `stop` returns, and find the stop raised.
TEST(AStop, MakesEachCallOnceOnTheThreadThatRaisesIt) {
    using Made = std::tuple<int, std::thread::id, bool>;
    const Stop stop;
    std::mutex mutex;
    std::vector<Made> calls;
    const auto call = [&stop, &mutex, &calls](int which) {
        return stop.onStop([&stop, &mutex, &calls, which] {
            const std::lock_guard<std::mutex> lock(mutex);
            calls.emplace_back(which, std::this_thread::get_id(), stop.isStopped());
        });
    };
    const StopCallback first = call(0);
    const StopCallback second = call(1);
    EXPECT_FALSE(stop.isStopped()) << "registering a call raises nothing";
    std::thread::id raisedOn;
    std::thread raising([copy = stop, &raisedOn] {
        copy.stop();
        copy.stop();
        raisedOn = std::this_thread::get_id();
    });
    raising.join();
    EXPECT_TRUE(calls == (std::vector<Made>{{0, raisedOn, true}, {1, raisedOn, true}}));
}

/// A stop that is raised already makes the call as it is registered, on the thread
/// that registers it.
TEST(AStop, ThatIsRaisedMakesACallAsItIsRegistered) {
    const Stop stop;
    stop.stop();
    std::vector<std::thread::id> made;
    {
        const StopCallback call = stop.onStop([&made] { made.push_back(std::this_thread::get_id()); });
        EXPECT_EQ(made.size(), 1u);
    }
    ASSERT_EQ(made.size(), 1u) << "it is made once";
    EXPECT_EQ(made[0], std::this_thread::get_id());
}

/// A call whose handle was destroyed is not made, and what it held is gone while
/// the stop is still held. A handle that was moved from takes nothing back.
TEST(AStop, DoesNotMakeACallThatWasTakenBackAndLetsGoWhatItHeld) {
    const Stop stop;
    int made = 0;
    auto takenBack = std::make_shared<int>(1);
    auto kept = std::make_shared<int>(2);
    const std::weak_ptr<int> link = takenBack;
    const std::weak_ptr<int> other = kept;
    std::optional<StopCallback> first(stop.onStop([held = std::move(takenBack), &made] { ++made; }));
    StopCallback second = stop.onStop([held = std::move(kept), &made] { ++made; });
    EXPECT_FALSE(link.expired()) << "the call holds it until then";
    first.reset();
    EXPECT_TRUE(link.expired()) << "what the call held is destroyed";
    EXPECT_FALSE(other.expired()) << "the other call is as it was registered";
    {
        StopCallback moved = std::move(second);
        second = std::move(moved);
    }
    EXPECT_FALSE(other.expired()) << "the call is its last handle's";
    stop.stop();
    EXPECT_EQ(made, 1) << "the other call alone";
}

/// A handle destroyed while another thread makes its call waits until the call is
/// over, so what the call uses is free after it.
TEST(AStop, IsWaitedForWhereAHandleIsDestroyedWhileItsCallIsMade) {
    const Stop stop;
    std::promise<void> entered;
    std::promise<void> goOn;
    std::shared_future<void> told = goOn.get_future().share();
    std::atomic<bool> over{false};
    std::optional<StopCallback> handle(stop.onStop([&entered, told, &over] {
        entered.set_value();
        told.wait_for(HUNG);
        over.store(true, std::memory_order_release);
    }));
    std::future<void> raising = std::async(std::launch::async, [&stop] { stop.stop(); });
    ASSERT_EQ(entered.get_future().wait_for(HUNG), std::future_status::ready) << "the call is made";
    std::future<bool> destroyed = std::async(std::launch::async, [&handle, &over] {
        handle.reset();
        return over.load(std::memory_order_acquire);
    });
    // Time for a destruction that does not wait to return. One that waits has not
    // returned however long this is.
    EXPECT_EQ(destroyed.wait_for(std::chrono::milliseconds(50)), std::future_status::timeout)
        << "the handle is gone while the call is made";
    goOn.set_value();
    EXPECT_TRUE(destroyed.get()) << "the call is over";
    raising.get();
}

/// A handle destroyed within its own call does not wait for the call it is in.
TEST(AStop, IsNotWaitedForWhereACallDestroysItsOwnHandle) {
    const Stop stop;
    std::optional<StopCallback> own;
    own.emplace(stop.onStop([&own] { own.reset(); }));
    std::future<void> raising = std::async(std::launch::async, [&stop] { stop.stop(); });
    ASSERT_EQ(raising.wait_for(HUNG), std::future_status::ready) << "the handle waits for its own call";
    EXPECT_FALSE(own.has_value());
}

/// A call that throws keeps no other from being made, and what it threw goes on in
/// the thread that raised the stop.
TEST(AStop, MakesEveryCallWhereOneThrows) {
    const Stop stop;
    int made = 0;
    const StopCallback first = stop.onStop([] { throw std::out_of_range("the call of a test that throws"); });
    const StopCallback second = stop.onStop([&made] { ++made; });
    EXPECT_THROW(stop.stop(), std::out_of_range);
    EXPECT_EQ(made, 1);
    EXPECT_TRUE(stop.isStopped());
    EXPECT_NO_THROW(stop.stop()) << "a raised stop makes no call";
}

}  // namespace
