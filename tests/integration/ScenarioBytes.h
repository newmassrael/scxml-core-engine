// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A replay scenario as the C++ replays read it (docs/SCE_ACCEPTED_SUBSET.md §2.18, "A replay
// scenario"; sce-build/crates/emit/src/scenario_replay.rs). A byte string is written `{"hex": "<digits>"}`, two
// hexadecimal digits a byte, either case, and a machine's wire writes one as the text of its bytes,
// each byte the character of that code point: a scenario is read into that spelling as it is read,
// every value but its `deployment`, which is the text of a configuration file and is handed to the
// machine's reader as it is. A replay then hands a step's data to the machine, and compares what it
// holds, as the wire writes them, with no type in hand. A step's wait is read as its microseconds,
// whichever member states it (`stepWaitUs`). Shared by every C++ engine that replays a
// scenario: the generated machine (static_scenarios/StaticScenarioReplay) and the Interpreter
// (AStaticDatamodelRunsLoweredUnderTheInterpreterTest, StandardHostScenarioReplay.h).

#pragma once

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <stdexcept>
#include <string>

#include <nlohmann/json.hpp>

namespace SCE::Tests::Scenario {

/// The wire's text of the bytes @p digits writes, two hexadecimal digits a byte: each byte the
/// character of that code point, in UTF-8. Digits that are not two a byte are refused: the
/// vocabulary refuses the scenario (`bytes-hex`), and a replay that went on would hold the machine
/// to a value nobody meant.
inline std::string wireText(const std::string &digits) {
    const auto digit = [&digits](char c) -> unsigned {
        if (c >= '0' && c <= '9') {
            return static_cast<unsigned>(c - '0');
        }
        if (c >= 'a' && c <= 'f') {
            return static_cast<unsigned>(c - 'a' + 10);
        }
        if (c >= 'A' && c <= 'F') {
            return static_cast<unsigned>(c - 'A' + 10);
        }
        throw std::invalid_argument("'" + digits + "' holds a pair that is no hexadecimal byte");
    };
    if (digits.size() % 2 != 0) {
        throw std::invalid_argument("a byte string's hex is two digits a byte, and '" + digits +
                                    "' is an odd number of digits");
    }
    std::string text;
    for (std::size_t at = 0; at < digits.size(); at += 2) {
        const unsigned byte = digit(digits[at]) * 16 + digit(digits[at + 1]);
        if (byte < 0x80) {
            text.push_back(static_cast<char>(byte));
        } else {
            text.push_back(static_cast<char>(0xC0 | (byte >> 6)));
            text.push_back(static_cast<char>(0x80 | (byte & 0x3F)));
        }
    }
    return text;
}

/// @p value with every byte string in it, an object whose one member is `hex`, written as the
/// machine's wire writes one (`wireText`).
inline nlohmann::json bytesAsWire(const nlohmann::json &value) {
    if (value.is_object() && value.size() == 1 && value.contains("hex")) {
        const auto &digits = value.at("hex");
        if (!digits.is_string()) {
            throw std::invalid_argument("a byte string's hex is a text of hexadecimal digits");
        }
        return nlohmann::json(wireText(digits.get<std::string>()));
    }
    if (value.is_object()) {
        nlohmann::json members = nlohmann::json::object();
        for (const auto &[key, member] : value.items()) {
            members[key] = bytesAsWire(member);
        }
        return members;
    }
    if (value.is_array()) {
        nlohmann::json items = nlohmann::json::array();
        for (const auto &item : value) {
            items.push_back(bytesAsWire(item));
        }
        return items;
    }
    return value;
}

/// @p scenario as a replay reads it: every byte string it states outside its `deployment`
/// written as the machine's wire writes one.
inline nlohmann::json asReplayed(const nlohmann::json &scenario) {
    if (!scenario.is_object()) {
        return bytesAsWire(scenario);
    }
    nlohmann::json read = nlohmann::json::object();
    for (const auto &[key, member] : scenario.items()) {
        read[key] = key == "deployment" ? member : bytesAsWire(member);
    }
    return read;
}

/// The microseconds @p step moves its machine's clock on by, or nothing for a step that moves no
/// time: its `advance_us`, or its `advance_ms` a thousand to one, held at the largest count
/// (docs/adr/0134). A step states its wait once, so one that states both members is refused.
inline std::optional<std::uint64_t> stepWaitUs(const nlohmann::json &step) {
    const bool inMs = step.contains("advance_ms");
    const bool inUs = step.contains("advance_us");
    if (inMs && inUs) {
        throw std::invalid_argument("the step states its wait twice, as `advance_ms` and as `advance_us`");
    }
    if (inUs) {
        return step.at("advance_us").get<std::uint64_t>();
    }
    if (inMs) {
        const auto ms = step.at("advance_ms").get<std::uint64_t>();
        const std::uint64_t most = std::numeric_limits<std::uint64_t>::max();
        return ms > most / 1000 ? most : ms * 1000;
    }
    return std::nullopt;
}

}  // namespace SCE::Tests::Scenario
