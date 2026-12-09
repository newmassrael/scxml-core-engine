// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Where a <send target> that names a session by its id goes:
// tests/send_target/session_target_cases.json, the table every lane's
// classifier reads (docs/adr/0214, the amendment of 2026-12-09).
// SendHelper::classifyTarget is the C++ core's reader, the Interpreter's and
// every generated C++ machine's. Red if a location is decoded other than as
// RFC 3986's octets read as UTF-8, if a location naming no session is taken
// for some session, or if a written id is decoded.

#include "common/SendHelper.h"

#include <fstream>
#include <gtest/gtest.h>
#include <nlohmann/json.hpp>
#include <string>

TEST(SessionTarget, ClassifyTargetAgreesWithTheSharedTable) {
    using Kind = SCE::SendHelper::SendTarget::Kind;
    std::ifstream file(SCE_SESSION_TARGET_TABLE);
    const auto table = nlohmann::json::parse(file);
    const auto &cases = table.at("cases");
    // A floor, not an equality: adding a case must not have to touch it, but
    // a table that stopped being read must not pass either.
    ASSERT_GE(cases.size(), 20u) << "the table was not read from " << SCE_SESSION_TARGET_TABLE;
    for (const auto &row : cases) {
        const auto name = row.at("name").get<std::string>();
        const auto target = row.at("target").get<std::string>();
        const auto own = row.at("own").get<std::string>();
        const auto kind = row.at("kind").get<std::string>();
        const auto got = SCE::SendHelper::classifyTarget(target, own);
        if (kind == "self") {
            EXPECT_EQ(got.kind, Kind::SelfExternal) << name;
        } else if (kind == "session") {
            EXPECT_EQ(got.kind, Kind::Session) << name;
            EXPECT_EQ(got.id, row.at("id").get<std::string>()) << name;
        } else {
            ASSERT_EQ(kind, "unreachable") << name;
            EXPECT_EQ(got.kind, Kind::Unreachable) << name;
        }
    }
}
