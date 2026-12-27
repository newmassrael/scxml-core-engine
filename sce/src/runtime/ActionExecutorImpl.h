// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "IActionExecutor.h"
#include "IEventRaiser.h"
#include "core/EventMetadata.h"
#include "core/HostProcessor.h"
#include "runtime/TypeRegistry.h"
#include "scripting/IScriptEngine.h"
#include <chrono>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace SCE {

// Forward declarations
class IEventDispatcher;
class IEventScheduler;
class IActionNode;
class INativeActionHost;

// Import EventMetadata from core namespace (Single Source of Truth)
using Core::EventMetadata;

/**
 * @brief Concrete implementation of IActionExecutor for script engine integration
 *
 * This implementation bridges the action execution interface with
 * a pluggable IScriptEngine, providing SCXML executable content
 * capabilities while supporting engine replacement (QuickJS, Lua, etc.).
 */
class ActionExecutorImpl : public IActionExecutor {
public:
    /**
     * @brief Construct executor with explicit script engine injection
     * @param sessionId Script session identifier
     * @param scriptEngine Script engine for expression evaluation and variable management
     * @param eventDispatcher Event dispatcher for delayed event sending (optional)
     */
    ActionExecutorImpl(const std::string &sessionId, IScriptEngine &scriptEngine,
                       std::shared_ptr<IEventDispatcher> eventDispatcher = nullptr);

    /**
     * @brief Destructor - unregister from JSEngine EventDispatcher registry
     */
    virtual ~ActionExecutorImpl();

    // High-level action execution methods (Command pattern)
    bool executeScriptAction(const ScriptAction &action) override;
    bool executeAssignAction(const AssignAction &action) override;
    bool executeLogAction(const LogAction &action) override;
    bool executeRaiseAction(const RaiseAction &action) override;
    bool executeIfAction(const IfAction &action) override;
    bool executeSendAction(const SendAction &action) override;
    bool executeCancelAction(const CancelAction &action) override;
    bool executeForeachAction(const ForeachAction &action) override;
    bool executeNativeAction(const NativeAction &action) override;

    // Low-level primitives
    bool executeScript(const std::string &script) override;
    bool assignVariable(const std::string &location, const std::string &expr) override;
    std::string evaluateExpression(const std::string &expression) override;
    bool evaluateCondition(const std::string &condition) override;
    void log(const std::string &level, const std::string &message) override;

    bool hasVariable(const std::string &location) override;
    std::string getSessionId() const override;

    /**
     * @brief Set event raiser for dependency injection
     * @param eventRaiser Event raiser implementation
     */
    void setEventRaiser(std::shared_ptr<IEventRaiser> eventRaiser) override;

    /**
     * @brief Set current event using EventMetadata structure
     * @param metadata Event metadata containing all event fields
     *
     * Consolidates all event properties into a single structure for better
     * maintainability and clarity. This is the only API for setting event data.
     */
    void setCurrentEvent(const EventMetadata &metadata);

    /**
     * @brief Which §scxml-B-2-8-1 rung the payload of the last bound event got.
     *
     * The ladder decides between a DOM, a value and a space-normalized string,
     * and that decision used to end at the script engine. It is kept here so
     * the Interpreter can report the same thing the generated engines do:
     * `PayloadReading::Undecodable` means the document is about to read fields
     * off a payload that no longer has any.
     *
     * `Absent` until an event with a payload has been bound.
     */
    PayloadReading lastPayloadReading() const {
        return lastPayloadReading_;
    }

    /**
     * @brief Get current event metadata (§scxml-5.10 _event protection during nested processing)
     * @return Current event metadata
     */
    EventMetadata getCurrentEvent() const;

    /**
     * @brief Clear current event data
     */
    void clearCurrentEvent();

    /**
     * @brief Check if session is ready for execution
     * @return true if session exists and is operational
     */
    bool isSessionReady() const;

    /**
     * @brief Set event dispatcher for delayed event handling
     * @param eventDispatcher Event dispatcher instance
     */
    void setEventDispatcher(std::shared_ptr<IEventDispatcher> eventDispatcher);

    /**
     * @brief Install the host the machine's `<sce:action>`s are performed by
     * @param host The host, or null to leave every native action unperformed
     */
    void setNativeActionHost(std::shared_ptr<INativeActionHost> host);

    /**
     * @brief Install the event processors of the machine's tree, which serve a
     *        `<send>` whose type the platform does not implement (docs/adr/0084, D4)
     * @param processors The tree's registry (`StateMachine::registerEventProcessor`)
     */
    void setHostEventProcessors(std::shared_ptr<const TreeEventProcessors> processors);

