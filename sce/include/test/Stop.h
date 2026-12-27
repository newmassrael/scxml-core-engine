// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The stop of a run from outside (docs/SCE_TEST_PROFILE.md §12.4): a flag the
// caller of a run makes, hands the run, and raises from any thread, and the
// calls that wake whoever waits for something else meanwhile. The Rust sibling
// is `sce_rust_runtime::test::Stop`.

#ifndef SCE_CPP_TEST_STOP_H
#define SCE_CPP_TEST_STOP_H

#include <algorithm>
#include <atomic>
#include <condition_variable>
#include <cstdint>
#include <deque>
#include <exception>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <thread>
#include <utility>

namespace SCE::Test {

namespace detail {

/// What the copies of a stop, and the handles of its calls, share. Nothing of a
/// caller runs while `mutex` is held.
struct StopShared {
    /// A call registered with the stop, by the number it was registered as.
    struct Call {
        std::uint64_t id;
        std::function<void()> wake;
    };

    /// The call being made, and the thread that makes it, which is the one that
    /// raised the stop.
    struct Making {
        std::uint64_t id;
        std::thread::id on;
    };

    /// Raised with `mutex` held, so that a call is either registered before and
    /// made by the thread that raises, or finds the stop raised.
    std::atomic<bool> raised{false};
    std::mutex mutex;
    /// Notified as each call has been made.
    std::condition_variable made;
    std::uint64_t registered = 0;
    /// The calls still to be made: all of them until the stop is raised.
    std::deque<Call> waiting;
    std::optional<Making> making;
};

}  // namespace detail

/// A call registered with a stop (Stop::onStop()), which is taken back as this
/// is destroyed.
class [[nodiscard]] StopCallback {
public:
    StopCallback(StopCallback &&other) noexcept : shared_(std::move(other.shared_)), id_(other.id_) {}

    StopCallback &operator=(StopCallback &&other) noexcept {
        if (this != &other) {
            takeBack();
            shared_ = std::move(other.shared_);
            id_ = other.id_;
        }
        return *this;
    }

    StopCallback(const StopCallback &) = delete;
    StopCallback &operator=(const StopCallback &) = delete;

    ~StopCallback() {
        takeBack();
    }

private:
    friend class Stop;

    /// The handle of a call that was made as it was to be registered.
    StopCallback() = default;

    StopCallback(std::shared_ptr<detail::StopShared> shared, std::uint64_t id) : shared_(std::move(shared)), id_(id) {}

    void takeBack() {
        const std::shared_ptr<detail::StopShared> shared = std::move(shared_);
        if (!shared) {
            return;
        }
        std::function<void()> takenBack;
        std::unique_lock<std::mutex> lock(shared->mutex);
        const auto place = std::find_if(shared->waiting.begin(), shared->waiting.end(),
                                        [this](const detail::StopShared::Call &call) { return call.id == id_; });
        if (place != shared->waiting.end()) {
            // What the call holds is destroyed with the lock free: that is a
            // call into its owner, which may register or take back another.
            takenBack = std::move(place->wake);
            shared->waiting.erase(place);
            lock.unlock();
            return;
        }
        const std::thread::id here = std::this_thread::get_id();
        shared->made.wait(lock,
                          [&] { return !shared->making || shared->making->id != id_ || shared->making->on == here; });
    }

    /// The stop; none for a call that is not to be taken back.
    std::shared_ptr<detail::StopShared> shared_;
    /// The number of the call in it.
    std::uint64_t id_ = 0;
};

/**
 * @brief A stop of a run of a test case, which the run's caller makes and hands
 *        it (TestCaseRun::runUnlessStopped())
 *
 * A copy is the same stop. The caller keeps one and raises it from any thread,
 * and the run's system adapter may hold another, by which it leaves the wait it
 * is in: the run asks its adapter on its own thread and cannot interrupt it. An
 * adapter that waits for something else (a socket, a condition) says with
 * onStop() how it is woken.
 *
 * A raised stop stays raised. Handed to several runs it stops each of them, one
 * that has not started included, and a new run is stopped by a new stop.
 */
class Stop {
public:
    /// A stop that is not raised.
    Stop() : shared_(std::make_shared<detail::StopShared>()) {}

    /// Raises the stop, and then makes each call registered with it (onStop()),
    /// here, before it returns. What the caller wrote before it is seen by
    /// whoever sees the stop raised.
    ///
    /// Raising a raised stop does nothing: the calls are those of the thread
    /// that raised it first, which may still be making them.
    ///
    /// Where a call throws, the first exception goes on from here once every
    /// other call was made.
    void stop() const {
        const std::shared_ptr<detail::StopShared> shared = shared_;
        std::unique_lock<std::mutex> lock(shared->mutex);
        if (shared->raised.exchange(true, std::memory_order_acq_rel)) {
            return;
        }
        std::exception_ptr thrown;
        while (!shared->waiting.empty()) {
            detail::StopShared::Call call = std::move(shared->waiting.front());
            shared->waiting.pop_front();
            shared->making = detail::StopShared::Making{call.id, std::this_thread::get_id()};
            lock.unlock();
            // Whoever waits is woken, whatever becomes of the call before its
            // own, and no handle waits for a call that is over.
            try {
                call.wake();
            } catch (...) {
                if (!thrown) {
                    thrown = std::current_exception();
                }
            }
            // What the call holds is gone before a handle that waits for it goes
            // on.
            call.wake = nullptr;
            lock.lock();
            shared->making.reset();
            shared->made.notify_all();
        }
        lock.unlock();
        if (thrown) {
            std::rethrow_exception(thrown);
        }
    }

    /// Whether the stop was raised.
    bool isStopped() const noexcept {
        return shared_->raised.load(std::memory_order_acquire);
    }

    /// Calls @p wake once: on the thread that raises the stop, after it is
    /// raised, or here, where it is raised already.
    ///
    /// Destroyed, the handle takes the call back, and what @p wake holds is
    /// destroyed with it, a socket among it; a call that is being made on another
    /// thread is waited for. So whoever waits registers a call for each wait it
    /// goes into, however short, and destroys the handle when the wait is over.
    ///
    /// A handle destroyed under a lock that @p wake takes hangs: destroy it with
    /// the lock free. Destroyed within the call itself, it waits for nothing.
    StopCallback onStop(std::function<void()> wake) const {
        std::unique_lock<std::mutex> lock(shared_->mutex);
        if (isStopped()) {
            lock.unlock();
            wake();
            return StopCallback();
        }
        const std::uint64_t id = shared_->registered++;
        shared_->waiting.push_back({id, std::move(wake)});
        return StopCallback(shared_, id);
    }

private:
    std::shared_ptr<detail::StopShared> shared_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_STOP_H
