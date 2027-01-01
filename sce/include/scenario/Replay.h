// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Replay of a scenario against a generated C++ machine (`datamodel="sce-static"`,
// docs/SCE_ACCEPTED_SUBSET.md §2.15; docs/adr/0254). The C++ half of the Rust replay in
// `backends/rust/scenarios/src/lib.rs`, and the same design.
//
// A scenario is data: a list of steps, each an event sent in or time moved on, and what the machine
// must hold after it runs to quiescence. What the machine holds is read from its saved state, the text
// every backend saves byte for byte (docs/adr/0045), so one scenario judges every backend by the same
// answer and a machine needs no reader of its own here. A caller therefore includes the machine's
// header and its saved unit (`<stem>_sm.h`, `<stem>_sm_saved.h`, docs/adr/0236, D3), and then this
// one:
//
//     #include "door_sm.h"
//     #include "door_sm_saved.h"
//     #include "scenario/Replay.h"
//
//     using Door = ::SCE::Generated::door::door;
//     const ::SCE::Scenario::Report report = ::SCE::Scenario::replay<Door>(scenarioText);
//     if (!report.passed()) { /* report.text() says each step that differs */ }
//
// A machine whose host takes part in its run (`<sce:action>`s, inputs, a deployment, children given
// hosts) is replayed with a host object of the caller's, which has `make()` and whichever of the
// members below the machine's scenarios state:
//
//     std::unique_ptr<Machine> make();   // called again by a step that restores
//     nlohmann::json hostCalls();        // what the host was asked since the last call
//     nlohmann::json childHosts();       // the child hosts asked for since the last call
//     bool setInput(const std::string &name, const nlohmann::json &value);
//                                        // false for an input the machine declares none of
//     std::string deploy(const nlohmann::json &deployment);
//                                        // reads it with the machine's own reader, before the first
//                                        // make(); the refusal, empty when it is accepted
//
// A step or a scenario that states what the host has no member for fails by name: one that judged
// nothing would pass.
//
// Nothing here needs a test framework or `<filesystem>`: the caller reads the file.

#pragma once

#include <cstddef>
#include <cstdint>
#include <exception>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "common/SceClock.h"
#include "core/StatePolicyConcepts.h"
#include "core/TracePort.h"
#include "saved/SavedState.h"
#include "scenario/ChildSessions.h"
#include "scenario/Format.h"
#include "static/StaticExecutionEngine.h"

namespace SCE::Scenario {

/// One thing a replay found wrong, and where: `the scenario`, or the step.
struct Failure {
    std::string at;
    std::string detail;
};

/// What a replay found. Empty when the machine held every step of the scenario.
struct Report {
    std::vector<Failure> failures;

    bool passed() const {
        return failures.empty();
    }

