// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The recorded input trace of a test case and its replay
// (docs/SCE_TTCN3_LANE.md §10; docs/SCE_TEST_PROFILE.md §3.2, §3.3, §12.4):
// the inputs of one run from the system under test, each at its logical instant,
// and the outputs a recorder saw the run send,
// `schemas/sce-test-trace.v1.schema.json`, and the system adapter that plays the
// inputs, TraceAdapter.
//
// A trace is one text of the JSON Canonicalization Scheme, so that it has one
// spelling and two traces are equal exactly when their bytes are:
// `{"inputs":[{"at","port","type","value"|"octets"}, ...],"outputs":[...],"schema","suite","test_case"}`.
// `at` is `NOW` in microseconds as the text of its digits, `port` a system port
// of the test case's configuration, and `type` the record type's name as a
// message record of the test log writes it (§12.5). A message holds its `value`,
// in the canonical form that record writes, or, of a codec type only, its
// `octets` as they were on the wire, upper-case hex, two digits each
// (docs/adr/0102, section 2.1). The inputs stand in order of `at`; the inputs of
// one instant in the order they are appended to their ports' queues (§3.2 step
// 2). `outputs`, which a recorder writes, are the messages the run sent to its
// system ports, in the order it sent them; a trace written by hand has none, and
// a player does not deliver them.
//
// The message of an input is read by its type: the reader of the test case's
// configuration (InputReader, generated as `input` in the configuration's unit)
// knows which records each system port takes and reads each value with the
// reader of its record (test/FromCanonical.h). A trace that does not fit is
// refused whole before the run starts, which then has no verdict: the test
// system failed (RuntimeFailure::TraceUnfit). The Rust sibling, which is the
// authoritative reader, is `sce_rust_runtime::test::trace`; the refusals here are
// its, word for word.

#ifndef SCE_CPP_TEST_TRACE_H
#define SCE_CPP_TEST_TRACE_H

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Canonical.h"
#include "test/Clock.h"
#include "test/Crossing.h"
#include "test/FromCanonical.h"
#include "test/Port.h"
#include "test/SystemAdapter.h"
#include "test/TraceRefusal.h"

namespace SCE::Test {

/// The name of the trace's shape, its `schema`.
inline constexpr const char *TEST_TRACE_SCHEMA = "sce-test-trace.v1";

/// The stability status of the trace's wire schema, pinned to the schema
/// file's own `x-sce-schema-status` by the test of this header.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both, and the Rust
/// runtime's `TEST_TRACE_SCHEMA_STATUS` with them.
inline constexpr const char *TEST_TRACE_SCHEMA_STATUS = "pre-release";

/// What a message of a trace holds: its value in the canonical form, or the octets
/// it was on the wire (docs/adr/0102, section 2.1).
struct TracePayload {
    /// The value, in the canonical form of the test log, or the octets, of a
    /// message of a codec type.
    std::variant<SCE::Saved::JsonValue, std::vector<std::uint8_t>> held;

    /// The octets; none where the message holds its value.
    const std::vector<std::uint8_t> *octets() const {
        return std::get_if<std::vector<std::uint8_t>>(&held);
    }

    /// The value of a message of @p typeName, which is no codec type; refused with
    /// TraceRefusal where the message holds octets.
    const SCE::Saved::JsonValue &valueOf(const std::string &typeName) const {
        const auto *value = std::get_if<SCE::Saved::JsonValue>(&held);
        if (value == nullptr) {
            throw TraceRefusal::octetsOfNoCodec(typeName);
        }
        return *value;
    }
};

/// The reader of the inputs of a test case's configuration: what crosses the
/// system adapter for an input of the record type @p typeName on the system port
/// @p systemPort that holds @p payload, a value read from the canonical form or
/// the octets of a codec type; TraceRefusal, naming why, where it is not one.
///
/// Generated as `input` in the unit of a test configuration, which names the
/// records each of its system ports takes.
using InputReader =
    std::function<Crossing(const std::string &systemPort, const std::string &typeName, const TracePayload &payload)>;

/// The reader of a configuration with no system port: it refuses every input,
/// naming its port.
[[noreturn]] inline Crossing noInputs(const std::string &systemPort, const std::string &typeName,
                                      const TracePayload &) {
    throw TraceRefusal::notAnInput(systemPort, typeName, {});
}

/// One message of a trace: an input, or an output a recorder saw sent.
struct TraceMessage {
    /// `NOW` when it is due, or was sent.
    Instant at = 0;
    /// The system port it arrives on, or was sent to.
    std::string port;
    /// The name of its record type, as the test log names it.
    std::string messageType;
    /// Its value, or the octets of a codec type.
    TracePayload payload;

