// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender,
// its parent or a running child, written or computed alike, and any other is
// error.communication (docs/adr/0214, the amendment of 2026-12-09) — C++ AOT.
//
// Fixture:
// integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_test(a_session_is_reached_by_its_id_written_or_computed ...)`.

#include "a_session_is_reached_by_its_id_written_or_computed_sm.h"
#include "scripting/ScriptEngineProvider.h"

#include <chrono>
#include <cstdint>
#include <gtest/gtest.h>
#include <memory>
#include <optional>
#include <string>

namespace SCE::Tests {

namespace {

using SM = SCE::Generated::a_session_is_reached_by_its_id_written_or_computed::
    a_session_is_reached_by_its_id_written_or_computed;

std::string show(const std::optional<int64_t> &value) {
    return value ? std::to_string(*value) : std::string("<unreadable>");
}

}  // namespace

TEST(ASessionIsReachedByItsIdWrittenOrComputedAotTest, ASessionIsReachedByItsIdWrittenOrComputed) {
    SM sm;
    if constexpr (SM::PolicyType::NEEDS_SCRIPT_ENGINE) {
        sm.setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                 [](::SCE::IScriptEngine *) {}));
    }
    EXPECT_EQ(sm.initialize(), std::nullopt);
    EXPECT_TRUE(sm.runUntilCompletion(std::chrono::seconds(3))) << "the machine never completed";

    EXPECT_EQ(sm.terminalState(), SM::State::Done) << "the run must end in `done`";
    EXPECT_EQ(sm.selfBare(), std::optional<int64_t>(1)) << "selfBare = " << show(sm.selfBare());
    EXPECT_EQ(sm.selfNamed(), std::optional<int64_t>(1)) << "selfNamed = " << show(sm.selfNamed());
    EXPECT_EQ(sm.selfLocated(), std::optional<int64_t>(1)) << "selfLocated = " << show(sm.selfLocated());
    EXPECT_EQ(sm.parentNamed(), std::optional<int64_t>(1)) << "parentNamed = " << show(sm.parentNamed());
    EXPECT_EQ(sm.parentLocated(), std::optional<int64_t>(1)) << "parentLocated = " << show(sm.parentLocated());
    EXPECT_EQ(sm.childLocated(), std::optional<int64_t>(1)) << "childLocated = " << show(sm.childLocated());
    EXPECT_EQ(sm.siblingRefused(), std::optional<int64_t>(1)) << "siblingRefused = " << show(sm.siblingRefused());
    EXPECT_EQ(sm.siblingReached(), std::optional<int64_t>(0)) << "siblingReached = " << show(sm.siblingReached());
    EXPECT_EQ(sm.commErrors(), std::optional<int64_t>(6)) << "commErrors = " << show(sm.commErrors());
    EXPECT_EQ(sm.afterMissing(), std::optional<int64_t>(0)) << "afterMissing = " << show(sm.afterMissing());
    EXPECT_EQ(sm.afterMissingLocated(), std::optional<int64_t>(0))
        << "afterMissingLocated = " << show(sm.afterMissingLocated());
    EXPECT_EQ(sm.afterNonAscii(), std::optional<int64_t>(0)) << "afterNonAscii = " << show(sm.afterNonAscii());
    EXPECT_EQ(sm.afterNotText(), std::optional<int64_t>(0)) << "afterNotText = " << show(sm.afterNotText());
    EXPECT_EQ(sm.afterBarePrefix(), std::optional<int64_t>(0)) << "afterBarePrefix = " << show(sm.afterBarePrefix());
    EXPECT_EQ(sm.afterInvokeName(), std::optional<int64_t>(0)) << "afterInvokeName = " << show(sm.afterInvokeName());
}

}  // namespace SCE::Tests
