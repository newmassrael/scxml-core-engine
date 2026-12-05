// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/* THREADS: 3 */

// What this harness is expected to catch, and what has not been measured: it
// requires no mutant. The C++ rings (sce/forge/queue_rings.h) write no memory
// order: every field of the table is a plain word, read and written only inside
// the lock the generated module names, and the gate's mutants rewrite the
// orderings of the queue headers, of which this ring has none. The lock here is
// the harness's own, a compare-and-swap that takes it and a release store that
// gives it back, as the C harness of the same name builds the deployment's
// critical section; GenMC reports an access of the table that the lock does not
// order as a non-atomic race. Chosen by reading and NOT run on GenMC when this
// was written; the gate prints each mutant, all of which survive here.

// The GenMC layer of ADR 0157 D5 item 3 for the C++ locked ring (ADR 0157 D3):
// the table of D1 run under a lock, here one built on `std::atomic`. It is the C
// harness of the same name (backends/c/forge-runtime/tests/genmc/
// locked_ring_evicts_and_closes.c) over the C++ runtime as it ships.
//
// A ring of one slot evicts and can be closed. A producer pushes two elements, so
// the second evicts the first unless the consumer took it or the close came
// between; a consumer pops once; a closer closes the queue and then reads the
// loss count. `main` drains what is left once every thread is joined. Held to D1:
//
//   - Conservation: each element has exactly one owner at the end, the consumer
//     that popped it, the producer it was evicted back to or closed out to, or
//     the drain;
//   - the loss count is the number of evictions, and the closer's read, made
//     after its close, counts no eviction that could not have come before it;
//   - a pop that answered closed found the queue closed and empty, so the drain
//     finds nothing.

#include <atomic>
#include <cassert>
#include <cstdint>
#include <optional>
#include <utility>

#include <pthread.h>

#include <sce/forge/queue_rings.h>

#include "genmc_cxx_support.h"

namespace {

namespace queue = ::SCE::Forge::Queue;

struct Element {
    std::uint64_t a;
    std::uint64_t b;
};

/// The lock: taken by a compare-and-swap from free to held, given back by a
/// release store.
class SpinLock {
public:
    void lock() noexcept {
        for (;;) {
            std::uint32_t expected = 0;
            if (held_.compare_exchange_strong(expected, 1, std::memory_order_acq_rel, std::memory_order_relaxed)) {
                return;
            }
        }
    }

    void unlock() noexcept {
        held_.store(0, std::memory_order_release);
    }

private:
    std::atomic<std::uint32_t> held_{0};
};

queue::LockedRing<Element, 1, queue::OnFull::EvictOldest, true, SpinLock> g_queue;

queue::RingPush g_pushed[2];
Element g_back[2];
queue::RingPop g_popped = queue::RingPop::Empty;
Element g_got;
std::uint64_t g_lost_read = 0;

void *produce(void *) {
    for (std::uint64_t i = 1; i <= 2; i++) {
        Element e{i, i};
        g_pushed[i - 1] = g_queue.try_push(std::move(e));
        // What the push left in its argument: the oldest after an eviction, its
        // own element after a close.
        g_back[i - 1] = e;
    }
    return nullptr;
}

void *consume(void *) {
    auto answer = g_queue.try_pop();
    g_popped = answer.status;
    if (answer.value) {
        g_got = *answer.value;
    }
    return nullptr;
}

void *shut(void *) {
    g_queue.close();
    g_lost_read = g_queue.lost();
    return nullptr;
}

}  // namespace

int main() {
    pthread_t producer;
    pthread_t consumer;
    pthread_t closer;
    pthread_create(&producer, nullptr, produce, nullptr);
    pthread_create(&consumer, nullptr, consume, nullptr);
    pthread_create(&closer, nullptr, shut, nullptr);
    pthread_join(producer, nullptr);
    pthread_join(consumer, nullptr);
    pthread_join(closer, nullptr);

    unsigned owners[3] = {0, 0, 0};
    unsigned evictions = 0;
    for (unsigned i = 0; i < 2; i++) {
        if (g_pushed[i] == queue::RingPush::Evicted) {
            assert(g_back[i].a == g_back[i].b);
            assert(g_back[i].a >= 1 && g_back[i].a <= 2);
            owners[g_back[i].a]++;
            evictions++;
        } else if (g_pushed[i] == queue::RingPush::Closed) {
            assert(g_back[i].a == i + 1 && g_back[i].b == i + 1);
            owners[i + 1]++;
        } else {
            assert(g_pushed[i] == queue::RingPush::Pushed);
        }
    }
    if (g_popped == queue::RingPop::Popped) {
        assert(g_got.a == g_got.b);
        assert(g_got.a >= 1 && g_got.a <= 2);
        owners[g_got.a]++;
    }
    g_queue.drain([&owners](Element left) {
        assert(g_popped != queue::RingPop::Closed);
        assert(left.a == left.b);
        assert(left.a >= 1 && left.a <= 2);
        owners[left.a]++;
    });
    assert(owners[1] == 1 && owners[2] == 1);
    assert(g_queue.lost() == evictions);
    assert(g_lost_read <= evictions);
    return 0;
}
