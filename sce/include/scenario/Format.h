// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The replay scenario as C++ reads it (docs/SCE_ACCEPTED_SUBSET.md §2.18, "A replay scenario";
// docs/adr/0254). The one definition of the format is sce-build/crates/emit/src/scenario_replay.rs,
// which `sce-codegen scenarios` checks a file against: this is its second reader, and
// sce-build/tests/the_cpp_scenario_reader_is_held_to_the_format.rs with
// tests/integration/AScenarioFormatIsReadAsTheProductReadsItTest.cpp hold it to that one, the members
// and codes below being read from this file by the former.
//
// What is checked here is every rule that needs no machine document. A scenario is written for a
// machine whose names (events, states, variables) this reader does not know.
//
// A byte string is written `{"hex": "<digits>"}`, two hexadecimal digits a byte, either case, and a
// machine's wire writes one as the text of its bytes, each byte the character of that code point: a
// scenario is read into that spelling as it is read, every value but its `deployment`, which is the
// text of a configuration file and is handed to the machine's reader as it is.

#pragma once

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

namespace SCE::Scenario {

using json = nlohmann::json;

/// The members of a scenario.
inline constexpr const char *kTopMembers[] = {"machine", "about", "router", "inputs", "deployment", "open", "steps"};

/// The members of a step.
inline constexpr const char *kStepMembers[] = {"note",    "restore", "inputs",     "event",      "data",
                                               "dropped", "invoke",  "advance_ms", "advance_us", "expect"};

/// The members of a step's `expect`.
inline constexpr const char *kExpectMembers[] = {"state",    "configuration", "variables",   "ended",
                                                 "donedata", "host_calls",    "child_hosts", "sent"};

/// What a step that expects the machine ended may still state.
inline constexpr const char *kAfterEndMembers[] = {"ended", "donedata", "host_calls", "child_hosts", "sent"};

/// The members of one entry of `host_calls`.
inline constexpr const char *kHostCallMembers[] = {"action", "args"};

/// The members of one entry of `child_hosts`.
inline constexpr const char *kChildHostMembers[] = {"invoke", "start", "candidate", "host_calls"};

/// The members of one entry of `sent`.
inline constexpr const char *kSentMembers[] = {"target", "event", "data", "invoke", "start"};

/// Every code this reader raises: those of the product's list that need no machine document.
inline constexpr const char *kProblemCodes[] = {"not-an-object",  "unknown-member", "missing-member",
                                                "wrong-type",     "no-steps",       "time-in-two-units",
                                                "event-and-time", "needs-an-event", "dropped-child-event",
                                                "invoke-path",    "read-after-end", "donedata-without-end",
                                                "send-target",    "send-child",     "start-from-one",
                                                "candidate-stem", "child-twice",    "no-router",
                                                "bytes-hex"};

/// One thing wrong with a scenario: where it is (a JSON pointer into the scenario), which rule it
/// breaks and why, in words.
struct Problem {
    std::string path;
    std::string code;
    std::string detail;
};

/// The scenario `text` holds, refusing a text that is not JSON and an object that states a key
/// twice, as the product's reader does: a second statement would silently replace the first.
inline json parse(const std::string &text) {
    std::vector<std::set<std::string>> open;
    const json::parser_callback_t noTwice = [&open](int, json::parse_event_t event, json &parsed) {
        if (event == json::parse_event_t::object_start) {
            open.emplace_back();
        } else if (event == json::parse_event_t::object_end) {
            open.pop_back();
        } else if (event == json::parse_event_t::key) {
            const auto key = parsed.get<std::string>();
            if (!open.back().insert(key).second) {
                throw std::invalid_argument("the key '" + key + "' is stated twice in one object");
            }
        }
        return true;
    };
    return json::parse(text, noTwice);
}

/// Whether the digits of a byte string are two hexadecimal digits a byte, and the text the machine's
/// wire writes those bytes as.
inline std::optional<std::string> wireTextOf(const std::string &digits) {
    const auto digit = [](char c) -> int {
        if (c >= '0' && c <= '9') {
            return c - '0';
        }
        if (c >= 'a' && c <= 'f') {
            return c - 'a' + 10;
        }
        if (c >= 'A' && c <= 'F') {
            return c - 'A' + 10;
        }
        return -1;
    };
    if (digits.size() % 2 != 0) {
        return std::nullopt;
    }
    std::string text;
    for (std::size_t at = 0; at < digits.size(); at += 2) {
        const int high = digit(digits[at]);
        const int low = digit(digits[at + 1]);
        if (high < 0 || low < 0) {
            return std::nullopt;
        }
        const auto byte = static_cast<unsigned>(high * 16 + low);
        if (byte < 0x80) {
            text.push_back(static_cast<char>(byte));
        } else {
            text.push_back(static_cast<char>(0xC0 | (byte >> 6)));
            text.push_back(static_cast<char>(0x80 | (byte & 0x3F)));
        }
    }
    return text;
}

/// `wireTextOf`, refusing digits that are not two a byte.
inline std::string wireText(const std::string &digits) {
    std::optional<std::string> text = wireTextOf(digits);
    if (!text.has_value()) {
        throw std::invalid_argument("'" + digits + "' is not two hexadecimal digits a byte");
    }
    return *std::move(text);
}

/// Whether `value` is written as a byte string: an object whose one member is `hex`.
inline bool isWrittenAsBytes(const json &value) {
    return value.is_object() && value.size() == 1 && value.contains("hex");
}

/// `value` with every byte string in it written as the machine's wire writes one.
inline json bytesAsWire(const json &value) {
    if (isWrittenAsBytes(value)) {
        const auto &digits = value.at("hex");
        if (!digits.is_string()) {
            throw std::invalid_argument("a byte string's hex is a text of hexadecimal digits");
        }
        return json(wireText(digits.get<std::string>()));
    }
    if (value.is_object()) {
        json members = json::object();
        for (const auto &[key, member] : value.items()) {
            members[key] = bytesAsWire(member);
        }
        return members;
    }
    if (value.is_array()) {
        json items = json::array();
        for (const auto &item : value) {
            items.push_back(bytesAsWire(item));
        }
        return items;
    }
    return value;
}

/// `scenario` as a replay reads it: every byte string it states outside its `deployment` written as
/// the machine's wire writes one.
inline json asReplayed(const json &scenario) {
    if (!scenario.is_object()) {
        return bytesAsWire(scenario);
    }
    json read = json::object();
    for (const auto &[key, member] : scenario.items()) {
        read[key] = key == "deployment" ? member : bytesAsWire(member);
    }
    return read;
}

/// The microseconds `step` moves its machine's clock on by, or nothing for a step that moves no
/// time: its `advance_us`, or its `advance_ms` a thousand to one, held at the largest count
/// (docs/adr/0134). A step that states its wait twice is refused.
inline std::optional<std::uint64_t> stepWaitUs(const json &step) {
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

/// Whether `scenario` is of the standard host features (docs/SCE_HOST_FEATURES.md): a step gives the
/// host a directive, or expects what the host was asked or holds. The replay of a machine's own host
/// does not drive one.
inline bool isHostFeatures(const json &scenario) {
    if (!scenario.is_object() || !scenario.contains("steps") || !scenario.at("steps").is_array()) {
        return false;
    }
    for (const auto &step : scenario.at("steps")) {
        if (!step.is_object()) {
            continue;
        }
        if (step.contains("host")) {
            return true;
        }
        if (step.contains("expect")) {
            const auto &expect = step.at("expect");
            if (expect.is_object() && (expect.contains("host_invokes") || expect.contains("host_state"))) {
                return true;
            }
        }
    }
    return false;
}

namespace detail {

inline std::string pointerToken(const std::string &key) {
    std::string token;
    for (const char c : key) {
        if (c == '~') {
            token += "~0";
        } else if (c == '/') {
            token += "~1";
        } else {
            token += c;
        }
    }
    return token;
}

/// The rules of a scenario of a machine, one walk gathering every problem.
class Check {
public:
    std::vector<Problem> found;

    void scenario(const json &top) {
        if (!object(top, "", "a scenario")) {
            return;
        }
        unknown(top, kTopMembers, "", "the scenario");
        const auto machine = top.find("machine");
        if (machine == top.end()) {
            push("", "missing-member", "`machine` names the fixture, or the standard statechart, the scenario drives");
        } else if (!nonEmptyText(*machine)) {
            push("/machine", "wrong-type", "`machine` is the name of a machine");
        }
        typed(top, "about", "", "text", [](const json &v) { return v.is_string(); });
        typed(top, "router", "", "`true` or `false`", [](const json &v) { return v.is_boolean(); });
        inputValues(top, "");
        if (top.contains("inputs")) {
            hexSpellings(top.at("inputs"), "/inputs");
        }
        typed(top, "deployment", "", "an object of each value the machine's deployment supplies",
              [](const json &v) { return v.is_object(); });
        typed(top, "open", "", "an object of each value the machine is opened with",
              [](const json &v) { return v.is_object(); });
        const bool routed = !(top.contains("router") && top.at("router").is_boolean() && !top.at("router").get<bool>());
        const auto steps = top.find("steps");
        if (steps == top.end()) {
            push("", "missing-member", "`steps` is the list of steps");
        } else if (!steps->is_array()) {
            push("/steps", "wrong-type", "`steps` is an array");
        } else if (steps->empty()) {
            push("/steps", "no-steps", "a scenario with no steps judges nothing");
        } else {
            std::size_t n = 0;
            for (const auto &step : *steps) {
                const std::string path = "/steps/" + std::to_string(n++);
                stepProblems(step, path);
                if (!routed) {
                    withoutRouter(step, path);
                }
            }
        }
    }

private:
    void push(const std::string &path, const char *code, std::string detail) {
        found.push_back(Problem{path, code, std::move(detail)});
    }

    static bool nonEmptyText(const json &value) {
        return value.is_string() && !value.get<std::string>().empty();
    }

    bool object(const json &value, const std::string &path, const char *what) {
        if (!value.is_object()) {
            push(path, "not-an-object", std::string(what) + " is a JSON object");
            return false;
        }
        return true;
    }

    template <std::size_t N> static bool listed(const char *const (&allowed)[N], const std::string &key) {
        for (const char *member : allowed) {
            if (key == member) {
                return true;
            }
        }
        return false;
    }

    template <std::size_t N>
    void unknown(const json &members, const char *const (&allowed)[N], const std::string &path, const char *what) {
        for (const auto &[key, member] : members.items()) {
            if (!listed(allowed, key)) {
                push(path + "/" + pointerToken(key), "unknown-member",
                     std::string(what) + " carries `" + key + "`, which no driver replays");
            }
        }
    }

    template <typename Holds>
    void typed(const json &holder, const char *key, const std::string &path, const char *kind, Holds holds) {
        if (holder.contains(key) && !holds(holder.at(key))) {
            push(path + "/" + pointerToken(key), "wrong-type", std::string("`") + key + "` is " + kind);
        }
    }

    void inputValues(const json &holder, const std::string &path) {
        typed(holder, "inputs", path, "an object of each input's value by the input's name", [](const json &inputs) {
            if (!inputs.is_object()) {
                return false;
            }
            for (const auto &value : inputs) {
                if (!value.is_number_integer() && !value.is_boolean() && !value.is_string()) {
                    return false;
                }
            }
            return true;
        });
    }

    void hexSpellings(const json &value, const std::string &path) {
        if (isWrittenAsBytes(value)) {
            const auto &digits = value.at("hex");
            if (!digits.is_string() || !wireTextOf(digits.get<std::string>()).has_value()) {
                push(path + "/hex", "bytes-hex", "a byte string is an even number of hexadecimal digits");
            }
            return;
        }
        if (value.is_object()) {
            for (const auto &[key, member] : value.items()) {
                hexSpellings(member, path + "/" + pointerToken(key));
            }
        } else if (value.is_array()) {
            std::size_t n = 0;
            for (const auto &item : value) {
                hexSpellings(item, path + "/" + std::to_string(n++));
            }
        }
    }

    void withoutRouter(const json &step, const std::string &path) {
        if (!step.is_object()) {
            return;
        }
        if (step.contains("invoke")) {
            push(path + "/invoke", "no-router", "a scenario with no router gives no child one");
        }
        if (step.contains("expect") && step.at("expect").is_object() && step.at("expect").contains("sent")) {
            push(path + "/expect/sent", "no-router", "a scenario with no router records no send");
        }
    }

    void stepProblems(const json &step, const std::string &path) {
        if (!object(step, path, "a step")) {
            return;
        }
        unknown(step, kStepMembers, path, "the step");
        typed(step, "note", path, "text", [](const json &v) { return v.is_string(); });
        inputValues(step, path);
        for (const char *key : {"data", "expect", "inputs"}) {
            if (step.contains(key)) {
                hexSpellings(step.at(key), path + "/" + key);
            }
        }
        typed(step, "restore", path, "`true`, or left out",
              [](const json &v) { return v.is_boolean() && v.get<bool>(); });
        typed(step, "event", path, "an event name", [](const json &v) { return nonEmptyText(v); });
        typed(step, "dropped", path, "true or false", [](const json &v) { return v.is_boolean(); });
        typed(step, "advance_ms", path, "a whole number of milliseconds",
              [](const json &v) { return v.is_number_unsigned(); });
        typed(step, "advance_us", path, "a whole number of microseconds",
              [](const json &v) { return v.is_number_unsigned(); });
        const bool inMs = step.contains("advance_ms");
        const bool inUs = step.contains("advance_us");
        if (inMs && inUs) {
            push(path, "time-in-two-units", "a step states its wait once, as `advance_ms` or as `advance_us`");
        }
        const bool sends = step.contains("event");
        if (sends && (inMs || inUs)) {
            push(path, "event-and-time", "a step sends an event or moves time, not both");
        }
        for (const char *key : {"data", "dropped", "invoke"}) {
            if (step.contains(key) && !sends) {
                push(path + "/" + key, "needs-an-event",
                     std::string("`") + key + "` belongs to a step that sends an event");
            }
        }
        if (step.contains("invoke")) {
            invokePath(step.at("invoke"), path + "/invoke");
            if (step.contains("dropped")) {
                push(path + "/dropped", "dropped-child-event",
                     "`dropped` belongs to an event the machine itself is sent");
            }
        }
        if (step.contains("expect")) {
            expectProblems(step.at("expect"), path + "/expect");
        } else {
            push(path, "missing-member", "a step states what it expects in `expect`");
        }
    }

    void expectProblems(const json &expect, const std::string &path) {
        if (!object(expect, path, "`expect`")) {
            return;
        }
        unknown(expect, kExpectMembers, path, "`expect`");
        typed(expect, "state", path, "a state id", [](const json &v) { return v.is_string(); });
        typed(expect, "configuration", path, "an array of state ids", [](const json &v) {
            if (!v.is_array()) {
                return false;
            }
            for (const auto &id : v) {
                if (!id.is_string()) {
                    return false;
                }
            }
            return true;
        });
        typed(expect, "variables", path, "an object of variable values", [](const json &v) { return v.is_object(); });
        typed(expect, "ended", path, "true or false", [](const json &v) { return v.is_boolean(); });
        if (expect.contains("ended") && expect.at("ended").is_boolean() && expect.at("ended").get<bool>()) {
            for (const auto &[key, member] : expect.items()) {
                if (!listed(kAfterEndMembers, key) && listed(kExpectMembers, key)) {
                    push(path + "/" + pointerToken(key), "read-after-end",
                         "a machine that ended has no `" + key + "` to read");
                }
            }
        } else if (expect.contains("donedata")) {
            push(path + "/donedata", "donedata-without-end", "`donedata` belongs to a step that expects `ended`");
        }
        if (expect.contains("host_calls")) {
            hostCallProblems(expect.at("host_calls"), path + "/host_calls");
        }
        if (expect.contains("child_hosts")) {
            childHostProblems(expect.at("child_hosts"), path + "/child_hosts");
        }
        if (expect.contains("sent")) {
            sentProblems(expect.at("sent"), path + "/sent");
        }
    }

    void sentProblems(const json &sends, const std::string &path) {
        if (!sends.is_array()) {
            push(path, "wrong-type", "`sent` is an array");
            return;
        }
        std::size_t n = 0;
        for (const auto &send : sends) {
            const std::string at = path + "/" + std::to_string(n++);
            if (!object(send, at, "a send")) {
                continue;
            }
            unknown(send, kSentMembers, at, "a send");
            if (!send.contains("target")) {
                push(at, "missing-member", "a send names its `target`");
            } else {
                const std::string target =
                    send.at("target").is_string() ? send.at("target").get<std::string>() : std::string();
                if (target.size() < 2 || target[0] != '#' || target[1] == '_') {
                    push(at + "/target", "send-target", "a send's `target` is a peer as the document writes it");
                }
            }
            if (!send.contains("event")) {
                push(at, "missing-member", "a send names its `event`");
            } else if (!send.at("event").is_string()) {
                push(at + "/event", "wrong-type", "`event` is an event name");
            }
            const bool told = send.contains("invoke");
            const bool counted = send.contains("start");
            if (told && counted) {
                invokePath(send.at("invoke"), at + "/invoke");
                if (!countsFromOne(send.at("start"))) {
                    push(at + "/start", "start-from-one", "a send's `start` counts the starts of its invoke from 1");
                }
            } else if (told || counted) {
                push(at, "send-child", "a child's send states both its `invoke` and its `start`");
            }
        }
    }

    static bool countsFromOne(const json &value) {
        return value.is_number_unsigned() && value.get<std::uint64_t>() >= 1;
    }

    void invokePath(const json &value, const std::string &at) {
        if (!value.is_string()) {
            push(at, "invoke-path", "an `invoke` is a path of invoke ids");
            return;
        }
        const auto text = value.get<std::string>();
        if (text.empty() || text.front() == '/' || text.back() == '/' || text.find("//") != std::string::npos) {
            push(at, "invoke-path", "an `invoke` is invoke ids joined by `/`, none of them empty");
        }
    }

    void hostCallProblems(const json &calls, const std::string &path) {
        if (!calls.is_array()) {
            push(path, "wrong-type", "`host_calls` is an array");
            return;
        }
        std::size_t n = 0;
        for (const auto &call : calls) {
            const std::string at = path + "/" + std::to_string(n++);
            if (!object(call, at, "a host call")) {
                continue;
            }
            unknown(call, kHostCallMembers, at, "a host call");
            if (!call.contains("action") || !call.at("action").is_string()) {
                push(at, "missing-member", "a host call names its `action`");
            }
            if (!call.contains("args") || !call.at("args").is_array()) {
                push(at, "missing-member", "a host call carries its `args` as an array");
            }
        }
    }

    void childHostProblems(const json &children, const std::string &path) {
        if (!children.is_array()) {
            push(path, "wrong-type", "`child_hosts` is an array");
            return;
        }
        std::set<std::pair<std::string, std::uint64_t>> seen;
        std::size_t n = 0;
        for (const auto &child : children) {
            const std::string at = path + "/" + std::to_string(n++);
            if (!object(child, at, "a child host")) {
                continue;
            }
            unknown(child, kChildHostMembers, at, "a child host");
            const bool named = child.contains("invoke") && child.at("invoke").is_string();
            if (!named) {
                push(at, "missing-member", "a child host names the `invoke` that started its child");
            }
            const bool counted = child.contains("start") && countsFromOne(child.at("start"));
            if (!counted) {
                push(at, "start-from-one", "a child host counts the `start` of its invoke from 1");
            }
            if (child.contains("candidate") && !nonEmptyText(child.at("candidate"))) {
                push(at + "/candidate", "candidate-stem", "a child host's `candidate` is the stem of a document");
            }
            if (child.contains("host_calls")) {
                hostCallProblems(child.at("host_calls"), at + "/host_calls");
            } else {
                push(at, "missing-member", "a child host states the `host_calls` of its child");
            }
            if (named && counted &&
                !seen.emplace(child.at("invoke").get<std::string>(), child.at("start").get<std::uint64_t>()).second) {
                push(at, "child-twice", "`child_hosts` states one child twice");
            }
        }
    }
};

}  // namespace detail

/// Every reason `scenario`, a scenario of a machine (`isHostFeatures` says it is none of the other
/// dialect), is not one every driver replays the same way; empty when it is.
inline std::vector<Problem> problems(const json &scenario) {
    detail::Check check;
    check.scenario(scenario);
    return std::move(check.found);
}

}  // namespace SCE::Scenario