    /// @p crossing on the system port @p systemPort at @p at, as a trace holds it:
    /// the octets of a codec type, and any other message's value in its canonical
    /// form.
    static TraceMessage crossed(Instant at, const std::string &systemPort, const Crossing &crossing) {
        if (const auto *encoded = std::get_if<EncodedMessage>(&crossing)) {
            return TraceMessage{at, systemPort, encoded->typeName, TracePayload{encoded->octets}};
        }
        const MessageValue &value = std::get<Message>(crossing).value;
        return TraceMessage{at, systemPort, value.typeName(), TracePayload{value.canonical()}};
    }

    /// The message as a trace writes it: `at`, `port`, `type`, and the `value` or
    /// the `octets` it holds.
    SCE::Saved::JsonValue toValue() const {
        SCE::Saved::JsonObject record;
        record.set("at", SCE::Saved::JsonValue(std::to_string(at)));
        record.set("port", SCE::Saved::JsonValue(port));
        record.set("type", SCE::Saved::JsonValue(messageType));
        if (const auto *octets = payload.octets()) {
            record.set("octets", Canonical::bytes(*octets));
        } else {
            record.set("value", payload.valueOf(messageType));
        }
        return SCE::Saved::JsonValue(std::move(record));
    }
};

namespace detail {

/// The containers a message's value stands in below the trace's root: the trace, its
/// `inputs` or `outputs`, and the message.
inline constexpr std::size_t MESSAGE_WITHIN = 3;

/// A member an object of a trace may hold.
struct TraceMember {
    const char *name;
    /// Whether every such object holds it.
    bool required = true;
};

/// The members of @p value, an object whose members are @p known and no other,
/// each in the order of @p known, null for one that is absent and need not be
/// there; refused, naming @p what, otherwise.
template <std::size_t N>
std::array<const SCE::Saved::JsonValue *, N> members(const SCE::Saved::JsonValue &value,
                                                     const std::array<TraceMember, N> &known, const std::string &what) {
    if (!value.isObject()) {
        throw TraceRefusal(what + " is not an object");
    }
    const SCE::Saved::JsonObject &object = value.asObject();
    for (const std::string &name : object.keys()) {
        if (std::none_of(known.begin(), known.end(),
                         [&name](const TraceMember &member) { return name == member.name; })) {
            throw TraceRefusal(what + " has no member '" + name + "'");
        }
    }
    std::array<const SCE::Saved::JsonValue *, N> found{};
    for (std::size_t at = 0; at < N; ++at) {
        found[at] = object.get(known[at].name);
        if (found[at] == nullptr && known[at].required) {
            throw TraceRefusal(what + " has no '" + known[at].name + "'");
        }
    }
    return found;
}

/// The text @p value, which is not empty, at @p what.
inline std::string nameOf(const SCE::Saved::JsonValue &value, const std::string &what) {
    if (!value.isString() || value.asString().empty()) {
        throw TraceRefusal(what + " is not a name");
    }
    return value.asString();
}

/// An instant: the text of the decimal digits of a count of microseconds from
/// the start of the test case, with no leading zero, within `NOW`'s range.
inline Instant instantOf(const SCE::Saved::JsonValue &value, const std::string &what) {
    const TraceRefusal refused(what + " is not an instant, the text of the digits of a count of microseconds");
    if (!value.isString()) {
        throw refused;
    }
    const std::string &digits = value.asString();
    const auto count = FromCanonical::decimal(digits);
    if (!count || count->negative) {
        throw refused;
    }
    const auto instant = FromCanonical::held<Instant>(*count);
    if (!instant) {
        throw TraceRefusal(what + " (" + digits + ") is past the microseconds the clock counts to");
    }
    return *instant;
}

/// The octets @p value spells: upper-case hex, two digits each, the empty text
/// for none (docs/SCE_TEST_PROFILE.md §12.5, the byte form).
inline std::vector<std::uint8_t> octetsOf(const SCE::Saved::JsonValue &value, const std::string &what) {
    std::optional<std::vector<std::uint8_t>> octets;
    if (value.isString()) {
        octets = FromCanonical::detail::upperHex(value.asString());
    }
    if (!octets) {
        throw TraceRefusal(what + " are not octets, upper-case hex of two digits each");
    }
    return std::move(*octets);
}

/// What the message @p what of a trace holds, of its members @p value and
/// @p octets, one of which it has.
inline TracePayload payloadOf(const SCE::Saved::JsonValue *value, const SCE::Saved::JsonValue *octets,
                              const std::string &what) {
    if (value != nullptr && octets != nullptr) {
        throw TraceRefusal(what + " holds both a 'value' and 'octets', and a message holds one of them");
    }
    if (octets != nullptr) {
        return TracePayload{octetsOf(*octets, "the octets of " + what)};
    }
    if (value == nullptr) {
        throw TraceRefusal(what + " holds neither a 'value' nor 'octets'");
    }
    return TracePayload{*value};
}

/// The messages of the array @p items, the trace's `<what>s`, each named
/// `<what> <index>`, in order of their instants.
inline std::vector<TraceMessage> messagesOf(const SCE::Saved::JsonValue &items, const std::string &what) {
    if (!items.isArray()) {
        throw TraceRefusal("the trace's " + what + "s are not an array");
    }
    const SCE::Saved::JsonArray &written = items.asArray();
    std::vector<TraceMessage> read;
    read.reserve(written.size());
    for (std::size_t index = 0; index < written.size(); ++index) {
        const std::string named = what + " " + std::to_string(index);
        const std::array<TraceMember, 5> known{{{"at"}, {"port"}, {"type"}, {"value", false}, {"octets", false}}};
        const auto [at, port, messageType, value, octets] = members(written[index], known, named);
        TraceMessage message;
        message.at = instantOf(*at, "the instant of " + named);
        if (!read.empty() && read.back().at > message.at) {
            throw TraceRefusal(named + ", at " + std::to_string(message.at) + ", comes after an " + what + " at " +
                               std::to_string(read.back().at) + ": the " + what + "s stand in order of their instants");
        }
        message.payload = payloadOf(value, octets, named);
        message.port = nameOf(*port, "the port of " + named);
        message.messageType = nameOf(*messageType, "the type of " + named);
        read.push_back(std::move(message));
    }
    return read;
}

/// @p messages as the trace writes them.
inline SCE::Saved::JsonValue messagesWritten(const std::vector<TraceMessage> &messages) {
    SCE::Saved::JsonArray written;
    written.reserve(messages.size());
    for (const TraceMessage &message : messages) {
        written.push_back(message.toValue());
    }
    return SCE::Saved::JsonValue(std::move(written));
}

}  // namespace detail

/// A recorded input trace of one test case of one suite.
struct Trace {
    /// The suite's name.
    std::string suite;
    /// The test case's name.
    std::string testCase;
    /// The inputs, in order of `at`, those of one instant in the order they
    /// are appended to their ports.
    std::vector<TraceMessage> inputs;
    /// The outputs a recorder saw the run send, in the order it sent them; none
    /// for a trace no recorder wrote.
    std::optional<std::vector<TraceMessage>> outputs;

