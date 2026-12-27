// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Components written by hand for the tests of the test profile's runtime
// (docs/SCE_TEST_PROFILE.md §12.2), apart from any generated machine: each one
// reads its snapshot and calls its context as a generated machine does (§12.3);
// the configurations they run in; and the system under test as a trace of
// messages of no field.

#pragma once

#include <cstddef>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "saved/SavedJson.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"
#include "test/TestCaseRun.h"
#include "test/Trace.h"

namespace ScriptedComponents {

constexpr SCE::Test::Duration SECOND = 1000000;

/// A component written by hand: what it does when it starts, and what it does
/// on each snapshot. Either may end it, as entering a top-level final does.
class Scripted : public SCE::Test::ComponentMachine {
public:
    using Step = std::function<void(SCE::Test::ComponentContext &, Scripted &)>;

    Scripted(Step onStart, Step onSnapshot) : onStart_(std::move(onStart)), onSnapshot_(std::move(onSnapshot)) {}

    void start(SCE::Test::ComponentContext &context) override {
        context_ = &context;
        onStart_(context, *this);
    }

    void deliverSnapshot() override {
        onSnapshot_(*context_, *this);
    }

    bool terminated() const override {
        return final_;
    }

    void end() {
        final_ = true;
    }

private:
    Step onStart_;
    Step onSnapshot_;
    SCE::Test::ComponentContext *context_ = nullptr;
    bool final_ = false;
};

/// The step that does nothing.
inline Scripted::Step idle() {
    return [](SCE::Test::ComponentContext &, Scripted &) {};
}

/// The machines of a test, by component type.
struct Machines {
    std::map<std::string, std::pair<Scripted::Step, Scripted::Step>> types;

    SCE::Test::MachineFactory factory() const {
        return [types = types](const std::string &type) -> std::unique_ptr<SCE::Test::ComponentMachine> {
            const auto &[onStart, onSnapshot] = types.at(type);
            return std::make_unique<Scripted>(onStart, onSnapshot);
        };
    }
};

/// A record that holds no field.
struct Empty {};

/// The canonical form of a message whose record holds no field.
inline SCE::Saved::JsonValue noFields(const Empty &) {
    return SCE::Saved::JsonValue(SCE::Saved::JsonObject{});
}

/// A message of the record `event` that holds no field: `{}` in the test log,
/// of the record type `empty`.
inline SCE::Test::Message message(const std::string &event) {
    return SCE::Test::Message{event, SCE::Test::messageValue(Empty{}, "empty", noFields)};
}

/// The system under test that plays a trace of messages of no field, on a
/// virtual clock, and records what was sent to it.
class TraceAdapter : public SCE::Test::SystemAdapter {
public:
    struct Input {
        SCE::Test::Instant at;
        std::string systemPort;
        std::string event;
    };

    explicit TraceAdapter(std::vector<Input> trace = {}) : trace_(std::move(trace)) {}

    SCE::Test::Clock start() override {
        return SCE::Test::Clock::virtualTime();
    }

    void send(const std::string &systemPort, const SCE::Test::Crossing &crossing, SCE::Test::Instant now) override {
        // Every message of these components is one of its value.
        sent.push_back({now, systemPort, std::get<SCE::Test::Message>(crossing).event});
    }

    std::optional<SCE::Test::Instant> nextInput(std::optional<SCE::Test::Instant>) override {
        if (next_ == trace_.size()) {
            return std::nullopt;
        }
        return trace_[next_].at;
    }

    std::vector<std::pair<std::string, SCE::Test::Crossing>> takeInputsDue(SCE::Test::Instant now) override {
        std::vector<std::pair<std::string, SCE::Test::Crossing>> due;
        while (next_ < trace_.size() && trace_[next_].at <= now) {
            due.emplace_back(trace_[next_].systemPort, message(trace_[next_].event));
            ++next_;
        }
        return due;
    }

    void close() override {}

    std::vector<Input> sent;

private:
    std::vector<Input> trace_;
    std::size_t next_ = 0;
};

/// The configuration whose MTC, of the type @p type, has no port and no timer.
inline SCE::Test::Configuration lone(const std::string &type) {
    SCE::Test::Configuration configuration;
    configuration.mtcType = type;
    return configuration;
}

/// The configuration whose MTC, of the type @p type, has the port `p` mapped to
/// the system port `sut`.
inline SCE::Test::Configuration mapped(const std::string &type) {
    SCE::Test::Configuration configuration = lone(type);
    configuration.portsOfType = {{type, {"p"}}};
    configuration.mappings = {{{"mtc", "p"}, "sut"}};
    return configuration;
}

/// An MTC and one PTC joined by one connection, the MTC's `p` to the PTC's `q`.
inline SCE::Test::Configuration mtcAndEcho() {
    SCE::Test::Configuration configuration;
    configuration.mtcType = "Tester";
    configuration.ptcTypes = {{"echo", "Echo"}};
    configuration.portsOfType = {{"Tester", {"p"}}, {"Echo", {"q"}}};
    configuration.timersOfType = {{"Tester", {"reply"}}};
    configuration.connections = {{{"mtc", "p"}, {"echo", "q"}}};
    return configuration;
}

/// The wait for a `pong` on `p` until the timer `reply` runs out: a receive branch
/// passes, a timeout branch fails, and either ends the component.
inline Scripted::Step repliesInTime() {
    return [](SCE::Test::ComponentContext &context, Scripted &self) {
        if (const SCE::Test::Message *head = context.snapshotOf("p"); head != nullptr && head->event == "pong") {
            context.receive("p");
            context.stopTimer("reply");
            context.setverdict(SCE::Test::Verdict::Pass, "");
            self.end();
        } else if (context.timedOut("reply")) {
            context.timeout("reply");
            context.setverdict(SCE::Test::Verdict::Fail, "no reply in time");
            self.end();
        }
    };
}

/// The machines of an MTC, `Asker`, that asks the system under test and waits a
/// second for its answer.
inline Machines asksTheSut() {
    Machines machines;
    machines.types["Asker"] = {[](SCE::Test::ComponentContext &context, Scripted &) {
                                   context.send("p", message("ping"));
                                   context.startTimer("reply", SECOND);
                               },
                               repliesInTime()};
    return machines;
}

/// The configuration of asksTheSut().
inline SCE::Test::Configuration askingTheSut() {
    SCE::Test::Configuration configuration = mapped("Asker");
    configuration.timersOfType = {{"Asker", {"reply"}}};
    return configuration;
}

/// A test case whose MTC, of type @p type, sets @p verdict as it starts and
/// ends there.
inline SCE::Test::TestCase endsWith(const std::string &name, const std::string &type, SCE::Test::Verdict verdict) {
    Machines machines;
    machines.types[type] = {[verdict](SCE::Test::ComponentContext &context, Scripted &self) {
                                context.setverdict(verdict, "");
                                self.end();
                            },
                            idle()};
    return SCE::Test::TestCase{name, lone(type), machines.factory(), {}, SCE::Test::noInputs};
}

/// The kinds of @p records, in their order.
inline std::vector<std::string> kinds(const std::vector<SCE::Test::TestLogRecord> &records) {
    std::vector<std::string> named;
    for (const SCE::Test::TestLogRecord &record : records) {
        named.emplace_back(SCE::Test::testLogKind(record.event));
    }
    return named;
}

}  // namespace ScriptedComponents
