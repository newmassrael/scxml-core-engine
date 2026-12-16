// SCE-MAP: procedure_diamond:2 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="procedure")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// Event-driven state machine driven by SCE::Forge::run_procedure().
// Supports <onentry>/<send>, event-driven <transition>, <assign>, <donedata>.
// Pure decision trees (no events/sends) execute via Event::NONE transitions.

#ifndef SCE_FORGE_PROCEDURE_DIAMOND_L2_H
#define SCE_FORGE_PROCEDURE_DIAMOND_L2_H

#include <cstdint>
#include <cstddef>
#include <map>
#include <optional>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

#include "sce/forge/ProcedureServiceTypes.h"
#include "sce/forge/ProcedureStateMachine.h"

namespace SCE::Generated::ProcedureDiamond {

// ── State and Event enums ────────────────────────────────────────

enum class State : uint8_t {
    Classify = 0,
    HighPath = 1,
    MidPath = 2,
    LowPath = 3,
    Accept = 4,
    Reject = 5
};

enum class Event : uint8_t {
    NONE = 0,
    ErrorExecution = 1,
    Fail = 2,
    Ok = 3
};

// ── State machine class ──────────────────────────────────────────

class ProcedureDiamond {
public:
    using State = ::SCE::Generated::ProcedureDiamond::State;
    using Event = ::SCE::Generated::ProcedureDiamond::Event;

    ProcedureDiamond() = default;

    // ── Public setters ───────────────────────────────────────────

    /// Set the service handler for <send sce:service> actions.
    void setServiceHandler(SCE::Forge::ProcedureServiceHandler handler) {
        serviceHandler_ = std::move(handler);
    }

    /// Set input parameters before calling runToCompletion().
    void setSensorValue(uint16_t value) {
        v_sensor_value = value;
    }
    void setMode(const std::string& value) {
        v_mode = value;
    }

    /// Run the procedure to completion (blocking). Delegates to the
    /// shared event loop in backends/cpp/forge-runtime, which mirrors the
    /// return-event shape used by Rust / Python / Kotlin / Go.
    SCE::Forge::ProcedureRunResult runToCompletion() {
        return SCE::Forge::run_procedure(*this);
    }

    // ── Static policy metadata ───────────────────────────────────

    [[nodiscard]] static constexpr State initialState() noexcept {
        return State::Classify;
    }

    [[nodiscard]] static constexpr Event noneEvent() noexcept {
        return Event::NONE;
    }

    [[nodiscard]] static constexpr bool isFinalState(State state) noexcept {
        switch (state) {
            case State::Accept: return true;
            case State::Reject: return true;
            default: return false;
        }
    }

    [[nodiscard]] static constexpr const char* finalStateName(State state) noexcept {
        switch (state) {
            case State::Accept: return "accept";
            case State::Reject: return "reject";
            default: return "";
        }
    }

    // ── Entry actions (service sends + done data) ────────────────
    //
    // Returns the event raised by this state's <send sce:service> (if
    // any) along with its response data string, matching the shape of
    // the Rust / Python / Kotlin / Go runtimes. A state without a send
    // returns (Event::NONE, "") so that the loop falls through to
    // eventless transitions.

    std::pair<Event, std::string> executeEntryActions([[maybe_unused]] State state) {
        return { Event::NONE, std::string() };
    }

    // ── Transition processing ────────────────────────────────────
    //
    // Returns the next state, transition index, and whether the
    // transition has <assign> actions, or std::nullopt if no
    // transition fires. The caller applies assigns via
    // executeTransitionActions(source, trIndex).

    [[nodiscard]] std::optional<std::tuple<State, std::size_t, bool>>
    processTransition(State state, Event event) const {
        switch (state) {
            case State::Classify:
                // Eventless transition (guard: static_cast<std::uint32_t>(v_sensor_value) > 1000U)
                if (event == Event::NONE) {
                    if (static_cast<std::uint32_t>(v_sensor_value) > 1000U) {
                        return std::make_tuple(State::HighPath, std::size_t{ 0 }, false);
                    }
                }
                // Eventless transition (guard: static_cast<std::uint32_t>(v_sensor_value) > 500U)
                if (event == Event::NONE) {
                    if (static_cast<std::uint32_t>(v_sensor_value) > 500U) {
                        return std::make_tuple(State::MidPath, std::size_t{ 1 }, false);
                    }
                }
                // Eventless transition
                if (event == Event::NONE) {
                    return std::make_tuple(State::LowPath, std::size_t{ 2 }, false);
                }
                return std::nullopt;
            case State::HighPath:
                // Eventless transition (guard: v_mode == "strict")
                if (event == Event::NONE) {
                    if (v_mode == "strict") {
                        return std::make_tuple(State::Reject, std::size_t{ 0 }, false);
                    }
                }
                // Eventless transition
                if (event == Event::NONE) {
                    return std::make_tuple(State::Accept, std::size_t{ 1 }, false);
                }
                return std::nullopt;
            case State::MidPath:
                // Eventless transition
                if (event == Event::NONE) {
                    return std::make_tuple(State::Accept, std::size_t{ 0 }, false);
                }
                return std::nullopt;
            case State::LowPath:
                // Eventless transition
                if (event == Event::NONE) {
                    return std::make_tuple(State::Accept, std::size_t{ 0 }, false);
                }
                return std::nullopt;
            default:
                return std::nullopt;
        }
    }

    // ── Transition actions (<assign> in transitions) ─────────────
    //
    // Returns std::nullopt for normal flow; std::optional<Event> with a
    // value when an assign-time bytes-cap check fails and raises an
    // internal event. The shared
    // run_procedure() loop re-processes the source state with that event
    // so a fixture's `<transition event="error.execution">` can pick it up.

    [[nodiscard]] std::optional<Event> executeTransitionActions([[maybe_unused]] State source, [[maybe_unused]] std::size_t trIndex) {
        return std::nullopt;
    }

    // ── Engine-visible datamodel slots (called by run_procedure) ──

    void sceSetPendingEventData(std::string data) {
        pendingEventData_ = std::move(data);
    }

    [[nodiscard]] const std::map<std::string, std::string>& doneData() const {
        return doneData_;
    }

private:
    // ── Datamodel members ────────────────────────────────────────
    uint16_t v_sensor_value{};
    std::string v_mode{};

    // ── Service handler (for <send sce:service>) ─────────────────
    SCE::Forge::ProcedureServiceHandler serviceHandler_;

    // ── Done data storage ────────────────────────────────────────
    std::map<std::string, std::string> doneData_;

    // ── W3C SCXML 5.10: _event.data binding ──────────────────────
    std::string pendingEventData_;
};

// ── Convenience wrapper function ─────────────────────────────────

inline SCE::Forge::ProcedureRunResult execute(
    SCE::Forge::ProcedureServiceHandler handler,
    uint16_t v_sensor_value,
    const std::string& v_mode) {
    ProcedureDiamond sm;
    sm.setServiceHandler(std::move(handler));
    sm.setSensorValue(v_sensor_value);
    sm.setMode(v_mode);
    return sm.runToCompletion();
}

}  // namespace SCE::Generated::ProcedureDiamond

#endif  // SCE_FORGE_PROCEDURE_DIAMOND_L2_H
