// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "scripting/PlatformExecutionHelper.h"
#include "common/LogToLogger.h"
#include "common/ThreadSupport.h"
#include "quickjs.h"
#include "scripting/QuickJSLimits.h"
#include <condition_variable>
#include <mutex>
#include <queue>
#include <thread>

namespace SCE {

#if !SCE_HAS_THREADS

/**
 * @brief Host-driven executor: direct function calls on the caller's thread
 *
 * The model of a build without threads (common/ThreadSupport.h): there is no
 * worker to queue to, so an operation runs when it is asked for.
 */
class SynchronousExecutionHelper : public PlatformExecutionHelper {
private:
    JSRuntime *runtime_ = nullptr;

public:
    SynchronousExecutionHelper() {
        SCE_LOG_DEBUG("PlatformExecutionHelper: Synchronous executor initialized (host-driven)");

        // The QuickJS runtime lives on the one thread there is
        runtime_ = JS_NewRuntime();
        if (!runtime_) {
            SCE_LOG_ERROR("PlatformExecutionHelper: Failed to create QuickJS runtime");
        }
    }

    ~SynchronousExecutionHelper() override {
        if (runtime_) {
            JS_FreeRuntime(runtime_);
            runtime_ = nullptr;
        }
        SCE_LOG_DEBUG("PlatformExecutionHelper: Synchronous executor destroyed");
    }

    std::future<ScriptResult> executeAsync(std::function<ScriptResult()> operation) override {
        // Execute immediately (no worker thread), on the stack the caller has left
        // it: judged here, since each call may stand elsewhere on it.
        if (runtime_) {
            QuickJSLimits::holdToThreadStack(runtime_);
        }
        ScriptResult result = operation();
        std::promise<ScriptResult> promise;
        promise.set_value(std::move(result));
        return promise.get_future();
    }

    void shutdown() override {
        // Free the runtime during shutdown (not in the destructor)
        // QuickJS: All contexts must be freed before freeing runtime
        if (runtime_) {
            SCE_LOG_DEBUG("PlatformExecutionHelper: Synchronous executor - freeing runtime");
            JS_FreeRuntime(runtime_);
            runtime_ = nullptr;
        }
        SCE_LOG_DEBUG("PlatformExecutionHelper: Synchronous executor shutdown complete");
    }

    void reset() override {
        // No worker thread to restart
        SCE_LOG_DEBUG("PlatformExecutionHelper: Synchronous executor reset (no-op)");
    }

    JSRuntime *getRuntimePointer() override {
        return runtime_;
    }

    void waitForRuntimeInitialization() override {
        // Runtime created synchronously, no wait needed
    }
};

#else  // SCE_HAS_THREADS

/**
 * @brief Threaded executor: worker thread with request queue
 *
 * Zero Duplication: the threaded model's logic isolated in this class
 *
 * Thread-safe execution for concurrent state machine instances
 *
 * Architecture:
 * - Main thread: Queues operations via executeAsync()
 * - Worker thread: Processes queued operations in order
 * - Thread safety: Mutex protects the queue and both flags, condition variables
 *   signal new work and a created runtime
 */
class QueuedExecutionHelper : public PlatformExecutionHelper {
private:
    struct QueuedOperation {
        std::function<ScriptResult()> operation;
        std::promise<ScriptResult> promise;

        QueuedOperation(std::function<ScriptResult()> op) : operation(std::move(op)) {}
    };

    JSRuntime *runtime_ = nullptr;
    std::queue<std::unique_ptr<QueuedOperation>> operationQueue_;
    mutable std::mutex queueMutex_;
    mutable std::condition_variable queueCondition_;
    mutable std::condition_variable runtimeInitCondition_;
    std::thread workerThread_;

