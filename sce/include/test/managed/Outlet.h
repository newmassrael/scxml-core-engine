// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The frames of a run on their way to the test manager (docs/adr/0247, D9): a queue
// the run puts them into and a thread that writes them, so that a manager that reads
// slowly keeps no run on a real clock waiting.
//
// What waits is bounded in bytes. On a real clock a frame that finds no room ends the
// run as a failure of the test system, and neither it nor any after it is written:
// what the manager is given is the beginning of the run with no gap in it. On a
// virtual clock the run waits for the room, which changes nothing of it, until a stop
// is raised or the manager is gone. The Rust sibling is `managed/outlet.rs` of the
// Rust runtime.

#ifndef SCE_CPP_TEST_MANAGED_OUTLET_H
#define SCE_CPP_TEST_MANAGED_OUTLET_H

#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <exception>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <utility>

#include "saved/SavedJson.h"
#include "test/Clock.h"
#include "test/Failure.h"
#include "test/Stop.h"
#include "test/managed/Frame.h"
#include "test/managed/Streams.h"

namespace SCE::Test::Managed {

/// The kinds of frame the bound is of, each of which the `end` counts.
enum class FrameKind : std::uint8_t {
    /// A `record`.
    Record,
    /// A `crossing`.
    Crossing,
    /// An `unsent`.
    Unsent
};

/// What became of the stream of a run.
struct Told {
    /// Whether `started` is in it.
    bool started = false;
    Counts counts;
};

/// Raises @p stop; what a call registered with it threw, for a person, and none where
/// none did. It is for a thread nobody would hear the exception of.
inline std::optional<std::string> raised(const Stop &stop) {
    try {
        stop.stop();
        return std::nullopt;
    } catch (const std::exception &thrown) {
        return std::string(thrown.what());
    } catch (...) {
        return std::string("an exception that says nothing");
    }
}

/**
 * @brief The queue of a run a stop stops, and the thread that writes what is put into
 *        it
 *
 * The run puts its frames into it (start(), tell()), and once it is over finish()
 * says what became of them. It is destroyed on the thread that made it, once nobody
 * puts a frame into it any more.
 */
class Outlet {
public:
    /// The queue of a run @p stop stops, in which @p bound bytes may wait to be
    /// written to @p output, which outlives it.
    Outlet(Output &output, std::size_t bound, const Stop &stop)
        : output_(output), bound_(bound), stop_(stop), onStop_(stop.onStop([this] {
              {
                  const std::lock_guard<std::mutex> lock(mutex_);
                  stopped_ = true;
              }
              changed_.notify_all();
          })),
          writer_([this] { writeOut(); }) {}

    ~Outlet() {
        joined();
    }

    Outlet(const Outlet &) = delete;
    Outlet &operator=(const Outlet &) = delete;

    /// Hands over @p started, the first frame of a run, whose clock is @p clock. It is
    /// not counted in the bound: there is one of it, and nothing stands before it.
    void start(const Clock &clock, const SCE::Saved::JsonValue &started) {
        std::string text = Frame::line(started);
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            waits_ = !clock.utcUs().has_value();
            told_.started = true;
            waiting_.push_back(Line{std::move(text), 0});
        }
        changed_.notify_all();
    }

