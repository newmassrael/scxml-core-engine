// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce/forge/queue_rings.h — the table of ADR 0157 D1 as the two rings of D3
// run it in C++: each row of the table on the sequential ring and on the locked
// ring, what an evicting push leaves in its argument, what a queue destroys and
// what it hands back, a ring in static storage, and the locked ring on real
// threads, where every element pushed has exactly one owner.
//
// The thread test is also an input of the sanitizer lanes: ThreadSanitizer
// finds a data race in it, which no assertion here would.

#include "sce/forge/queue_rings.h"

#include <algorithm>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <mutex>
#include <thread>
#include <utility>
#include <vector>

namespace {

int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            std::fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                         \
        }                                                                                                              \
    } while (0)

namespace queue = ::SCE::Forge::Queue;
using queue::OnFull;
using queue::RingPop;
using queue::RingPush;
using Destroyed = std::vector<int>;

/// An element that records its own destruction and has no assignment, so a
/// test sees which elements a queue destroyed and that an eviction needs no
/// assignment. A moved-from element records nothing: only the object that
/// holds the value does.
struct Tracked {
    int value = 0;
    Destroyed *destroyed = nullptr;

    Tracked(int v, Destroyed *log) noexcept : value(v), destroyed(log) {}

    Tracked(Tracked &&other) noexcept : value(other.value), destroyed(other.destroyed) {
        other.destroyed = nullptr;
    }

    Tracked(const Tracked &) = delete;
    Tracked &operator=(const Tracked &) = delete;
    Tracked &operator=(Tracked &&) = delete;

    ~Tracked() {
        if (destroyed != nullptr) {
            destroyed->push_back(value);
        }
    }
};

/// Pops until the queue answers anything but Popped, and gives what it popped.
template <typename Q> std::vector<int> pop_all(Q &q) {
    std::vector<int> popped;
    for (;;) {
        auto answer = q.try_pop();
        if (answer.status != RingPop::Popped) {
            return popped;
        }
        popped.push_back(*answer.value);
    }
}

template <typename Q> void a_refusing_ring_leaves_the_element_with_the_push(const char *ring) {
    Q q;
    int one = 1;
    int two = 2;
    int three = 3;
    CHECK(q.try_push(std::move(one)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(two)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(three)) == RingPush::Full, ring);
    CHECK(three == 3, ring);
    CHECK((pop_all(q) == std::vector<int>{1, 2}), ring);
    CHECK(q.try_pop().status == RingPop::Empty, ring);
}

template <typename Q> void a_dropping_ring_leaves_the_newest_with_the_push_and_counts_it(const char *ring) {
    Q q;
    int one = 1;
    int two = 2;
    int three = 3;
    CHECK(q.try_push(std::move(one)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(two)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(three)) == RingPush::Dropped, ring);
    CHECK(three == 3, ring);
    CHECK(q.lost() == 1, ring);
    CHECK((pop_all(q) == std::vector<int>{1, 2}), ring);
}

template <typename Q> void an_evicting_ring_leaves_the_oldest_in_the_argument_and_counts_it(const char *ring) {
    Q q;
    int one = 1;
    int two = 2;
    CHECK(q.try_push(std::move(one)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(two)) == RingPush::Pushed, ring);
    for (int value = 3; value <= 11; ++value) {
        int pushed = value;
        CHECK(q.try_push(std::move(pushed)) == RingPush::Evicted, ring);
        CHECK(pushed == value - 2, ring);
    }
    CHECK(q.lost() == 9, ring);
    CHECK((pop_all(q) == std::vector<int>{10, 11}), ring);
}

template <typename Q> void a_closed_ring_delivers_what_it_held_and_then_answers_closed(const char *ring) {
    Q q;
    int one = 1;
    int two = 2;
    int three = 3;
    CHECK(q.try_push(std::move(one)) == RingPush::Pushed, ring);
    CHECK(q.try_push(std::move(two)) == RingPush::Pushed, ring);
    q.close();
    q.close();
    CHECK(q.try_push(std::move(three)) == RingPush::Closed, ring);
    CHECK(three == 3, ring);
    auto first = q.try_pop();
    CHECK(first.status == RingPop::Popped && first.value.has_value() && *first.value == 1, ring);
    auto second = q.try_pop();
    CHECK(second.status == RingPop::Popped && second.value.has_value() && *second.value == 2, ring);
    for (int k = 0; k < 2; ++k) {
        auto after = q.try_pop();
        CHECK(after.status == RingPop::Closed && !after.value.has_value(), ring);
    }
}