    // Each flag is what a wait on one of the condition variables above reads
    // in its predicate, so each is read and written only while `queueMutex_`
    // is held. A waiter reads its predicate under the mutex and only then
    // blocks; a flag stored without the mutex can land between those two
    // steps, its notification with it, and the waiter then blocks on a wakeup
    // that has already been sent. Being `std::atomic` does not prevent that —
    // the race is about ordering against the wait, not about tearing — it
    // only makes the unguarded store legal, and so invisible to
    // ThreadSanitizer. As plain `bool`s, an access made without the mutex is a
    // data race, which a ThreadSanitizer build (`scripts/build_tsan.sh`)
    // reports on any run that makes one, whatever the interleaving.
    bool shouldStop_ = false;
    bool runtimeInitialized_ = false;

    /**
     * @brief Worker thread main loop
     *
     * W3C SCXML: Sequential execution of JavaScript operations
     *
     * QuickJS Thread Safety: Runtime created on worker thread
     */
    void workerLoop() {
        SCE_LOG_DEBUG("PlatformExecutionHelper: Worker thread started");

        // W3C SCXML: Create QuickJS runtime on worker thread for thread safety
        runtime_ = JS_NewRuntime();
        if (!runtime_) {
            SCE_LOG_ERROR("PlatformExecutionHelper: Failed to create QuickJS runtime on worker thread");
        } else {
            // Every operation runs on this thread, whose stack is the platform's
            // default and may be less than QuickJS allows itself.
            QuickJSLimits::holdToThreadStack(runtime_);
        }

        // Signal that runtime is ready
        {
            std::lock_guard<std::mutex> lock(queueMutex_);
            runtimeInitialized_ = true;
        }
        runtimeInitCondition_.notify_one();
        SCE_LOG_DEBUG("PlatformExecutionHelper: Runtime created on worker thread");

        while (true) {
            std::unique_ptr<QueuedOperation> operation;

            // Wait for work or shutdown signal
            {
                std::unique_lock<std::mutex> lock(queueMutex_);
                queueCondition_.wait(lock, [this] { return !operationQueue_.empty() || shouldStop_; });

                if (shouldStop_ && operationQueue_.empty()) {
                    SCE_LOG_DEBUG("PlatformExecutionHelper: Worker thread stopping");
                    break;
                }

                if (!operationQueue_.empty()) {
                    operation = std::move(operationQueue_.front());
                    operationQueue_.pop();
                }
            }

            // Execute operation outside of lock
            if (operation) {
                try {
                    ScriptResult result = operation->operation();
                    operation->promise.set_value(std::move(result));
                } catch (const std::exception &e) {
                    SCE_LOG_ERROR("PlatformExecutionHelper: Operation failed: {}", e.what());
                    operation->promise.set_value(ScriptResult::createError(std::string("Exception: ") + e.what()));
                } catch (...) {
                    SCE_LOG_ERROR("PlatformExecutionHelper: Operation failed with unknown exception");
                    operation->promise.set_value(ScriptResult::createError("Unknown exception"));
                }
            }
        }

        // Cleanup runtime on worker thread
        if (runtime_) {
            JS_FreeRuntime(runtime_);
            runtime_ = nullptr;
        }

        SCE_LOG_DEBUG("PlatformExecutionHelper: Worker thread stopped");
    }

public:
    QueuedExecutionHelper() : shouldStop_(false), runtimeInitialized_(false) {
        SCE_LOG_DEBUG("PlatformExecutionHelper: Queued executor starting worker thread");
        workerThread_ = std::thread(&QueuedExecutionHelper::workerLoop, this);
    }

    ~QueuedExecutionHelper() override {
        shutdown();
        SCE_LOG_DEBUG("PlatformExecutionHelper: Queued executor destroyed");
    }

