// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The recorder of a run (docs/adr/0102, section 3; docs/SCE_TTCN3_LANE.md §4): a
// system adapter that wraps another and records what crosses the system
// adapter, the boundary TRI places, as a trace of the test case, `inputs` and
// `outputs` (`schemas/sce-test-trace.v1.schema.json`), which either executor
// replays.
//
// - An input is recorded at the instant the run takes it, `NOW` of
//   docs/SCE_TEST_PROFILE.md §12.4 step 1, on the system port it arrives on: the
//   octets of a codec type, before anything reads them, and the value of an event
//   schema in its canonical form.
// - An output is recorded at the instant it is sent, as it crossed, once the
//   adapter the recorder wraps has taken it. One the adapter failed to take has
//   not crossed (docs/adr/0247, D8).
//
// An input the run never takes, one due after the test case ended, is not
// recorded: it never crossed. One the adapter hands the run at the instant a
// dynamic error ends it is recorded, since it crossed, though the end stops its
// delivery (docs/adr/0102, section 2.3); its replay ends the same way. The Rust
// sibling is `sce_rust_runtime::test::RecordingAdapter`.

#ifndef SCE_CPP_TEST_RECORDER_H
#define SCE_CPP_TEST_RECORDER_H

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "test/Clock.h"
#include "test/Crossing.h"
#include "test/Port.h"
#include "test/SystemAdapter.h"
#include "test/Trace.h"

namespace SCE::Test {

/// What a recorder saw cross the system adapter of one run, each list in the
/// order its messages crossed.
struct Recorded {
    /// The inputs the run took.
    std::vector<TraceMessage> inputs;
    /// The outputs the run sent and the adapter took.
    std::vector<TraceMessage> outputs;

    /// The record as the trace of the test case @p testCase of the suite @p suite,
    /// its outputs given, none where the run sent none.
    Trace trace(const std::string &suite, const std::string &testCase) const {
        return Trace{suite, testCase, inputs, outputs};
    }
};

/// The record of a run, shared with the caller while the run holds the adapter.
/// It is written on the thread of the run, and read once the run is over.
using Record = std::shared_ptr<const Recorded>;

/**
 * @brief A system adapter that records what crosses another: the trace player,
 *        or a live adapter of a consumer
 *
 * Every call is the wrapped adapter's, and so is its answer, a failure among
 * them.
 */
class RecordingAdapter : public SystemAdapter {
public:
    /// The recorder of @p inner, which is some adapter.
    explicit RecordingAdapter(std::unique_ptr<SystemAdapter> inner)
        : inner_(std::move(inner)), recorded_(std::make_shared<Recorded>()) {}

    /// What the recorder sees cross: a handle that outlives the run, which holds
    /// the adapter.
    Record record() const {
        return recorded_;
    }

    Clock start() override {
        return inner_->start();
    }

    void send(const std::string &systemPort, const Crossing &crossing, Instant now) override {
        inner_->send(systemPort, crossing, now);
        recorded_->outputs.push_back(TraceMessage::crossed(now, systemPort, crossing));
    }

    std::optional<Instant> nextInput(std::optional<Instant> until) override {
        return inner_->nextInput(until);
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        std::vector<std::pair<std::string, Crossing>> due = inner_->takeInputsDue(now);
        for (const auto &[systemPort, crossing] : due) {
            recorded_->inputs.push_back(TraceMessage::crossed(now, systemPort, crossing));
        }
        return due;
    }

    void close() override {
        inner_->close();
    }

private:
    std::unique_ptr<SystemAdapter> inner_;
    std::shared_ptr<Recorded> recorded_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_RECORDER_H