    /**
     * @brief Read whether the document takes a turn's sample (docs/adr/0172, D2 and D3)
     *
     * A document lowered from `sce-static` that declares an input or reads the
     * turn's instant writes, with the library its expressions call, the names of
     * its inputs as the global `$SceTurnInputs` (an empty list for one that reads
     * the instant alone; sce-build/crates/emit/src/forge/static_js.rs, `TURN_INPUTS`). Read
     * once, after the data model is initialised; a document that writes none takes
     * no sample, and no turn of it writes one.
     */
    void readTurnSampleDeclaration();

    /**
     * @brief A turn of the machine opened: read its clock once, and take its sample
     *        (docs/adr/0172, D2 and D3)
     *
     * Called by the call of the host that opens a turn, before anything of the
     * turn runs, and paired with `closeTurn`. The one that opens the turn reads
     * the clock delays are armed on, once: every `<send delay>` of the turn is
     * counted from that reading (`dueInTurn`), so time the host spends
     * between two statements of the turn reaches no deadline, and two sends of
     * one `<onentry>` come due in the order of their delays however the host is
     * scheduled. For a document that takes a sample it writes the global
     * `$SceTurn`, `{now_ms, inputs}`: that reading, and what the native action
     * host answers for each input the document declares, asked by name once
     * (`INativeActionHost::inputValue`), an input it answers none for left out.
     * Every read of the turn reads that sample, so an action the turn performs
     * does not change what the turn reads. A call made inside a running turn
     * finds the reading and the sample taken.
     *
     * @return Whether this call opened the turn
     */
    bool openTurn();

    /**
     * @brief The call that opened a turn (`openTurn`) has ended, and with it the
     *        turn's reading of the clock
     *
     * @return Whether this call closed the turn
     */
    bool closeTurn();

    /// The reading of the delay clock the turn running now opened at, in
    /// microseconds since that clock's origin; none between turns, or with no
    /// scheduler to read.
    std::optional<int64_t> turnReading() const {
        return turnNowUs_;
    }

    /**
     * @brief The turn's reading, when it was taken off `scheduler`; none between
     *        turns and for another scheduler, whose clock it is no reading of
     */
    std::optional<int64_t> turnReadingOn(const std::shared_ptr<IEventScheduler> &scheduler) const;

    /// What the delay clock reads now, in microseconds since its origin; none with
    /// no scheduler.
    std::optional<int64_t> clockReading() const;

private:
    IScriptEngine &scriptEngine_;
    /// §scxml-B-2-8-1: which rung the last bound payload got — see
    /// `lastPayloadReading()`. Written where the binding returns, so it cannot
    /// describe a different event than the one just delivered.
    PayloadReading lastPayloadReading_ = PayloadReading::Absent;
    std::string sessionId_;
    std::string currentEventName_;
    std::string currentEventData_;
    std::string currentEventType_;                    // §scxml-5.10.1: _event.type ("internal", "platform", "external")
    std::string currentSendId_;                       // §scxml-5.10.1: _event.sendid from send element
    std::string currentInvokeId_;                     // §scxml-5.10.1: _event.invokeid from invoked child process
    std::optional<Core::EventOrigin> currentOrigin_;  // _event.origin and _event.origintype, one pair
    std::string currentSender_;                       // the sending session's id, empty for none
    std::optional<ScriptValue> currentTypedData_;     // §scxml-5.10: Typed event data (engine-agnostic)
    std::shared_ptr<IEventDispatcher> eventDispatcher_;
    std::shared_ptr<IEventRaiser> eventRaiser_;
    std::shared_ptr<INativeActionHost> nativeActionHost_;
    std::shared_ptr<const TreeEventProcessors> hostEventProcessors_;
    /// docs/adr/0172, D2: the inputs of a document that takes a turn's sample,
    /// in the order it declares them; none for a document that takes none
    /// (`readTurnSampleDeclaration`).
    std::optional<std::vector<std::string>> turnInputs_;
    /// How many calls that open a turn are running (`openTurn`, `closeTurn`): the
    /// first takes the sample, and one inside it finds it taken.
    unsigned turnsOpen_ = 0;
    /// The reading of the delay clock the turn running now opened at, in
    /// microseconds since that clock's origin, and the scheduler it was read off;
    /// none between turns, or with no scheduler to read (`openTurn`).
    std::optional<int64_t> turnNowUs_;
    std::shared_ptr<IEventScheduler> turnClock_;

    /**
     * @brief The moment a `<send>` of the turn running now that waits `delay`
     *        comes due on `scheduler`'s clock: the turn's reading plus `delay`
     *        (docs/adr/0172, D3)
     *
     * None between turns, and for a scheduler other than the one the turn's
     * reading was taken off, which counts the delay from the moment it arms it.
     */
    std::optional<std::chrono::microseconds> dueInTurn(std::chrono::microseconds delay,
                                                       const std::shared_ptr<IEventScheduler> &scheduler) const;

