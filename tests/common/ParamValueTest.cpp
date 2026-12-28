// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The value a `<send>` holds a composed param in is written by one function object of its type,
// made of the writers of its parts (docs/adr/0086, section 5.2): each scalar as a scalar param
// is written, a list as an array in its order and an absent value as `null`, at any depth.

#include "common/ParamValue.h"

#include <gtest/gtest.h>

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <variant>
#include <vector>

namespace {

enum class Level { Low, High };

const char *sceLogName(Level level) {
    return level == Level::Low ? "low" : "high";
}

}  // namespace

TEST(ParamValue, AScalarIsHeldAsAScalarParamIs) {
    const auto write = SCE::Common::paramValue();
    EXPECT_EQ(std::get<int64_t>(write(uint32_t{4294967295u})), 4294967295);
    EXPECT_EQ(std::get<int64_t>(write(int8_t{-1})), -1);
    EXPECT_EQ(std::get<std::string>(write(uint64_t{18446744073709551615u})), "18446744073709551615");
    EXPECT_EQ(std::get<double>(write(1.5f)), 1.5);
    EXPECT_TRUE(std::get<bool>(write(true)));
    EXPECT_EQ(std::get<std::string>(write(std::string("a\0b", 3))), std::string("a\0b", 3));
    EXPECT_EQ(std::get<std::string>(write(Level::High)), "high");
    EXPECT_EQ(std::get<std::string>(write(std::vector<uint8_t>{0x41, 0xFF})), "A\xC3\xBF");
}

TEST(ParamValue, AListAndAnAbsentValueAreHeldAtAnyDepth) {
    const std::vector<std::optional<std::vector<uint8_t>>> held{std::vector<uint8_t>{2, 1}, std::nullopt};
    // The innermost list is of numbers here, so it is written element by element.
    const ::ScriptValue written =
        SCE::Common::paramList(SCE::Common::paramOptional(SCE::Common::paramList(SCE::Common::paramValue())))(held);
    const auto &rows = std::get<std::shared_ptr<::ScriptArray>>(written)->elements;
    ASSERT_EQ(rows.size(), 2u);
    const auto &row = std::get<std::shared_ptr<::ScriptArray>>(rows[0])->elements;
    ASSERT_EQ(row.size(), 2u);
    EXPECT_EQ(std::get<int64_t>(row[0]), 2);
    EXPECT_EQ(std::get<int64_t>(row[1]), 1);
    EXPECT_TRUE(std::holds_alternative<::ScriptNull>(rows[1]));

    const ::ScriptValue empty = SCE::Common::paramList(SCE::Common::paramValue())(std::vector<uint8_t>{});
    EXPECT_TRUE(std::get<std::shared_ptr<::ScriptArray>>(empty)->elements.empty());
}