    /// The trace @p text holds: the JSON Canonicalization Scheme of one trace,
    /// which a file may follow with one line feed, as a text file ends.
    ///
    /// Refused with TraceRefusal, naming why, where the text is not JSON, the
    /// shape is not `sce-test-trace.v1`, a message holds both a value and octets
    /// or neither, the inputs or the outputs are out of the order of their
    /// instants, or the text is not the trace's one canonical spelling. Whether
    /// each input fits the suite is the configuration's to read (TraceAdapter).
    static Trace parse(std::string_view text) {
        std::string_view body = text;
        if (!body.empty() && body.back() == '\n') {
            body.remove_suffix(1);
        }
        SCE::Saved::JsonValue value;
        try {
            value = SCE::Saved::parseJsonAround(body, detail::MESSAGE_WITHIN);
        } catch (const SCE::Saved::JsonError &refused) {
            throw TraceRefusal(std::string("the trace is ") + refused.what());
        }
        Trace trace = ofValue(value);
        const TraceRefusal notCanonical(
            "the trace is not written in its one canonical text, the JSON Canonicalization Scheme");
        std::string canonical;
        try {
            canonical = trace.canonicalText();
        } catch (const SCE::Saved::JsonError &) {
            throw notCanonical;
        }
        if (canonical != body) {
            throw notCanonical;
        }
        return trace;
    }

    /// The trace @p value is, however its text was spelled: what the request of a
    /// test manager holds (docs/adr/0247, D8). Refused as parse() refuses one, but
    /// for the spelling.
    static Trace ofValue(const SCE::Saved::JsonValue &value) {
        const std::array<detail::TraceMember, 5> known{
            {{"schema"}, {"suite"}, {"test_case"}, {"inputs"}, {"outputs", false}}};
        const auto [schema, suiteName, caseName, inputsRead, outputsRead] = detail::members(value, known, "the trace");
        if (!schema->isString() || schema->asString() != TEST_TRACE_SCHEMA) {
            throw TraceRefusal(std::string("the trace's schema is not ") + TEST_TRACE_SCHEMA);
        }
        Trace trace;
        trace.suite = detail::nameOf(*suiteName, "the trace's suite");
        trace.testCase = detail::nameOf(*caseName, "the trace's test case");
        trace.inputs = detail::messagesOf(*inputsRead, "input");
        if (outputsRead != nullptr) {
            trace.outputs = detail::messagesOf(*outputsRead, "output");
        }
        return trace;
    }

