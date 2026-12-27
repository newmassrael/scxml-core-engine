// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The failures of the test system (test/Failure.h; docs/adr/0247, D6): the name
// of each class, which the frames of a run give it, and the line a person reads.
// Each case is the twin of the Rust runtime's of the same subject, in
// backends/rust/runtime/src/test/failure.rs.

#include <gtest/gtest.h>

#include <fstream>
#include <optional>
#include <set>
#include <sstream>
#include <string>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Failure.h"

#ifndef SCE_PROJECT_ROOT
#define SCE_PROJECT_ROOT "."
#endif

namespace {

using SCE::Saved::JsonValue;
using SCE::Test::AdapterFailure;
using SCE::Test::FailureClass;
using SCE::Test::RunFailure;
using SCE::Test::RuntimeFailure;
using SCE::Test::TestSystemFailure;

/// The names the frames of a run give the classes of a failure
/// (`schemas/sce-test-run-frame.v1.schema.json`); empty, and a failure, where the
/// schema names none.
std::set<std::string> namesOfTheFrames() {
    const std::string path = std::string(SCE_PROJECT_ROOT) + "/schemas/sce-test-run-frame.v1.schema.json";
    std::ifstream in(path);
    EXPECT_TRUE(in.is_open()) << "not readable: " << path;
    std::ostringstream buffer;
    buffer << in.rdbuf();
    const JsonValue schema = SCE::Saved::parseJson(buffer.str());
    const JsonValue *within = &schema;
    for (const char *member : {"definitions", "failed", "properties", "failure", "properties", "class", "enum"}) {
        within = within->isObject() ? within->asObject().get(member) : nullptr;
        if (within == nullptr) {
            ADD_FAILURE() << "the frames' schema names no class of a failure: it has no '" << member << "'";
            return {};
        }
    }
    std::set<std::string> names;
    for (const JsonValue &name : within->asArray()) {
        names.insert(name.asString());
    }
    return names;
}

/// Each class has the name the frames of a run give it, no two have one, and the
/// frames name beside them only the classes of a run a manager drives, which this
/// runtime does not state.
TEST(AFailure, OfEachClassHasTheNameTheFramesOfARunGiveIt) {
    const std::vector<FailureClass> classes = {
        AdapterFailure::UpperTesterUnreachable,
        AdapterFailure::UpperTesterLost,
        AdapterFailure::TestLinkUnavailable,
        AdapterFailure::RecorderFailed,
        AdapterFailure::ObservationIncomplete,
        AdapterFailure::AdapterFailed,
        RuntimeFailure::TraceUnfit,
        RuntimeFailure::AdapterMissing,
    };
    std::set<std::string> names{"frames-not-taken", "request-broken", "program-fault"};
    for (const FailureClass &failure : classes) {
        EXPECT_TRUE(names.insert(SCE::Test::nameOf(failure)).second)
            << SCE::Test::nameOf(failure) << " is the name of another class";
    }
    EXPECT_EQ(names, namesOfTheFrames());
}

/// A failure is told as its class, the system port it is of and its words, whoever
/// states it.
TEST(AFailure, IsToldWithItsClassItsPortAndItsWords) {
    const TestSystemFailure stated(AdapterFailure::TestLinkUnavailable, "the local address is in use");
    EXPECT_STREQ(stated.what(), "test-link-unavailable: the local address is in use");
    const TestSystemFailure taken = stated.on("sut");
    EXPECT_STREQ(taken.what(), "test-link-unavailable: system port 'sut': the local address is in use");
    EXPECT_EQ(taken.failure().text(), taken.what());
    EXPECT_TRUE(taken.failure() ==
                (RunFailure{AdapterFailure::TestLinkUnavailable, std::string("sut"), "the local address is in use"}));
    EXPECT_FALSE(taken.failure() == stated.failure()) << "it is of a port";
    const RunFailure unfit{RuntimeFailure::TraceUnfit, std::nullopt, "it is another suite's"};
    EXPECT_EQ(unfit.text(), "trace-unfit: it is another suite's");
}

}  // namespace