    /**
     * @brief The scheduler a delay of this machine is armed on, and so the clock
     *        the delay is counted from: the dispatcher's, else the raiser's, or
     *        none
     */
    std::shared_ptr<IEventScheduler> delayScheduler() const;

    /**
     * @brief Perform a host-served `<send>`: now, or when its delay elapses
     *
     * @return false only when a delay could not be armed, which the caller
     *         reports as it reports a send that could not be dispatched
     */
    bool performHostServedSend(const HostSendRequest &request, std::chrono::microseconds delay);

    // Assignment context tracking to prevent _event updates during assign actions

    // Expression validation cache for performance
    mutable std::unordered_map<std::string, bool> expressionCache_;
    mutable std::mutex expressionCacheMutex_;

    /**
     * @brief Validate variable location syntax
     * @param location Variable location string
     * @return true if location is valid
     */
    bool isValidLocation(const std::string &location) const;

    /// What an `<assign>` hands over as its value.
    enum class AssignedValue {
        Expression,     ///< `expr`, evaluated as written
        InlineContent,  ///< the element's children, read as in-line content is read
    };

    /**
     * @brief The assignment `assignVariable` makes, for either kind of value
     *
     * The location is judged first; in-line children are read only once it
     * is accepted, through `DataModelInitHelper::inlineContentValueLiteral`.
     */
    bool assignVariable(const std::string &location, const ScriptSource &given, AssignedValue kind);

    /**
     * @brief Evaluate a `cond`, reporting whether it could be evaluated
     *
     * §scxml-5.9.1: a cond that cannot be evaluated as a boolean raises
     * error.execution and is treated as false. `std::nullopt` says it could
     * not — which an `<if>` needs, since the error then ends its block
     * (§scxml-4.9); a plain `false` cannot tell the two apart.
     */
    std::optional<bool> evaluateConditionReportingFailure(const std::string &condition);

    /**
     * @brief Whether a `<send>` target that names a session can reach it
     *
     * §scxml-C-1 + 6.4: `#_scxml_<sessionid>` names a session, found by
     * id among the sessions this processor runs — the bare prefix names the
     * sender's own — and `#_<invokeid>` names an invocation of the sending
     * session, which reaches nothing once it has not started or has ended.
     * `#_parent`, written or evaluated, names the session that invoked this
     * one, and reaches nothing in a session nothing invoked — as every
     * generated engine judges it. Every other target is some other layer's to
     * judge, and reads as reachable here.
     */
    bool isAddressedSessionReachable(const std::string &target) const;

    /**
     * @brief Transform SCXML variable names to valid JavaScript identifiers
     * @param name Original SCXML variable name (may be numeric like "1", "2")
     * @return JavaScript-compatible variable name (e.g., "1" -> "var1")
     */
    std::string transformVariableName(const std::string &name) const;

    /**
     * @brief Interpret a value as a literal following SCXML specification
     * @param value String value to interpret as literal
     * @return Processed literal value (e.g., unquoted strings)
     */
    std::string interpretAsLiteral(const std::string &value) const;

    /**
     * @brief Try to evaluate an expression using JavaScript engine
     * @param expression Expression string to evaluate
     * @param result Output parameter for the evaluation result
     * @return true if JavaScript evaluation succeeded, false if fallback needed
     */
    bool tryJavaScriptEvaluation(const std::string &expression, std::string &result) const;

    /**
     * @brief Handle JavaScript execution errors
     * @param operation Operation description for logging
     * @param errorMessage Error message from JSEngine
     */
    void handleJSError(const std::string &operation, const std::string &errorMessage) const;

    /**
     * @brief Ensure current event is set in JavaScript context
     * @return true if _event variable was set successfully
     */
    bool ensureCurrentEventSet();

    /**
     * @brief Generate unique sendid for SCXML send actions
     * @return Unique sendid string following SCXML specification
     */
    std::string generateUniqueSendId() const;

    /**
     * @brief Parse array expression into vector of string values
     * @param arrayExpr Array expression to parse (e.g., "[1,2,3]", "myArray", "data.items")
     * @return Vector of string values from the array
     */
    std::vector<std::string> parseArrayExpression(const std::string &arrayExpr);

    /**
     * @brief Set loop variable in JavaScript context for foreach iteration
     * @param varName Variable name to set
     * @param value Value to assign (as string)
     * @param iteration Current iteration number (for logging)
     * @return true if variable was set successfully
     */
    bool setLoopVariable(const std::string &varName, const std::string &value, size_t iteration);

    /**
     * @brief Execute all actions in a foreach iteration
     * @param actions Vector of actions to execute
     * @param iteration Current iteration number (for logging)
     * @return true if all actions executed successfully
     */
    bool executeIterationActions(const std::vector<std::shared_ptr<IActionNode>> &actions, size_t iteration);
};

}  // namespace SCE