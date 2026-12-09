// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "core/EventQueueManager.h"
#include <chrono>
#include <future>
#include <gtest/gtest.h>
#include <memory>
#include <stdexcept>
#include <thread>
#include <vector>

// EventQueueManager::processAll with a handler that uses the queue it drains.
//
// The handler of a macrostep raises internal events into the queue being
// drained, and those are handled by the same call. Where SCE_THREAD_SAFE is
// defined, a processAll that held its lock while the handler ran made that
// handler wait on a lock its own thread held, and made every other thread that
// raised an event wait for the whole drain. So this file is compiled into two
// programs: concurrency_tests, in every tree, where the queue takes no lock,
// and event_queue_thread_safety_tests, in the tree configured with
// SCE_THREAD_SAFE=ON (tests/CMakeLists.txt), where it does.

namespace SCE::Core {
namespace {

// What one case's run shares with the thread it runs on.
struct Drain {
    EventQueueManager<int> queue;
    std::vector<int> handled;
    std::vector<size_t> sizesSeen;
    bool threw = false;
};

// How long a drain of a few events may take before it is read as one that
// waits on itself. A run that holds the lock it waits for never returns, so
// the bound only has to be long enough for a slow machine under a sanitizer.
constexpr std::chrono::seconds DRAIN_LIMIT{30};

// Runs `body` over `drain` on a thread of its own and waits for it at most
// DRAIN_LIMIT. A drain that waits on its own lock is then a failure that says
// so, not a program that hangs until ctest stops it. The thread that did not
// finish is left behind; it holds `drain`, so nothing it reads is freed.
template <typename Body>::testing::AssertionResult drainsWithinTheLimit(std::shared_ptr<Drain> drain, Body body) {
    auto finished = std::make_shared<std::promise<void>>();
    std::future<void> done = finished->get_future();
    std::thread worker([drain, finished, body]() {
        try {
            body(*drain);
            finished->set_value();
        } catch (...) {
            finished->set_exception(std::current_exception());
        }
    });
    if (done.wait_for(DRAIN_LIMIT) != std::future_status::ready) {
        worker.detach();
        return ::testing::AssertionFailure()
               << "processAll did not return within " << DRAIN_LIMIT.count()
               << "s: its handler, or a thread the handler waited for, used the queue and waited on a lock "
                  "processAll kept while the handler ran";
    }
    worker.join();
    done.get();
    return ::testing::AssertionSuccess();
}

TEST(EventQueueManagerProcessAllTest, HandlesEveryEventInOrderAndEmptiesTheQueue) {
    auto drain = std::make_shared<Drain>();
    for (int event : {1, 2, 3}) {
        drain->queue.raise(event);
    }
    ASSERT_TRUE(drainsWithinTheLimit(
        drain, [](Drain &d) { d.queue.processAll([&d](int event) { d.handled.push_back(event); }); }));
    EXPECT_EQ(drain->handled, (std::vector<int>{1, 2, 3}));
    EXPECT_FALSE(drain->queue.hasEvents());
}

// The internal queue of a macrostep is drained until it is empty, so what a
// handled event raises is handled by the same drain, behind the events
// queued before it.
TEST(EventQueueManagerProcessAllTest, AnEventTheHandlerRaisesIsHandledByTheSameCallBehindTheOthers) {
    auto drain = std::make_shared<Drain>();
    drain->queue.raise(1);
    drain->queue.raise(2);
    ASSERT_TRUE(drainsWithinTheLimit(drain, [](Drain &d) {
        d.queue.processAll([&d](int event) {
            d.handled.push_back(event);
            if (event < 10) {
                d.queue.raise(event + 10);
            }
        });
    }));
    EXPECT_EQ(drain->handled, (std::vector<int>{1, 2, 11, 12}));
    EXPECT_FALSE(drain->queue.hasEvents());
}

// The event being handled has left the queue, and a clear() from its handler
// drops the events not yet taken: the drain ends with the one it was handling.
TEST(EventQueueManagerProcessAllTest, AClearFromTheHandlerDropsTheEventsNotYetTaken) {
    auto drain = std::make_shared<Drain>();
    for (int event : {1, 2, 3}) {
        drain->queue.raise(event);
    }
    ASSERT_TRUE(drainsWithinTheLimit(drain, [](Drain &d) {
        d.queue.processAll([&d](int event) {
            d.handled.push_back(event);
            d.sizesSeen.push_back(d.queue.size());
            d.queue.clear();
        });
    }));
    EXPECT_EQ(drain->handled, (std::vector<int>{1}));
    EXPECT_EQ(drain->sizesSeen, (std::vector<size_t>{2}));
    EXPECT_FALSE(drain->queue.hasEvents());
}

// Another thread raises while a handler runs, and the handler waits for it.
// The event it raised is queued behind and handled by the same call.
TEST(EventQueueManagerProcessAllTest, AnotherThreadRaisesWhileTheHandlerRuns) {
    auto drain = std::make_shared<Drain>();
    drain->queue.raise(1);
    ASSERT_TRUE(drainsWithinTheLimit(drain, [](Drain &d) {
        d.queue.processAll([&d](int event) {
            d.handled.push_back(event);
            if (event == 1) {
                std::thread([&d]() { d.queue.raise(2); }).join();
            }
        });
    }));
    EXPECT_EQ(drain->handled, (std::vector<int>{1, 2}));
    EXPECT_FALSE(drain->queue.hasEvents());
}

// A handler that throws has been given an event already taken; the events
// behind it stay queued for the next drain.
TEST(EventQueueManagerProcessAllTest, AnEventWhoseHandlerThrowsIsTakenAndTheRestStayQueued) {
    auto drain = std::make_shared<Drain>();
    for (int event : {1, 2, 3}) {
        drain->queue.raise(event);
    }
    ASSERT_TRUE(drainsWithinTheLimit(drain, [](Drain &d) {
        try {
            d.queue.processAll([&d](int event) {
                d.handled.push_back(event);
                throw std::runtime_error("the handler failed");
            });
        } catch (const std::runtime_error &) {
            d.threw = true;
        }
    }));
    EXPECT_TRUE(drain->threw);
    EXPECT_EQ(drain->handled, (std::vector<int>{1}));
    EXPECT_EQ(drain->queue.snapshot(), (std::vector<int>{2, 3}));
}

}  // namespace
}  // namespace SCE::Core