    std::future<ScriptResult> executeAsync(std::function<ScriptResult()> operation) override {
        auto queuedOp = std::make_unique<QueuedOperation>(std::move(operation));
        auto future = queuedOp->promise.get_future();

        {
            std::lock_guard<std::mutex> lock(queueMutex_);
            // Nothing will ever run this once the worker has been joined, and
            // every caller of this class waits on the future with `.get()`.
            // Queueing into a stopped executor therefore hangs the caller
            // forever, with no log line, no error and no timeout — measured
            // 2026-08-19 as a 180-second ctest timeout whose only clue was the
            // name of the test it was sitting in. Answer instead: a caller that
            // reached a shut-down engine gets to see that it did.
            //
            // A `shutdown()` racing with this call is not the dangerous case.
            // The worker breaks only when `shouldStop_` is set AND the queue is
            // empty, so anything pushed before the join still runs. What cannot
            // be served is a push that arrives after it — and after the join
            // `shouldStop_` is true, which is what this reads.
            if (shouldStop_) {
                SCE_LOG_ERROR("PlatformExecutionHelper: executeAsync on a shut-down executor; "
                              "the operation was refused rather than queued to a stopped worker");
                queuedOp->promise.set_value(ScriptResult::createError(
                    "script engine is shut down; call reset() or initialize() before executing"));
                return future;
            }
            operationQueue_.push(std::move(queuedOp));
        }
        queueCondition_.notify_one();

        return future;
    }

    void shutdown() override {
        SCE_LOG_DEBUG("PlatformExecutionHelper: Queued executor shutdown requested");

        {
            // Stored without the mutex, this flag and the notify below could
            // both land after the worker had read its predicate as false and
            // before it blocked: the notification found no waiter, the worker
            // slept for good, and the join below never returned. Measured
            // 2026-09-25 on a build machine: IntegrationTests hung in a test's
            // SetUp, in JSEngine::reset -> shutdown -> join, with the worker
            // parked in its wait — about once in ten thousand resets.
            std::lock_guard<std::mutex> lock(queueMutex_);
            if (shouldStop_) {
                SCE_LOG_DEBUG("PlatformExecutionHelper: Already shut down");
                return;
            }
            shouldStop_ = true;
        }
        queueCondition_.notify_one();

        if (workerThread_.joinable()) {
            SCE_LOG_DEBUG("PlatformExecutionHelper: Joining worker thread");
            workerThread_.join();
            SCE_LOG_DEBUG("PlatformExecutionHelper: Worker thread joined");
        }
    }

    void reset() override {
        SCE_LOG_DEBUG("PlatformExecutionHelper: Queued executor reset");

        // Stop existing worker; `shutdown()` itself answers whether one runs
        shutdown();

        {
            std::lock_guard<std::mutex> lock(queueMutex_);

            // Clear any remaining operations
            while (!operationQueue_.empty()) {
                auto op = std::move(operationQueue_.front());
                operationQueue_.pop();
                // Set error for pending operations
                op->promise.set_value(ScriptResult::createError("JSEngine reset"));
            }

            shouldStop_ = false;
            runtimeInitialized_ = false;
        }

        // Start new worker (will create new runtime on worker thread)
        workerThread_ = std::thread(&QueuedExecutionHelper::workerLoop, this);
        SCE_LOG_DEBUG("PlatformExecutionHelper: Worker thread restarted");
    }

    JSRuntime *getRuntimePointer() override {
        return runtime_;
    }

    void waitForRuntimeInitialization() override {
        // Wait for worker thread to create runtime
        std::unique_lock<std::mutex> lock(queueMutex_);
        runtimeInitCondition_.wait(lock, [this] { return runtimeInitialized_; });
    }
};

#endif  // SCE_HAS_THREADS

// Factory function implementation
std::unique_ptr<PlatformExecutionHelper> createPlatformExecutor() {
#if !SCE_HAS_THREADS
    SCE_LOG_DEBUG("PlatformExecutionHelper: Creating synchronous executor (host-driven)");
    return std::make_unique<SynchronousExecutionHelper>();
#else
    SCE_LOG_DEBUG("PlatformExecutionHelper: Creating queued executor (threaded)");
    return std::make_unique<QueuedExecutionHelper>();
#endif
}

}  // namespace SCE