    /// The trace in its one canonical text, the JSON Canonicalization Scheme,
    /// with no line feed after it.
    ///
    /// Throws SCE::Saved::JsonError where a value holds a number past the
    /// range of a double, which no canonical value holds and parse() refuses.
    std::string canonicalText() const {
        SCE::Saved::JsonObject members;
        members.set("schema", SCE::Saved::JsonValue(TEST_TRACE_SCHEMA));
        members.set("suite", SCE::Saved::JsonValue(suite));
        members.set("test_case", SCE::Saved::JsonValue(testCase));
        members.set("inputs", detail::messagesWritten(inputs));
        if (outputs) {
            members.set("outputs", detail::messagesWritten(*outputs));
        }
        return SCE::Saved::writeCanonical(SCE::Saved::JsonValue(std::move(members)));
    }
};

/// What a component sent to a system port, as a TraceAdapter records it.
struct SystemOutput {
    /// `NOW` when it was sent.
    Instant at = 0;
    /// The system port it was sent to.
    std::string systemPort;
    /// The message, as it crossed the system adapter.
    Crossing crossing;
};

/// The record of what the components of a run sent to the system ports,
/// shared with the caller while the run holds the adapter.
using SystemOutputs = std::shared_ptr<std::vector<SystemOutput>>;

/**
 * @brief A system adapter that plays a trace (docs/SCE_TTCN3_LANE.md §10.5)
 *
 * At each instant it delivers the inputs due then, in the trace's order, to
 * their system ports (docs/SCE_TEST_PROFILE.md §3.2 step 2), and it records
 * what the components send to the system ports.
 *
 * Its clock is Clock::virtualTime(), so it waits nowhere: it announces the instant
 * of its next input (nextInput()), and when no branch can fire the run's clock
 * advances to the earlier of that instant and the next timer expiry or the guard
 * (§3.3, §12.4 step 4). So the run is the same whenever it is played. It takes
 * every message and fails in nothing.
 */
class TraceAdapter : public SystemAdapter {
public:
    /// The player of @p trace, each input read by @p read, the reader of the test
    /// case's configuration. Refused whole with TraceRefusal, naming the input,
    /// where one does not fit the configuration: its port is no system port of
    /// it, its type is not on the `in` list of that port's type, its value does
    /// not belong to its type (docs/SCE_TTCN3_LANE.md §10.2), or it holds octets
    /// and its type is no codec type (docs/adr/0102, section 2.1). The trace's
    /// outputs are not played.
    TraceAdapter(const Trace &trace, InputReader read) : sent_(std::make_shared<std::vector<SystemOutput>>()) {
        for (std::size_t index = 0; index < trace.inputs.size(); ++index) {
            const TraceMessage &input = trace.inputs[index];
            try {
                inputs_.emplace_back(input.at, input.port, read(input.port, input.messageType, input.payload));
            } catch (const TraceRefusal &refused) {
                throw TraceRefusal("input " + std::to_string(index) + ", at " + std::to_string(input.at) + ": " +
                                   refused.reason());
            }
        }
    }

    /// What the components send to the system ports, in the order they send
    /// it: a handle that outlives the run, which holds the adapter.
    SystemOutputs sent() const {
        return sent_;
    }

    Clock start() override {
        return Clock::virtualTime();
    }

    void send(const std::string &systemPort, const Crossing &crossing, Instant now) override {
        sent_->push_back(SystemOutput{now, systemPort, crossing});
    }

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        if (inputs_.empty()) {
            return std::nullopt;
        }
        return std::get<0>(inputs_.front());
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        std::vector<std::pair<std::string, Crossing>> due;
        while (!inputs_.empty() && std::get<0>(inputs_.front()) <= now) {
            due.emplace_back(std::move(std::get<1>(inputs_.front())), std::move(std::get<2>(inputs_.front())));
            inputs_.pop_front();
        }
        return due;
    }

    void close() override {}

private:
    std::deque<std::tuple<Instant, std::string, Crossing>> inputs_;
    SystemOutputs sent_;
};

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_TRACE_H