    /// One line a failure.
    std::string text() const {
        std::string all;
        for (const auto &failure : failures) {
            all += failure.at + ": " + failure.detail + "\n";
        }
        return all;
    }
};

/// What a replay is run with, beside its host.
struct Options {
    /// The id the machine's root session is given, which a saved state writes: the one the shared
    /// fixtures give it, so a saved text of one is the text on every backend.
    std::string rootSessionId = "fixture-root";
    /// The moment on the wall clock a `restore` step and every reading save the machine at
    /// (docs/adr/0045, section 8).
    std::int64_t savedAtMs = 1'700'000'000'000;
    /// The machine's trace port, set before it starts so the start is told too (docs/adr/0156, D17).
    /// Only a machine built with its port on has one (`SCE_TRACE_PORT=1`), and a traced run is one
    /// machine's, so no step of it restores.
    ::SCE::Core::TracePort port{};
};

/// The host of a machine that takes no part in its run.
template <typename Machine> struct MachineAlone {
    std::unique_ptr<Machine> make() {
        return std::make_unique<Machine>();
    }
};

/// How many rounds a host gives a machine that needs `tick` after an event before it reads the machine
/// back: two for each level of child session, and a round that finds nothing to do changes nothing.
inline constexpr int kSettleTicks = 5;

/// The rounds `machine` needs before it is read back. The generated policy says which call it needs:
/// `step` drains the queues and nothing else, and a machine with a delayed send or a child session is
/// driven by `tick`, which also runs those. The engine reports no point at which it has settled, so a
/// host runs rounds.
template <typename Machine> void settleRounds(Machine &machine) {
    if constexpr (::SCE::Core::NeedsEventSchedulerTrait<typename Machine::PolicyType>::value) {
        for (int round = 0; round < kSettleTicks; ++round) {
            machine.tick();
        }
    } else {
        machine.step();
    }
}

namespace detail {

template <typename H, typename = void> struct RecordsHostCalls : std::false_type {};

template <typename H>
struct RecordsHostCalls<H, std::void_t<decltype(std::declval<H &>().hostCalls())>> : std::true_type {};

template <typename H, typename = void> struct RecordsChildHosts : std::false_type {};

template <typename H>
struct RecordsChildHosts<H, std::void_t<decltype(std::declval<H &>().childHosts())>> : std::true_type {};

template <typename H, typename = void> struct TakesInputs : std::false_type {};

template <typename H>
struct TakesInputs<H, std::void_t<decltype(std::declval<H &>().setInput(
                          std::declval<const std::string &>(), std::declval<const json &>()))>> : std::true_type {};

template <typename H, typename = void> struct TakesDeployment : std::false_type {};

template <typename H>
struct TakesDeployment<H, std::void_t<decltype(std::declval<H &>().deploy(std::declval<const json &>()))>>
    : std::true_type {};

/// Whether a generated machine can be saved. A machine a saved state cannot hold whole is generated
/// without the save API, and such a machine has no replay: it is read through its save.
template <typename M, typename = void> struct CanBeSaved : std::false_type {};

template <typename M>
struct CanBeSaved<M, std::void_t<decltype(std::declval<M &>().saveAt(std::int64_t{0}))>> : std::true_type {};

/// Whether a saved value is the scenario's. A saved state writes a 64-bit integer as its decimal text
/// (a JSON number past 2^53 is not exact everywhere), so an expected integer matches that text of the
/// same integer; everything else must be equal as written.
inline bool holds(const json &saved, const json &expected) {
    if (saved.is_string() && expected.is_number_integer()) {
        return saved.get<std::string>() == expected.dump();
    }
    return saved == expected;
}

/// One generated machine as a scenario drives it, on a manual clock, with the host the caller gives it
/// and a recorder of what it sends its Mesh peers.
template <typename Machine, typename Hosts, typename Probe> class Session {
    static_assert(CanBeSaved<Machine>::value,
                  "a scenario reads its machine through the machine's saved state: include the machine's saved unit "
                  "(<stem>_sm_saved.h); a machine generated without the save API has no replay");

public:
    /// A machine that is not `routed` is of a host that attached no link (docs/adr/0046, section 4):
    /// it is given no send callback and no factory for its children's routers, so every send to a peer
    /// is refused where it is made.
    Session(Hosts &hosts, Options options, bool routed, Report &report)
        : hosts_(hosts), options_(std::move(options)), routed_(routed), report_(report) {}

    /// Build the machine, give its host `inputs`, which its first turn samples (docs/adr/0172, D2),
    /// and start it. False when it did not start.
    bool start(const json &inputs) {
        machine_ = hosts_.make();
        // The machine runs on a manual clock, so a delayed send waits exactly the time a step names
        // and not the time the replay happened to take.
        machine_->setClock(std::make_shared<::SCE::ManualClock>(0));
        machine_->bindSessionId(options_.rootSessionId);
        attachLinks();
        give(inputs, "the scenario");
        if (options_.port) {
            if constexpr (Machine::HAS_TRACE_PORT) {
                traced_ = true;
                machine_->setTracePort(std::move(options_.port));
            } else {
                fail("the scenario", "a trace port is set only on a machine built with SCE_TRACE_PORT=1");
            }
        }
        [[maybe_unused]] const typename Probe::MachineScope running{};
        if (machine_->initialize().has_value()) {
            fail("the scenario", "the machine refused to start");
            return false;
        }
        // A machine that starts a child session in its first state has that child running, and maybe
        // ended, before any event arrives; it is read as the events leave it, after the rounds that
        // take.
        if constexpr (::SCE::Core::NeedsEventSchedulerTrait<typename Machine::PolicyType>::value) {
            settleRounds(*machine_);
        }
        return true;
    }

    /// The host holds each value of `inputs` for the input of its name from the next turn on, written
    /// with no call into the machine, as a host writes its own row (docs/adr/0172, D4).
    void give(const json &inputs, const std::string &at) {
        if (inputs.empty()) {
            return;
        }
        if constexpr (TakesInputs<Hosts>::value) {
            for (const auto &[input, value] : inputs.items()) {
                if (!hosts_.setInput(input, value)) {
                    fail(at, "the machine declares no input '" + input + "'");
                }
            }
        } else {
            fail(at, "this machine's host is given no inputs, so no scenario can give one");
        }
    }

    /// Save the machine, discard it and restore it from the text, as a state that crossed a process
    /// boundary would be: the restored machine carries on where the saved one stood (docs/adr/0045,
    /// section 8). False when this replay cannot restore it.
    bool restore(const std::string &at) {
        // What a host recorded is the host's own, and a restored machine is built with a host that
        // records from nothing, so a machine read through its hosts is not restored.
        if (RecordsHostCalls<Hosts>::value || RecordsChildHosts<Hosts>::value || TakesInputs<Hosts>::value) {
            fail(at, "a machine whose hosts' records a step reads, or whose host a step gives inputs, is not "
                     "restored by this replay");
            return false;
        }
        if (traced_) {
            fail(at, "a traced run is one machine's, and a restore puts another in its place");
            return false;
        }
        const ::SCE::Saved::SavedState saved =
            ::SCE::Saved::SavedState::fromJson(machine_->saveAt(options_.savedAtMs).toJson());
        machine_ = hosts_.make();
        machine_->setClock(std::make_shared<::SCE::ManualClock>(0));
        machine_->restoreAt(saved, options_.savedAtMs);
        // The factory is asked for the resumed children's routers as it is registered: those are the
        // sessions that were running, not starts.
        children_.resuming([this] { attachLinks(); });
        return true;
    }

    /// The machine's time moves on by `us` microseconds, and what that made due runs.
    void advance(std::uint64_t us) {
        [[maybe_unused]] const typename Probe::MachineScope running{};
        machine_->advanceTimeUs(us);
    }

    /// An event goes in, and the macrostep it starts runs to the end. `data` is the event's payload as
    /// JSON text, from which the machine lifts the typed fields its schema names.
    void send(const std::string &name, const std::string &data) {
        [[maybe_unused]] const typename Probe::MachineScope running{};
        machine_->raiseExternal(name, data);
        settleRounds(*machine_);
    }

    /// A peer's event for the running child of `path`, handed to the router the child was given; the
    /// machine applies it when it next drives the child. False, and nothing run, when no child of
    /// `path` is running.
    bool sendToChild(const std::string &path, const std::string &name, const std::string &data) {
        if (!children_.deliver(path, name, data)) {
            return false;
        }
        [[maybe_unused]] const typename Probe::MachineScope running{};
        settleRounds(*machine_);
        return true;
    }

    /// What the machine must hold after the step at `at`.
    void expect(const json &expected, const std::string &at) {
        // Taken on every step, so that a step which states nothing does not hand them to the next.
        const json sent = std::exchange(*sent_, json::array());
        std::optional<json> asked;
        if constexpr (RecordsHostCalls<Hosts>::value) {
            asked = hosts_.hostCalls();
        }
        std::optional<json> children;
        if constexpr (RecordsChildHosts<Hosts>::value) {
            children = hosts_.childHosts();
        }
        if (expected.contains("host_calls")) {
            if (!asked.has_value()) {
                fail(at, "this machine's host records no calls, so no step can be held to them");
            } else {
                same(*asked, expected.at("host_calls"), "what the machine asked of its host", at);
            }
        }
        if (expected.contains("child_hosts")) {
            if (!children.has_value()) {
                fail(at, "this machine's children are given no hosts that record, so no step can be held to them");
            } else {
                same(*children, expected.at("child_hosts"),
                     "the child hosts the machine's host was asked for, and what their children asked of them", at);
            }
        }
        // Compared as values, in the order sent.
        if (expected.contains("sent")) {
            same(sent, expected.at("sent"), "what the machine sent its peers", at);
        }
        // A machine that ended in a top-level <final> has no saved state to read (the save refuses
        // one), so what a scenario can say of it is that it ended, and the data its <donedata> left.
        if (expected.value("ended", false)) {
            if (!machine_->isInFinalState()) {
                fail(at, "the machine has not ended in a top-level <final>");
            } else if (expected.contains("donedata")) {
                same(json::parse(machine_->donedataAtFinal()), expected.at("donedata"),
                     "the data the final's done event carries", at);
            }
            return;
        }
        const json saved = json::parse(machine_->saveAt(options_.savedAtMs).toJson());
        if (expected.contains("state")) {
            same(saved.at("current"), expected.at("state"), "the current state", at);
        }
        // A set: the order a machine lists its active states in is not part of the answer.
        if (expected.contains("configuration")) {
            const auto got = saved.at("configuration").template get<std::set<std::string>>();
            const auto want = expected.at("configuration").template get<std::set<std::string>>();
            if (got != want) {
                fail(at, "the active states are " + saved.at("configuration").dump() + ", not " +
                             expected.at("configuration").dump());
            }
        }
        if (expected.contains("variables")) {
            const json held = saved.value("variables", json::object());
            for (const auto &[name, want] : expected.at("variables").items()) {
                const json got = held.value(name, json());
                if (!holds(got, want)) {
                    fail(at, "variable '" + name + "' is " + got.dump() + ", not " + want.dump());
                }
            }
        }
    }

    /// Whether an event arriving under `name` reaches the machine at all, as the engine decides it:
    /// false is a name it drops.
    bool resolves(const std::string &name) const {
        return machine_->resolveEventByName(name).has_value();
    }

    void fail(const std::string &at, std::string detail) {
        report_.failures.push_back(Failure{at, std::move(detail)});
    }

private:
    void same(const json &got, const json &want, const char *what, const std::string &at) {
        if (got != want) {
            fail(at, std::string(what) + " is " + got.dump() + ", not " + want.dump());
        }
    }

    /// The callback a send to a Mesh peer is handed to, which writes the send down and accepts it (the
    /// peer is not there, and what a scenario holds a step to is that the machine asked for the send),
    /// and the factory of its children's routers, which write into the same list.
    void attachLinks() {
        if (!routed_) {
            return;
        }
        machine_->setMeshSendCallback([sent = sent_](const std::string &target, const std::string &event,
                                                     const std::string &data, const std::string &,
                                                     const std::string &) {
            [[maybe_unused]] const typename Probe::HostScope recording{};
            json entry = {{"target", target}, {"event", event}};
            if (!data.empty()) {
                entry["data"] = json::parse(data);
            }
            sent->push_back(std::move(entry));
            return true;
        });
        machine_->registerChildMeshRouters(children_.factory());
    }

    Hosts &hosts_;
    Options options_;
    bool routed_;
    bool traced_ = false;
    Report &report_;
    /// Shared with the callback the machine holds and with the children's routers.
    std::shared_ptr<json> sent_ = std::make_shared<json>(json::array());
    ChildRouters<Probe> children_{sent_};
    std::unique_ptr<Machine> machine_;
};

/// The values the machine's deployment supplies, handed to its host, or why the scenario cannot be
/// replayed with them.
template <typename Hosts> bool deploy(Hosts &hosts, const json &scenario, Report &report) {
    const bool given = scenario.contains("deployment");
    if constexpr (TakesDeployment<Hosts>::value) {
        if (!given) {
            report.failures.push_back(Failure{"the scenario",
                                              "the machine is built from the values its deployment supplies, and the "
                                              "scenario gives no `deployment`"});
            return false;
        }
        const std::string refusal = hosts.deploy(scenario.at("deployment"));
        if (!refusal.empty()) {
            report.failures.push_back(Failure{"the scenario", "the scenario's deployment is refused: " + refusal});
            return false;
        }
    } else if (given) {
        report.failures.push_back(Failure{"the scenario", "the scenario gives `deployment`, and its machine reads no "
                                                          "value a deployment supplies"});
        return false;
    }
    return true;
}

}  // namespace detail

/// Replay the scenario `text` holds against `Machine`, whose host is `hosts`, which must outlive the
/// call. A scenario this replay cannot judge whole is refused and nothing is run; a step the machine
/// does not hold is recorded and the replay goes on.
template <typename Machine, typename Hosts, typename Probe = NoProbe>
Report replay(const std::string &text, Hosts &hosts, Options options = {}, Probe probe = {}) {
    Report report;
    std::string at = "the scenario";
    try {
        const json written = parse(text);
        if (isHostFeatures(written)) {
            report.failures.push_back(
                Failure{at, "a scenario of the standard host features (docs/SCE_HOST_FEATURES.md) replays against "
                            "the reference host, which this replay does not drive"});
            return report;
        }
        for (const auto &problem : problems(written)) {
            report.failures.push_back(Failure{at, problem.path + " [" + problem.code + "]: " + problem.detail});
        }
        if (!report.passed()) {
            return report;
        }
        if (written.contains("open")) {
            report.failures.push_back(Failure{at, "the scenario opens its machine with values (`open`), and no C++ "
                                                  "machine declares one (docs/adr/0206, D7)"});
            return report;
        }
        const json scenario = asReplayed(written);
        if (!detail::deploy(hosts, scenario, report)) {
            return report;
        }
        detail::Session<Machine, Hosts, Probe> session(hosts, std::move(options), scenario.value("router", true),
                                                       report);
        if (!session.start(scenario.value("inputs", json::object()))) {
            return report;
        }
        probe.afterStep("start");
        std::size_t n = 0;
        for (const auto &step : scenario.at("steps")) {
            const std::string index = std::to_string(n++);
            at = "step " + index + " (" + step.value("note", std::string{}) + ")";
            // The machine is saved and restored before the step's event or time, so what the step then
            // expects is what the restored one does.
            if (step.value("restore", false) && !session.restore(at)) {
                return report;
            }
            // What the host holds from this step on, before the step's time and event, so the first
            // turn either opens samples it.
            if (step.contains("inputs")) {
                session.give(step.at("inputs"), at);
            }
            if (const auto wait = stepWaitUs(step)) {
                session.advance(*wait);
            }
            if (step.contains("event")) {
                const auto event = step.at("event").template get<std::string>();
                const std::string data = step.contains("data") ? step.at("data").dump() : "";
                if (step.contains("invoke")) {
                    // A peer's event for the running child of that invoke. The child's events are not
                    // the machine's, so the machine is not asked whether it matches.
                    const auto path = step.at("invoke").template get<std::string>();
                    if (!session.sendToChild(path, event, data)) {
                        session.fail(at, "no child of '" + path + "' is running to be sent '" + event + "'");
                    }
                } else {
                    const bool dropped = step.value("dropped", false);
                    if (session.resolves(event) == dropped) {
                        session.fail(at, std::string("the machine's events ") + (dropped ? "match" : "do not match") +
                                             " '" + event + "'");
                    }
                    session.send(event, data);
                }
            }
            probe.afterStep(index);
            session.expect(step.at("expect"), at);
        }
    } catch (const std::exception &error) {
        report.failures.push_back(Failure{at, error.what()});
    }
    return report;
}

/// `replay` of a machine that takes no host.
template <typename Machine> Report replay(const std::string &text) {
    MachineAlone<Machine> alone;
    return replay<Machine>(text, alone);
}

}  // namespace SCE::Scenario