    /// Hands over @p said, a frame of the kind @p kind. The first that finds no room is
    /// the failure of the run; it is lost, and so is each one after it. One that found
    /// none because the run is to end anyway, by a stop or without its manager, is lost
    /// and no failure.
    std::optional<RunFailure> tell(FrameKind kind, const SCE::Saved::JsonValue &said) {
        std::string text = Frame::line(said);
        const std::size_t bytes = text.size();
        std::unique_lock<std::mutex> lock(mutex_);
        const auto over = [this] { return cut_ || gone_; };
        const auto fits = [this, bytes] { return bytes <= bound_ && taken_ <= bound_ - bytes; };
        if (bytes <= bound_ && waits_) {
            changed_.wait(lock, [&] { return over() || fits() || stopped_; });
        }
        if (!over() && fits()) {
            taken_ += bytes;
            waiting_.push_back(Line{std::move(text), bytes});
            ++countOf(kind);
            lock.unlock();
            changed_.notify_all();
            return std::nullopt;
        }
        // The run ends anyway where nobody reads it any more, and where a stop ended
        // its wait for room.
        const bool ends = over() || (waits_ && bytes <= bound_);
        const std::size_t taken = taken_;
        cut_ = true;
        ++told_.counts.lost;
        if (ends) {
            return std::nullopt;
        }
        const std::string bound = std::to_string(bound_);
        return RunFailure{RuntimeFailure::FramesNotTaken, std::nullopt,
                          bytes > bound_
                              ? "a frame of " + std::to_string(bytes) + " bytes is longer than the " + bound +
                                    " bytes that may wait for the test manager to read them"
                              : "the test manager had not read the frames that wait, " + std::to_string(taken) +
                                    " of the " + bound + " bytes that may, and a frame of " + std::to_string(bytes) +
                                    " bytes found no room"};
    }

    /// The run is over: waits until every frame that waits is written, however long the
    /// manager takes to read them, and answers what it was given. Throws NotWritten
    /// where the output failed, which is that the manager is gone.
    Told finish() {
        joined();
        const std::lock_guard<std::mutex> lock(mutex_);
        if (gone_) {
            throw NotWritten(*gone_);
        }
        return told_;
    }

private:
    /// A line that waits to be written.
    struct Line {
        std::string text;
        /// How much of the bound it takes up.
        std::size_t bytes;
    };

    std::uint64_t &countOf(FrameKind kind) {
        switch (kind) {
        case FrameKind::Record:
            return told_.counts.records;
        case FrameKind::Crossing:
            return told_.counts.crossings;
        case FrameKind::Unsent:
            break;
        }
        return told_.counts.unsent;
    }

    /// No frame comes any more: waits until the thread has written what waits.
    void joined() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            over_ = true;
        }
        changed_.notify_all();
        if (writer_.joinable()) {
            writer_.join();
        }
    }

    /// Writes the lines to the output as they come, each whole and at once, until the
    /// run is over and none waits. Where the output fails the manager is gone, and with
    /// it whoever would stop the run: the stop is raised.
    void writeOut() {
        while (true) {
            Line line;
            {
                std::unique_lock<std::mutex> lock(mutex_);
                changed_.wait(lock, [this] { return over_ || !waiting_.empty(); });
                if (waiting_.empty()) {
                    return;
                }
                line = std::move(waiting_.front());
                waiting_.pop_front();
            }
            std::optional<std::string> failed;
            try {
                output_.write(line.text);
            } catch (const std::exception &error) {
                failed = error.what();
            }
            {
                const std::lock_guard<std::mutex> lock(mutex_);
                taken_ -= line.bytes;
                gone_ = failed;
            }
            changed_.notify_all();
            if (failed) {
                if (const std::optional<std::string> thrown = raised(stop_)) {
                    const std::lock_guard<std::mutex> lock(mutex_);
                    gone_ = *failed + "; and what the stop of the run woke threw: " + *thrown;
                }
                return;
            }
        }
    }

    Output &output_;
    /// The most bytes of the counted frames that may wait.
    const std::size_t bound_;
    const Stop stop_;

    std::mutex mutex_;
    /// Notified as anything below changes.
    std::condition_variable changed_;
    std::deque<Line> waiting_;
    /// How much of the bound is taken up: by the lines that wait and the one that is
    /// being written.
    std::size_t taken_ = 0;
    /// The run waits for room: its clock is virtual.
    bool waits_ = false;
    /// The stop of the run is raised, so nobody waits for room any more.
    bool stopped_ = false;
    /// A frame found no room, so none after it is written.
    bool cut_ = false;
    /// The run is over: no frame comes any more.
    bool over_ = false;
    /// How the output failed, once it has: the manager is gone.
    std::optional<std::string> gone_;
    Told told_;

    // Last, so that both are over before what they use is destroyed.
    StopCallback onStop_;
    std::thread writer_;
};

}  // namespace SCE::Test::Managed

#endif  // SCE_CPP_TEST_MANAGED_OUTLET_H