template <typename Q> void a_drain_hands_back_what_the_ring_held_oldest_first(const char *ring) {
    Q q;
    for (int value = 1; value <= 3; ++value) {
        int pushed = value;
        CHECK(q.try_push(std::move(pushed)) == RingPush::Pushed, ring);
    }
    int four = 4;
    CHECK(q.try_push(std::move(four)) == RingPush::Evicted && four == 1, ring);
    std::vector<int> drained;
    q.drain([&drained](int value) { drained.push_back(value); });
    CHECK((drained == std::vector<int>{2, 3, 4}), ring);
    CHECK(q.try_pop().status == RingPop::Empty, ring);
}

/// An evicting ring of elements with no assignment: every element is destroyed
/// exactly once, by its last owner, and what the queue holds at its end is
/// destroyed with it.
template <typename Q> void a_ring_destroys_each_element_once_by_its_last_owner(const char *ring) {
    Destroyed destroyed;
    {
        Q q;
        for (int value = 1; value <= 5; ++value) {
            Tracked pushed(value, &destroyed);
            const RingPush answer = q.try_push(std::move(pushed));
            CHECK(answer == (value <= 2 ? RingPush::Pushed : RingPush::Evicted), ring);
            if (answer == RingPush::Evicted) {
                CHECK(pushed.value == value - 2, ring);
            }
        }
        CHECK((destroyed == Destroyed{1, 2, 3}), ring);
        auto popped = q.try_pop();
        CHECK(popped.status == RingPop::Popped && popped.value.has_value() && popped.value->value == 4, ring);
    }
    std::sort(destroyed.begin(), destroyed.end());
    CHECK((destroyed == Destroyed{1, 2, 3, 4, 5}), ring);
}

using SequentialRefuse = queue::SequentialRing<int, 2, OnFull::Refuse, false>;
using LockedRefuse = queue::LockedRing<int, 2, OnFull::Refuse, false, std::mutex>;
using SequentialDrop = queue::SequentialRing<int, 2, OnFull::DropNewest, false>;
using LockedDrop = queue::LockedRing<int, 2, OnFull::DropNewest, false, std::mutex>;
using SequentialEvict = queue::SequentialRing<int, 2, OnFull::EvictOldest, false>;
using LockedEvict = queue::LockedRing<int, 2, OnFull::EvictOldest, false, std::mutex>;
using SequentialClosable = queue::SequentialRing<int, 3, OnFull::Refuse, true>;
using LockedClosable = queue::LockedRing<int, 3, OnFull::Refuse, true, std::mutex>;
using SequentialDrain = queue::SequentialRing<int, 3, OnFull::EvictOldest, false>;
using LockedDrain = queue::LockedRing<int, 3, OnFull::EvictOldest, false, std::mutex>;
using SequentialTracked = queue::SequentialRing<Tracked, 2, OnFull::EvictOldest, false>;
using LockedTracked = queue::LockedRing<Tracked, 2, OnFull::EvictOldest, false, std::mutex>;

// A ring is constant-initialised, so one in static storage is usable before
// any dynamic initialisation has run.
constinit queue::SequentialRing<int, 4, OnFull::DropNewest, true> static_sequential;
constinit queue::LockedRing<int, 4, OnFull::EvictOldest, true, std::mutex> static_locked;

void a_ring_in_static_storage_is_usable() {
    int one = 1;
    int two = 2;
    CHECK(static_sequential.try_push(std::move(one)) == RingPush::Pushed, "sequential");
    CHECK(static_locked.try_push(std::move(two)) == RingPush::Pushed, "locked");
    auto sequential = static_sequential.try_pop();
    auto locked = static_locked.try_pop();
    CHECK(sequential.status == RingPop::Popped && *sequential.value == 1, "sequential");
    CHECK(locked.status == RingPop::Popped && *locked.value == 2, "locked");
    static_assert(decltype(static_locked)::kCapacity == 4, "the capacity is a compile-time constant");
}

/// A ring over lent slots holding fewer than it was lent wraps at the end of
/// the slots, not at its capacity: each eviction puts the new element after the
/// newest, and the order stays first in, first out.
template <typename Over> void a_ring_over_lent_slots_evicts_in_order_below_its_slot_count(const char *ring) {
    queue::RingSlot<int> slots[5];
    {
        auto q = Over::over(slots, 5, 3);
        CHECK(q.has_value(), ring);
        CHECK(q->capacity() == 3, ring);
        for (int value = 1; value <= 3; ++value) {
            int pushed = value;
            CHECK(q->try_push(std::move(pushed)) == RingPush::Pushed, ring);
        }
        for (int value = 4; value <= 12; ++value) {
            int pushed = value;
            CHECK(q->try_push(std::move(pushed)) == RingPush::Evicted, ring);
            CHECK(pushed == value - 3, ring);
        }
        CHECK(q->lost() == 9, ring);
        CHECK((pop_all(*q) == std::vector<int>{10, 11, 12}), ring);
    }
    for (std::size_t capacity : {std::size_t{0}, std::size_t{6}}) {
        CHECK(!Over::over(slots, 5, capacity).has_value(), ring);
    }
    CHECK(!Over::over(nullptr, 5, 3).has_value(), ring);
}

void the_locked_ring_gives_every_value_one_owner_on_many_threads() {
    constexpr int kProducers = 3;
    constexpr int kPerProducer = 2000;
    queue::LockedRing<int, 2, OnFull::EvictOldest, true, std::mutex> q;
    std::mutex owners_lock;
    std::vector<int> owners;
    std::atomic<std::uint64_t> evictions{0};

    std::vector<std::thread> producers;
    for (int who = 0; who < kProducers; ++who) {
        producers.emplace_back([&, who] {
            for (int k = 0; k < kPerProducer; ++k) {
                int value = who * kPerProducer + k;
                const RingPush answer = q.try_push(std::move(value));
                if (answer == RingPush::Pushed) {
                    continue;
                }
                const std::lock_guard<std::mutex> hold(owners_lock);
                if (answer == RingPush::Evicted) {
                    owners.push_back(value);
                    evictions.fetch_add(1, std::memory_order_relaxed);
                } else {
                    owners.push_back(-1);
                }
            }
        });
    }
    std::thread consumer([&] {
        for (;;) {
            auto answer = q.try_pop();
            if (answer.status == RingPop::Popped) {
                const std::lock_guard<std::mutex> hold(owners_lock);
                owners.push_back(*answer.value);
            } else if (answer.status == RingPop::Closed) {
                return;
            } else {
                std::this_thread::yield();
            }
        }
    });
    for (std::thread &producer : producers) {
        producer.join();
    }
    const std::uint64_t lost = q.lost();
    q.close();
    consumer.join();
    q.drain([&owners](int value) { owners.push_back(value); });

    CHECK(lost == evictions.load(std::memory_order_relaxed), "every eviction is counted lost");
    std::sort(owners.begin(), owners.end());
    std::vector<int> expected(static_cast<std::size_t>(kProducers * kPerProducer));
    for (std::size_t i = 0; i < expected.size(); ++i) {
        expected[i] = static_cast<int>(i);
    }
    CHECK(owners == expected, "every value pushed has exactly one owner");
}

}  // namespace

int main() {
    a_refusing_ring_leaves_the_element_with_the_push<SequentialRefuse>("sequential");
    a_refusing_ring_leaves_the_element_with_the_push<LockedRefuse>("locked");
    a_dropping_ring_leaves_the_newest_with_the_push_and_counts_it<SequentialDrop>("sequential");
    a_dropping_ring_leaves_the_newest_with_the_push_and_counts_it<LockedDrop>("locked");
    an_evicting_ring_leaves_the_oldest_in_the_argument_and_counts_it<SequentialEvict>("sequential");
    an_evicting_ring_leaves_the_oldest_in_the_argument_and_counts_it<LockedEvict>("locked");
    a_closed_ring_delivers_what_it_held_and_then_answers_closed<SequentialClosable>("sequential");
    a_closed_ring_delivers_what_it_held_and_then_answers_closed<LockedClosable>("locked");
    a_drain_hands_back_what_the_ring_held_oldest_first<SequentialDrain>("sequential");
    a_drain_hands_back_what_the_ring_held_oldest_first<LockedDrain>("locked");
    a_ring_destroys_each_element_once_by_its_last_owner<SequentialTracked>("sequential");
    a_ring_destroys_each_element_once_by_its_last_owner<LockedTracked>("locked");
    a_ring_in_static_storage_is_usable();
    a_ring_over_lent_slots_evicts_in_order_below_its_slot_count<
        queue::SequentialRingOver<int, OnFull::EvictOldest, false>>("sequential");
    a_ring_over_lent_slots_evicts_in_order_below_its_slot_count<
        queue::LockedRingOver<int, OnFull::EvictOldest, false, std::mutex>>("locked");
    the_locked_ring_gives_every_value_one_owner_on_many_threads();

    if (failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    std::puts("queue_ring_runtime_test: all checks passed");
    return 0;
}
