// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "core/EngineInbox.h"
#include "core/EntrySetHelper.h"
#include "core/EventMetadata.h"
#include "core/ExternalEventBudget.h"
#include "core/HierarchicalStateHelper.h"
#include "core/HostInvokeLedger.h"
#include "core/HostProcessor.h"
#include "core/InvokeHelper.h"  // §scxml-6.4: Shared invoke lifecycle logic (Zero Duplication)
#include "core/LogMacros.h"
#include "core/MacrostepCeilings.h"
#include "core/TreeSessions.h"
#include "events/IEventDispatcher.h"
#include "model/IStateNode.h"
#include "model/SCXMLModel.h"
#include "runtime/DataModelInitializer.h"
#include "runtime/HistoryManager.h"
#include "runtime/HistoryStateAutoRegistrar.h"
#include "runtime/IActionExecutor.h"
#include "runtime/IChildMeshRouter.h"
#include "runtime/IEventRaiser.h"
#include "runtime/IExecutionContext.h"
#include "runtime/InterpreterDocument.h"
#include "runtime/InvokeExecutor.h"
#include "runtime/StateHierarchyManager.h"
#include "runtime/TransitionDescriptorString.h"
#include "scripting/IScriptEngine.h"
#include <atomic>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <set>
#include <string>
#include <variant>
#include <vector>

namespace SCE {

class StateNode;
class TransitionNode;
class ActionExecutorImpl;  // Forward declaration for cached pointer optimization
class INativeActionHost;

/**
 * @brief Dummy policy struct for EntryExitHelper template instantiation
 *
 * EntryExitHelper requires a Policy template parameter for type mapping.
 * For Interpreter engine, no state/event enums are needed (runtime strings).
 * This empty struct satisfies template requirements while enabling Zero Duplication.
 *
 * ARCHITECTURE.md Compliance:
 * - Zero Duplication: Enables Interpreter to share EntryExitHelper with AOT engine
 * - Helper Pattern: Policy-based template design for cross-engine compatibility
 */
struct InterpreterPolicy {
    // Empty struct - Interpreter uses runtime string-based state/event handling
    // No compile-time enums needed (unlike AOT's generated Policy)
};

/**
 * @brief SCXML-based State Machine Implementation
 *
 * This class provides a complete implementation of SCXML state machine
 * with JavaScript integration for guards, actions, and data model.
 *
 * What it does with a document is W3C SCXML Appendix D: its microstep is the one
 * engine's (sce/engine/procedures.h), which every generated machine runs too,
 * over the rows `InterpreterDocument` builds from this machine's parsed model;
 * its macrostep is the appendix's main event loop.
 *
 * Threading: the rule is ARCHITECTURE.md "Engine Threading" (docs/adr/0084, D8).
 * This engine runs no loop of a thread of its own, and its scheduler delivers on
 * threads of the scheduler's, so its owner is the thread running its macrosteps,
 * for as long as it runs them, and between them it has none. Every call that
 * hands the machine an input (`processEvent` and the raiser's dispatch, a raise
 * on its raiser, `completeHostInvoke`, `failHostInvoke`, `endHostInvokeIn` and
 * their spellings, a host-run invocation's deadline) is safe from any thread and
 * is taken one of three ways: inside the macrostep the calling thread is running,
 * as it always was; as a run of the main event loop of its own when no thread
 * runs the machine, the calling thread owning it until that run ends; or, when
 * another thread runs it, posted to its inbox, which that thread applies at its
 * next macrostep boundary by the operation of the same name, or sooner, before
 * it puts an event of its own on the external queue, which takes events in the
 * order they arrived. No input waits for
 * a macrostep. `start`, `stop` and the destructor, which cannot be posted, wait
 * for one another thread is running.
 *
 * A host cannot know when the scheduler's thread drives the machine, so where the
 * machine is and where its run ended are read from any thread too:
 * `getCurrentState`, `getActiveStates`, `isStateActive`, `isRunning`,
 * `isInFinalState` and `terminalState` each answer a value of their own, taken
 * under the lock the drive writes it under (`isRunning` is atomic). So is what the
 * drives recorded: `getStatistics`, `getLastTransitionSource`,
 * `getLastTransitionTarget`, `getLastTransitionIndex`, `getLastEnabledTransitions`,
 * `getLastOptimalTransitions` and `getCurrentEventData`. Two calls may be answered
 * of two microsteps; one call is answered of one. The children the run has invoked
 * (`getInvokedChildren`) are read so as well, and what is said here holds of each
 * of them. The end of a run is published whole and before the machine says it has
 * stopped: a host that reads `isInFinalState()` true, or `isRunning()` false of a
 * run that ended in a top-level `<final>`, reads in `terminalState()` the final of
 * that same end, for as long as no other run is started.
 */
class StateMachine : public std::enable_shared_from_this<StateMachine> {
public:
    /**
     * @brief State transition result structure
     */
    struct TransitionResult {
        bool success = false;
        std::string fromState;
        std::string toState;
        std::string eventName;
        std::string errorMessage;

        TransitionResult() = default;

        TransitionResult(bool s) : success(s) {}

        TransitionResult(bool s, const std::string &from, const std::string &to, const std::string &event)
            : success(s), fromState(from), toState(to), eventName(event) {}
    };

    /**
     * @brief Constructor with explicit script engine injection
     * @param scriptEngine Script engine for expression evaluation and session management
     * @param sessionId Pre-existing session ID (empty = auto-generate)
     */
    explicit StateMachine(IScriptEngine &scriptEngine, const std::string &sessionId = "");

    /**
     * @brief Destructor
     */

    /**
     * @brief Get invoked child state machines for visualization
     *
     * Returns all active child state machines created via invoke elements.
     * Used by visualization tools to display parent-child hierarchies.
     *
     * Answered on any thread, as the children there are at the moment of the call.
     * A child in the answer stays readable for as long as the caller holds it, and
     * may have been cancelled meanwhile: it has then stopped, and is no longer in
     * the next answer.
     *
     * @return Vector of child StateMachine shared_ptrs (empty if no children)
     */
    std::vector<std::shared_ptr<StateMachine>> getInvokedChildren();

    /**
     * @brief Set session file path for invoke resolution (WASM)
     *
     * Registers the SCXML file path with JSEngine so invoke elements
     * can resolve relative paths like src="file:child.scxml".
     *
     * @param filePath Absolute path to SCXML file (e.g., "/resources/226/test226.scxml")
     */
    void setSessionFilePath(const std::string &filePath);

    /**
     * @brief Declare the inbound BasicHTTP endpoint serving this session
     *
     * §scxml-C-2-3: the Basic HTTP Event I/O Processor entry of
     * `_ioprocessors` holds the address external components post events to.
     * That address belongs to the deployment — SCE is embedded, and whoever
     * runs the HTTP listener chooses where it listens — so the engine takes it
     * from here rather than guessing one. Leaving it unset means no BasicHTTP
     * endpoint is serving the session, and no entry is published.
     *
     * Must be called before the session starts, since `_ioprocessors` is
     * populated once during session setup.
     *
     * @param accessUri URI external components post events to
     */
    void setBasicHttpAccessUri(const std::string &accessUri);

    /**
     * @brief Hand this session the values the session invoking it evaluated
     *
     * §scxml-6.4: one value for each `<param>` and `namelist` location of the
     * `<invoke>`, whatever this document declares. The start that follows
     * decides what to take: a value whose name is the id of a top-level
     * `<data>` is that `<data>`'s initial value, declared in place of its own,
     * and every other value is dropped. Consumed by the next start.
     *
     * Must be called before the session starts.
     *
     * @param values Name and value, in the order the invoking session handed them
     */
    void setHandedValues(DataModelInitializer::HandedValues values);

    ~StateMachine();

    /**
     * @brief Load SCXML document from file
     * @param scxmlFile Path to SCXML file
     * @return true if loaded successfully
     */
    bool loadSCXML(const std::string &scxmlFile);

    /**
     * @brief Load SCXML document from string
     * @param scxmlContent SCXML content as string
     * @return true if loaded successfully
     */
    bool loadSCXMLFromString(const std::string &scxmlContent);

    /**
     * @brief Create StateMachine instance from SCXML string (factory method)
     *
     * §scxml-6.4: Hybrid invoke support - AOT parent creates Interpreter child at runtime
     * ARCHITECTURE.md: Hybrid Strategy - contentexpr evaluates to SCXML string, this creates child
     *
     * @param scxmlContent SCXML content as string
     * @param sessionId Optional session ID (for invoke scenarios)
     * @return Shared pointer to StateMachine instance, or nullptr if parsing failed
     *
     * @example Hybrid Invoke Usage (AOT parent + Interpreter child)
     * @code
     * // AOT parent evaluates contentexpr via JSEngine
     * auto scxmlStr = jsEngine.evaluateExpression(sessionId, "Var1").get().getValue<std::string>();
     *
     * // Create Interpreter child from SCXML string
     * auto child = StateMachine::createFromSCXMLString(scxmlStr);
     * if (child) {
     *     child->setCompletionCallback([&engine]() { engine.raise(Event::Done_invoke); });
     *     child->start();
     * }
     * @endcode
     */
    static std::shared_ptr<StateMachine> createFromSCXMLString(const std::string &scxmlContent,
                                                               const std::string &sessionId = "");

    /**
     * @brief Create from SCXML string with explicit engine injection
     */
    static std::shared_ptr<StateMachine> createFromSCXMLString(IScriptEngine &scriptEngine,
                                                               const std::string &scxmlContent,
                                                               const std::string &sessionId = "");

    /**
     * @brief Load pre-parsed SCXML model directly
     *
     * This method is used by StaticCodeGenerator when dynamic invoke is detected.
     * Instead of re-parsing the SCXML file, the already-parsed model is injected directly.
     * This follows the Zero Duplication principle (ARCHITECTURE.md).
     *
     * @param model Pre-parsed SCXML model
     * @return true if loaded successfully
     */
    bool loadModel(std::shared_ptr<SCXMLModel> model);

    /**
     * @brief Start the state machine
     *
     * Enters the initial configuration and runs the macrostep it starts to
     * completion, invokes included.
     *
     * @param autoProcessQueuedEvents If true (default), internal events complete
     * every macrostep, and the main event loop takes external events until the
     * external queue is empty — the ones the initial configuration queued
     * included — before returning; `processEvent` does the same. If false
     * (interactive mode), queued events remain for the host to step through
     * one at a time.
     * @return true if started successfully
     */
    bool start(bool autoProcessQueuedEvents = true);

    /**
     * @brief Stop the state machine
     *
     * §scxml-D-exitInterpreter: a running run is exited — every active
     * state's `<onexit>` runs, innermost first — and the configuration ends
     * empty. The datamodel stays readable afterwards, as it does after a run
     * ends in a top-level `<final>`; the script session is released at
     * destruction or when the next `start()` begins a new run.
     */
    void stop();

    /**
     * @brief Process an event a host is handing to this machine
     *
     * §scxml-3.12 makes this an external event, so W3C SCXML Appendix D's
     * preliminary step — the `<finalize>` for the invoke it came from, and the
     * autoforward copy to every child that asked for one — runs before
     * transitions are selected for it, exactly as it would had the event come
     * off the external queue. Callers that are themselves the event raiser
     * dispatching a queued event want `processDispatchedEvent` instead: the
     * context is already established there, and an internal event that came
     * through here would be forwarded to children that must never see it.
     *
     * @param eventName Name of the event to process
     * @param eventData Optional event data (JSON string)
     * @return Transition result
     */
    TransitionResult processEvent(const std::string &eventName, const std::string &eventData = "");

    /**
     * @brief Process an event the EventRaiser has already dequeued
     *
     * The entry point for raiser callbacks: it reads the queue category, the
     * origin session and the rest of the §scxml-5.10 metadata from the
     * thread-local context the raiser established around this dispatch,
     * instead of declaring the event external the way `processEvent` does. An
     * internal event reaching the machine this way is therefore kept out of
     * the autoforward set by the queue it was raised onto, which is the
     * distinction W3C SCXML Appendix D draws and not one the event's name
     * could express.
     *
     * @param eventName Name of the event to process
     * @param eventData Optional event data (JSON string)
     * @return Transition result
     */
    TransitionResult processDispatchedEvent(const std::string &eventName, const std::string &eventData = "");

    /**
     * @brief Process an event with origin tracking for W3C SCXML finalize support
     *
     * The event, and the macrostep it starts. In auto mode the main event
     * loop then goes on to the external queue, one event and one macrostep at
     * a time, until that queue is empty or the machine has stopped — so what
     * the event's macrostep sent this session comes back before the call
     * does. In interactive mode the queue is left for the host to step.
     *
     * Handed to a machine whose macrostep is already running on this thread,
     * the event is put on its queue instead — Appendix D processes an event
     * only where its main event loop takes one — and the result says so.
     * Handed to one another thread is running, it is posted to the machine's
     * inbox, which that thread applies at its next macrostep boundary, and the
     * result says that too; refused there because the run has ended, it is
     * counted as `unseenExternalEvents` (ARCHITECTURE.md "Engine Threading").
     * Taken by a call that finds the machine idle with inputs other threads
     * posted still to apply, the event is queued behind them in auto mode, so it
     * does not overtake what was posted before it.
     *
     * @param eventName Name of the event to process
     * @param eventData Optional event data (JSON string)
     * @param origin `_event.origin` and `_event.origintype` as the one pair the
     *        delivering processor wrote, or none (docs/adr/0090)
     * @param sender Session ID that sent this event (for finalize), empty for none
     * @param sendId Send ID from failed send element (for error events)
     * @param invokeId Invoke ID from invoked child process (test 338)
     * @return Transition result
     */
    TransitionResult processEvent(const std::string &eventName, const std::string &eventData,
                                  const std::optional<Core::EventOrigin> &origin, const std::string &sender,
                                  const std::string &sendId = "", const std::string &invokeId = "");

    /**
     * @brief Get current state ID
     * @return Current state ID, empty if not started
     */
    std::string getCurrentState() const;

    /**
     * @brief Get all currently active states (for hierarchical states)
     * @return Vector of active state IDs
     */
    std::vector<std::string> getActiveStates() const;

    /**
     * @brief Check if state machine is running
     * @return true if running
     */
    bool isRunning() const;

    /**
     * @brief Check if a state is currently active
     * @param stateId State ID to check
     * @return true if state is active
     */
    bool isStateActive(const std::string &stateId) const;

    /**
     * @brief Whether the run has ended at a top-level `<final>`
     *        (§scxml-D-enterStates)
     * @return true once a top-level `<final>` has been entered — the same
     *         answer as `terminalState().has_value()`, which names that final
     *         from then on until the next run starts
     */
    bool isInFinalState() const;

    /**
     * @brief The top-level `<final>` the run ended in, or `std::nullopt` while
     *        it is still running, when it was stopped by the host, or when it
     *        was never started.
     *
     * The one answer to "where did this run end". It is recorded when the
     * final is entered, so it does not depend on what the configuration holds
     * afterwards — Appendix D's exitInterpreter leaves the configuration
     * empty.
     */
    std::optional<std::string> terminalState() const;

    /**
     * @brief Get source state of last executed transition
     *
     * Interactive visualizer support for transition tracking
     * Returns the source state of the most recently executed transition,
     * including eventless transitions.
     *
     * @return Source state ID (empty if no transition executed yet)
     */
    std::string getLastTransitionSource() const;

    /**
     * Position of the transition that fired within its source state's
     * transition list, or -1 when it is not known.
     *
     * The document order `ITransitionNode` is parsed in, so a consumer that
     * walks `state->getTransitions()` — as the visualizer's structure
     * builder does — indexes the same list.
     */
    int getLastTransitionIndex() const;

    /**
     * @brief Get target state of last executed transition
     *
     * Interactive visualizer support for transition tracking
     * Returns the target state of the most recently executed transition,
     * including eventless transitions.
     *
     * @return Target state ID (empty if no transition executed yet)
     */
    std::string getLastTransitionTarget() const;

    /**
     * @brief Get enabled transitions from last event processing
     *
     * §scxml-D-removeConflictingTransitions: Returns all transitions that were enabled before conflict resolution.
     * For parallel states, this includes transitions from all regions that could fire for the event.
     * Interactive visualizer support for showing transition conflict resolution process.
     *
     * @return Vector of enabled transition descriptors (empty if no parallel state processing occurred)
     */
    std::vector<TransitionDescriptorString> getLastEnabledTransitions() const;

    /**
     * @brief Get optimal transition set after conflict resolution
     *
     * §scxml-D-removeConflictingTransitions: Returns transitions selected after applying conflict resolution algorithm.
     * These are the transitions that were actually executed in the last microstep.
     * Interactive visualizer support for showing which transitions were chosen.
     *
     * @return Vector of optimal transition descriptors (empty if no conflict resolution occurred)
     */
    std::vector<TransitionDescriptorString> getLastOptimalTransitions() const;

    /**
     * @brief Restore active states directly without executing onentry actions
     *
     * Time-travel debugging support for InteractiveTestRunner
     * Restores state configuration from snapshot without side effects.
     *
     * ARCHITECTURE.md: Zero Duplication - Uses StateHierarchyManager infrastructure
     * Only for debugging/visualization - NOT for production state machine execution
     *
     * @param states Vector of state IDs to activate (document order preserved)
     * @param running Whether the machine was still running when the states
     *        were recorded; it becomes the running flag as recorded
     * @param terminalState The top-level final the recorded run had ended in;
     *        it becomes `terminalState()` as recorded
     */
    void restoreActiveStatesDirectly(const std::vector<std::string> &states, bool running,
                                     const std::optional<std::string> &terminalState);

    /**
     * @brief Check if the initial state of the SCXML model is a final state
     * @return true if the initial state is a final state
     */
    bool isInitialStateFinal() const;

    /**
     * @brief Bind C++ object for script engine access (engine-agnostic via GenericClassBinder)
     * @param name Object name in script scope
     * @param object Pointer to C++ object (must outlive the script engine session)
     * @param registerMethods Callback to register methods via GenericClassBinder
     *
     * Example:
     * @code
     * Hardware hw;
     * sm.bindObject("hardware", &hw, [](auto& binder) {
     *     binder.def("getTemperature", &Hardware::getTemperature)
     *           .def("setTemperature", &Hardware::setTemperature);
     * });
     * @endcode
     */
    template <typename T, typename RegisterFunc>
    void bindObject(const std::string &name, T *object, RegisterFunc registerMethods);

    /**
     * @brief Get current event data (accessible from guards/actions)
     * @return Current event data as JSON string
     */
    std::string getCurrentEventData() const;

    /**
     * @brief Get session ID for SCXML data model access
     * @return Current session ID
     */
    const std::string &getSessionId() const;

    /**
     * @brief Get SCXML model
     * @return SCXML model pointer
     */
    std::shared_ptr<SCXMLModel> getModel() const;

    /**
     * @brief Get state machine statistics
     *
     * A copy, safe to ask for while another thread drives the machine: what the
     * drives count here is of one moment of the run, each count with the name
     * beside it. The raiser's count of refused errors and the events refused after
     * the end are read each under a lock of its own.
     */
    struct Statistics {
        int totalTransitions = 0;
        int totalEvents = 0;
        int failedTransitions = 0;
        std::string currentState;
        bool isRunning = false;
        /// §scxml-3.12.2: `error.*` events the raiser refused because an error
        /// handler kept raising them. The clause bounds what happens to an
        /// error nobody answers; this is the one a handler answers with the
        /// same failure every time, which nothing in the specification bounds
        /// and which used to mean `processEvent` never came back.
        uint32_t errorCascadeEvents = 0;
        /// The most recent event that count refused, empty while it is zero.
        std::string lastErrorCascadeEvent;
        /// Macrosteps this engine stopped short because their chain was still
        /// going after `MAX_MACROSTEP_MICROSTEPS` microsteps — an eventless
        /// transition still enabled, or an event still on the internal queue.
        /// The clause promises a stable configuration at the end of a
        /// macrostep, and the specification's Principles and Constraints add
        /// that such an end need not exist ("A macrostep may not [terminate]
        /// ... This is currently allowed"). When this count moves, the
        /// configuration `currentState` reports is not a stable one — and
        /// nothing else in this struct says so.
        uint32_t truncatedMacrosteps = 0;
        /// The state the drain was in when that last happened, empty while the
        /// count is zero. One state on the eventless cycle that could not
        /// settle, which is where an author looks first.
        std::string lastTruncatedMacrostepState;
        /// §scxml-B-2-8-1: events delivered with a payload that announced
        /// itself as structure and that the datamodel could not read as one.
        ///
        /// The clause requires the fallback — content the processor cannot
        /// interpret becomes a space-normalized string — and says nothing
        /// about telling anyone. So the document reads `_event.data.field`,
        /// gets nothing, assigns nothing, and the run carries on. Measured
        /// 2026-08-22 on three independent Lua implementations: a payload in
        /// Lua's own table syntax emptied every variable the receiving
        /// transition assigned, including the one that primed the next
        /// session, and no gate anywhere went red.
        ///
        /// Counts only the reading a host can act on. Prose arriving as text
        /// is the ladder working (W3C test 562) and is not counted, because a
        /// diagnostic that fires when nothing is wrong is one nobody reads.
        uint32_t undecodablePayloads = 0;
        /// The name of the most recent event that count refused to read,
        /// empty while it is zero. A count says something was lost; this says
        /// which delivery lost it.
        std::string lastUndecodablePayloadEvent;
        /// §scxml-3.13: external events this machine never looked at — handed
        /// to it after it had stopped, or still on its external queue when it
        /// did.
        ///
        /// Appendix D's main event loop exits when the machine reaches a
        /// top-level final state, and the clause is explicit that the
        /// interpreter is then done. Refusing the event is correct; being
        /// unable to say it happened is what this counts. The queue is the
        /// second place it happens, and not a door: the loop checks for the
        /// final state before it dequeues again, so whatever was waiting there
        /// is never taken. The AOT engine counts both the same way.
        ///
        /// This engine already tells the caller — `processEvent` returns a
        /// `TransitionResult` whose `success` is false and whose
        /// `errorMessage` names the reason. The count exists because the six
        /// generated engines have no return value to carry it, and a host
        /// polling statistics must read the same fact on every backend.
        ///
        /// It is the count that separates the third explanation from the
        /// other two. A host that sent an event and saw nothing move has
        /// three candidates: it was dequeued and matched nothing
        /// (`failedTransitions` / the AOT `discardedExternalEvents`), it was
        /// dequeued and a transition's guard was false (nothing moves), or it
        /// was never dequeued at all (this).
        uint32_t unseenExternalEvents = 0;
        /// The name of the most recent event that count recorded, empty while
        /// it is zero.
        std::string lastUnseenEventName;
        /// Invocations of the main event loop this engine handed back with an
        /// external event still queued, because the invocation had already taken
        /// `getMaxExternalEventsPerCall()` of them (ARCHITECTURE.md
        /// "External-Event Budget").
        ///
        /// `truncatedMacrosteps` counts a macrostep that does not end; this
        /// counts the other way a call fails to return: every macrostep ends,
        /// and each one queues the event that starts the next (a `<send>` with
        /// no target, answered by a transition that sends it again). The
        /// specification bounds neither, and an engine that ran either to the
        /// letter would have `processEvent` or `start` never return while
        /// `isRunning` stays true and nothing says anything went wrong. This is
        /// that sign.
        ///
        /// Counted when the loop still had work after the budget. A call that
        /// takes exactly the budget and empties the queue counts zero: a long
        /// backlog is ordinary, an endless one is not. The events left queued
        /// stay queued, so a host that calls again gets another budget and the
        /// machine goes on from where it was. `processEvent`, `start` and each
        /// run an input from another thread starts on an idle machine run the
        /// loop here: this engine has no `tick`, and its scheduler delivers each
        /// delayed event on a thread of its own, as a call of its own.
        uint32_t truncatedEventChains = 0;
        /// The name of the event at the head of the queue when that last
        /// happened, empty while the count is zero. In a chain that sends
        /// itself an event it is that event: the count says a call did not
        /// reach quiet and this says what it was still taking.
        std::string lastTruncatedEvent;
    };

    Statistics getStatistics() const;

    /// @brief The most external events one invocation of the main event loop may take
    uint32_t getMaxExternalEventsPerCall() const;

    /**
     * @brief Let a host choose the budget of one invocation of the main event loop
     *
     * A host that hands the machine a backlog it means the machine to work
     * through in one call knows its size, and this engine does not. Settable at
     * any time and from any thread; the default is
     * `Core::DEFAULT_MAX_EXTERNAL_EVENTS_PER_CALL`.
     *
     * Refused below one — returns false and changes nothing: a budget that takes
     * no event is a machine that cannot run, not a stricter one, since every call
     * would hand control back with the queue untouched and say it had been cut.
     */
    bool setMaxExternalEventsPerCall(uint32_t limit);

    /**
     * @brief Register a history state for tracking
     * @param historyStateId ID of the history state
     * @param parentStateId ID of the parent compound state
     * @param type History type (SHALLOW or DEEP)
     * @param defaultStateId Default state if no history available
     * @return true if registration succeeded
     */
    bool registerHistoryState(const std::string &historyStateId, const std::string &parentStateId, HistoryType type,
                              const std::string &defaultStateId = "");

    /**
     * @brief Check if a state ID represents a history state
     * @param stateId State ID to check
     * @return true if it's a history state
     */
    bool isHistoryState(const std::string &stateId) const;

    /**
     * @brief Clear all recorded history (for testing/reset purposes)
     */
    void clearAllHistory();

    /**
     * @brief Get history information for debugging
     * @return Vector of all recorded history entries
     */
    std::vector<HistoryEntry> getHistoryEntries() const;

    /**
     * @brief Set EventDispatcher for delayed events and external targets
     * @param eventDispatcher EventDispatcher instance for event handling
     */
    void setEventDispatcher(std::shared_ptr<IEventDispatcher> eventDispatcher);

    /**
     * @brief §scxml-G-7: install the host this machine's `<sce:action>`s are performed by
     *
     * Install it before `start()`: an `<onentry>` of the initial state performs
     * its actions during `start()`, so a host installed afterwards arrives one
     * action too late. A native action nobody performs raises `error.execution`.
     * A child session started by an `<invoke>` is given the host this one answers
     * for it (`INativeActionHost::hostForChild`), and has none when there is no
     * host here or it answers none.
     *
     * A document that states a duty (`<sce:action effect="duty">`, docs/adr/0038)
     * is not started with a host whose `realization()` is `Simulates`: `start()`
     * fails and says so. A caller that drives such a machine with a recording
     * double on purpose installs it with `setSimulatedNativeActionHost`.
     *
     * @param host The host (see `INativeActionHost`)
     */
    void setNativeActionHost(std::shared_ptr<INativeActionHost> host);

    /**
     * @brief docs/adr/0038: install a host that may only simulate the duties, on purpose
     *
     * As `setNativeActionHost`, and `start()` accepts the host whatever its
     * `realization()` says: the caller states, at this call, that the machine is
     * driven by a recorder or another double and nothing is to perform its duties.
     * The acceptance covers the children this machine starts: the host the
     * installed one answers for a child is installed on the child the same way.
     *
     * @param host The host (see `INativeActionHost`)
     */
    void setSimulatedNativeActionHost(std::shared_ptr<INativeActionHost> host);

    /**
     * @brief §scxml-G-7: the host installed with `setNativeActionHost`
     * @return The host, or nullptr when none was installed
     */
    std::shared_ptr<INativeActionHost> getNativeActionHost() const;

    /**
     * @brief docs/adr/0038: whether the host was installed through `setSimulatedNativeActionHost`
     */
    bool acceptsSimulatedNativeActionHost() const;

    /**
     * @brief Register the factory of the routers of this machine's children
     *        (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043)
     *
     * A child session started by `<invoke type="scxml">` is given none of this
     * machine's Mesh route: its peer sends would leave under this machine's name.
     * Each time an invocation starts a child, `factory` is asked with the invoke's
     * id and the stem of the child's document (empty for one written inline), and
     * the child is built with a dispatcher of its own whose Mesh peers are reached
     * only through the router it answered (`IChildMeshRouter`). A factory that
     * answers none, or none registered, leaves the child with no route to a peer:
     * its peer send raises `error.execution` in the child. Register it before
     * `start()`, since the initial state may already start a child.
     */
    void registerChildMeshRouters(ChildMeshRouters factory);

    /**
     * @brief The factory registered with `registerChildMeshRouters`, empty when none was
     */
    const ChildMeshRouters &getChildMeshRouters() const;

    // ── The host processor door (docs/adr/0084, D4 and D6) ─────────────────
    //
    // The registrations and endings the generated engine has
    // (`StaticExecutionEngine`), with the request and handler shapes of
    // `core/HostProcessor.h` and the bookkeeping of `core/HostInvokeLedger.h`.
    // What the door decides is ADR 0084's and ARCHITECTURE.md's ("Engine
    // Threading"); these comments say only how this engine reaches it.

    /**
     * @brief Serve every `<send type="processorType">` of this machine's tree from
     *        the host
     *
     * Shared by every session of the tree, as the invokers are: a child this
     * machine starts is served by the same registry, a processor registered later
     * included. Registering a type again replaces its handler. A type the
     * platform implements itself (the SCXML and BasicHTTP processors) is answered
     * by the platform first.
     *
     * @throws std::invalid_argument for a type under the reserved `sce:` prefix
     *         (`SendHelper::isReservedHostType`)
     */
    void registerEventProcessor(const std::string &processorType, HostSendHandler handler);

    /**
     * @brief Whether an event processor is registered for @p processorType
     */
    bool hasEventProcessor(const std::string &processorType) const;

    /**
     * @brief Run every `<invoke type="processorType">` of this machine's tree on
     *        the host
     *
     * Shared by every session of the tree; each request names the session that
     * made it (`HostInvokeRequest::sessionId`). The SCXML processor is answered
     * by the platform first, then a registered invoker, then nothing, which
     * raises `error.execution`.
     *
     * @throws std::invalid_argument for a type under the reserved `sce:` prefix
     *         (`SendHelper::isReservedHostType`)
     */
    void registerInvoker(const std::string &processorType, HostInvokeHandler handler);

    /**
     * @brief Whether an invoker is registered for @p processorType
     */
    bool hasInvoker(const std::string &processorType) const;

    /**
     * @brief Install the host's Mesh router as the invoker of `sce:mesh-rpc`
     *        (SCE_MESH.md §19, docs/adr/0084 D6)
     *
     * The one call that may register under the reserved prefix, because it names
     * itself a router. The router receives the request §19 gives it and ends it
     * through `completeHostInvoke` / `failHostInvoke`; its deadline is its own.
     * With no router registered a Mesh request raises `error.execution`.
     */
    void registerMeshRpcInvoker(HostInvokeHandler router);

    /**
     * @brief Start a host-run invocation this machine's `<invoke>` evaluated
     *
     * Called by the invoke executor while the macrostep that started the
     * invocation runs. `false` when no invoker is registered for its type; the
     * start, and what it leaves to raise, is otherwise the ledger's.
     */
    bool performHostInvoke(const HostInvokeRequest &request);

    /**
     * @brief Stop the host-run invocation of this type and id, whose state exited
     *
     * Called by the invoke executor from the exit; silent for one that is not
     * running. @return whether the host was told to stop it
     */
    bool cancelHostInvoke(const std::string &processorType, const std::string &invokeId);

    /**
     * @brief A host-run invocation of this session finished: `done.invoke.<invokeId>`
     *        with @p doneData, if start @p token is still running
     *
     * Safe from any thread (ARCHITECTURE.md "Engine Threading"): applied inside
     * the macrostep the calling thread is running, or as a run of the main event
     * loop of its own when no thread runs the machine, and otherwise posted to
     * the machine's inbox, where the token is checked when the thread running the
     * machine applies it.
     *
     * @p origin is the event's `_event.origin` and `_event.origintype` as one pair
     * the host names in its own terms (its declared type and the address a
     * `<send>` of that type reaches the party at), or none (docs/adr/0090).
     *
     * @return false, raising nothing, for a stale token or an invocation that is
     *         over; posted, whether the inbox took the ending
     */
    bool completeHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token,
                            const std::string &doneData, const std::optional<Core::EventOrigin> &origin = std::nullopt);

    /**
     * @brief As `completeHostInvoke`, for a failure: `error.invoke.<invokeId>` with
     *        @p errorData
     */
    bool failHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token,
                        const std::string &errorData, const std::optional<Core::EventOrigin> &origin = std::nullopt);

    /**
     * @brief End a host-run invocation of the session @p sessionId names, this one
     *        or one it started at any depth (docs/adr/0045)
     *
     * Safe from any thread. The session is found in the tree's directory, which
     * every session enters when it starts and leaves when its run ends
     * (docs/adr/0084, D2 as amended at step 10), and not by walking the tree from
     * the calling thread. The session found takes the ending through its own door,
     * as `completeHostInvoke` takes one: posted to that session's inbox while
     * another thread runs it, when the outcome is `Delivered` if the inbox took it
     * and `NotRunning` if the session's run had ended. `NoSuchSession` when the
     * tree holds no session of that id.
     */
    HostInvokeEndOutcome endHostInvokeIn(const std::string &sessionId, const HostInvokeEnding &ending);

    /**
     * @brief `endHostInvokeIn` for a completion
     */
    HostInvokeEndOutcome completeHostInvokeIn(const std::string &sessionId, const std::string &processorType,
                                              const std::string &invokeId, uint64_t token,
                                              const std::string &doneData = "");

    /**
     * @brief `endHostInvokeIn` for a failure
     */
    HostInvokeEndOutcome failHostInvokeIn(const std::string &sessionId, const std::string &processorType,
                                          const std::string &invokeId, uint64_t token,
                                          const std::string &errorData = "");

    /**
     * @brief Be served by the registries of @p parent's tree, as a child session
     *        it starts is (docs/adr/0045), and be found in its directory of
     *        sessions once this one starts (docs/adr/0084, D2)
     *
     * The invoke executor calls it before the child runs.
     */
    void adoptHostProcessorsOf(const StateMachine &parent);

    /**
     * @brief §scxml-6.4.3: Set completion callback for top-level final state notification
     *
     * This callback is invoked when the StateMachine reaches a top-level final state,
     * AFTER all onexit handlers have been executed. Used by invoke mechanism to
     * generate done.invoke events per W3C SCXML specification.
     *
     * @param callback Function to call on completion (nullptr to clear)
     */
    using CompletionCallback = std::function<void()>;
    void setCompletionCallback(CompletionCallback callback);

    /**
     * @brief §scxml-5.5 + 6.4.3: JSON payload from the reached top-level
     *        `<final>`'s `<donedata>`. Empty when no donedata was authored,
     *        donedata evaluation failed, or the machine has not reached a
     *        top-level final yet. Mirror of
     *        `StaticExecutionEngine::donedataAtFinal()` on the AOT side;
     *        consumed by `SCXMLInvokeHandler`'s completion callback to
     *        populate `done.invoke.<id>._event.data`.
     */
    const std::string &donedataAtFinal() const {
        return pendingDonedataAtFinal_;
    }

    /**
     * @brief §scxml-5.5 + B.2: Structured donedata paired with
     *        `donedataAtFinal()`. Skipping the JSON round-trip when the
     *        parent is in-process would require an impl-specific
     *        `raiseEventWithPriority` path; the public `IEventRaiser`
     *        `raiseEvent(EventMetadata)` used by `SCXMLInvokeHandler` re-hydrates
     *        via `EventDataHelper::jsonStringToScriptValue` inside
     *        `EventRaiserImpl::raiseEventWithPriority`, so callers that
     *        use the interface can rely on `donedataAtFinal()` alone;
     *        this getter exists for parity with the AOT shape and for
     *        future impl-specific fast paths.
     */
    const std::optional<ScriptValue> &typedDonedataAtFinal() const {
        return pendingTypedDonedataAtFinal_;
    }

    /**
     * @brief Set EventRaiser for event processing
     * @param eventRaiser EventRaiser instance for event handling
     */
    void setEventRaiser(std::shared_ptr<IEventRaiser> eventRaiser);

    /**
     * @brief Get EventDispatcher for access by child components
     * @return Current EventDispatcher instance
     */
    std::shared_ptr<IEventDispatcher> getEventDispatcher() const;

    /**
     * @brief Get InvokeExecutor for invoke state capture/restore
     * @return Pointer to InvokeExecutor instance
     */
    InvokeExecutor *getInvokeExecutor() const;

    /**
     * @brief Get the event raiser for queue introspection
     * @return Shared pointer to the event raiser
     */
    std::shared_ptr<IEventRaiser> getEventRaiser() const {
        return eventRaiser_;
    }

    /**
     * @brief Raise an external event on the external event queue
     *
     * Delegates to EventRaiser's raiseExternalEvent for W3C SCXML compliant
     * external event processing. External events are queued and processed
     * at the next macrostep boundary.
     *
     * @param eventName Name of the event
     * @param eventData Optional event data (JSON string)
     * @param origin `_event.origin` and `_event.origintype` as the one pair the
     *        host names in its own terms, or none, which reads both fields
     *        empty (docs/adr/0090)
     * @return true if event was queued successfully, false if no EventRaiser available
     */
    bool raiseExternalEvent(const std::string &eventName, const std::string &eventData,
                            const std::optional<Core::EventOrigin> &origin = std::nullopt);

    /**
     * @brief How many inputs this machine's inbox refused: posted from another
     *        thread while one ran the machine, after its run had ended or been
     *        stopped, or when the heap refused the memory for one
     *        (ARCHITECTURE.md "Engine Threading")
     *
     * An event among them is also counted in `Statistics::unseenExternalEvents`.
     */
    uint64_t refusedInboxPosts() const;

    /**
     * @brief Get the last error from SCXML loading/parsing
     * @return Error detail string, empty if no error
     */
    const std::string &getLastLoadError() const {
        return lastLoadError_;
    }

    /**
     * @brief Restore state machine from snapshot (complete restoration)
     *
     * Time-travel debugging support for InteractiveTestRunner
     * Handles all restoration requirements internally in correct order:
     * 1. JavaScript environment initialization
     * 2. State configuration restoration
     * 3. The recorded running flag
     *
     * ARCHITECTURE.md: Zero Duplication - encapsulates restoration lifecycle
     * to prevent temporal coupling and maintain Single Source of Truth
     *
     * @param states Vector of state IDs to activate (document order preserved)
     * @param running Whether the machine was still running when the snapshot
     *        was recorded. There is no default: a restore that assumed
     *        "running" revived invoked children whose sessions had ended.
     * @param terminalState The top-level final the recorded run had ended in,
     *        or nullopt if it had not ended there. It is recorded rather than
     *        derived from `states`: an ended run's configuration is empty
     *        (§scxml-D-exitInterpreter), so the states cannot say where it ended.
     * @return true if restoration succeeded, false on failure
     *
     * @note Thread Safety: NOT thread-safe. Caller must ensure no concurrent
     *       state machine operations (start/stop/processEvent) during restoration.
     * @note State Validity: Invalid state IDs in snapshot are silently skipped
     *       by StateHierarchyManager. Check logs for restoration warnings.
     * @note JS Environment: Idempotent - safe to call even if JS environment
     *       already initialized (e.g., after start()).
     */
    bool restoreFromSnapshot(const std::vector<std::string> &states, bool running,
                             const std::optional<std::string> &terminalState);

private:
    /// A transition a selection enabled — one member of Appendix D's
    /// `enabledTransitions`, over this machine's string ids.
    using Transition = SCE::Core::EnabledTransition<std::string, std::string>;

    /// The run store the one engine's procedures read and write, sized by the
    /// document, and the hooks they call on this machine. Defined in
    /// StateMachine.cpp, beside the effects the hooks forward to.
    struct EngineRun;
    struct EngineHooks;

    /**
     * @brief One macrostep of this machine, from the call that starts it to
     *        its return
     *
     * Nothing a macrostep raises is processed until its main event loop takes
     * it, so the raiser's immediate mode — which hands an event straight back
     * to this machine — is off for the whole step rather than toggled around
     * each block of content. Between macrosteps it is on in auto mode, so an
     * event arriving from another thread (a delayed `<send>` firing, a child
     * session reporting) starts the next macrostep at once on an idle machine.
     * Opened only by a thread that owns the machine (`Standing`).
     */
    class MacrostepScope {
    public:
        explicit MacrostepScope(StateMachine &machine);
        ~MacrostepScope();
        MacrostepScope(const MacrostepScope &) = delete;
        MacrostepScope &operator=(const MacrostepScope &) = delete;

    private:
        StateMachine &machine_;
    };

    // ── The owner and the inbox (docs/adr/0084, D8) ──────────────────────
    //
    // ARCHITECTURE.md "Engine Threading". The owner is the thread running this
    // machine's macrosteps, recorded in the inbox (`EngineInboxState::claimOwner`),
    // for as long as it runs them: a drive. An input from a thread that finds
    // another one driving is posted, and the driving thread applies it at its next
    // macrostep boundary by the operation a direct call makes, so a posted input
    // and a direct one cannot differ.

    /// An event handed to this machine, with every field the main event loop
    /// binds, and the queue it belongs to. Applied as an event handed over inside
    /// a running macrostep is (`holdDelivery`): put on that queue, for the main
    /// event loop to take in turn.
    struct InboxEvent {
        Core::EventMetadata event;
        bool fromExternalQueue = true;
    };

    /// The end of a host-run invocation of this session, applied with
    /// `endHostInvoke`, where the token is checked: an ending of a start that was
    /// cancelled or started again by then raises nothing, as a direct one would.
    struct InboxHostInvokeEnding {
        HostInvokeEnding ending;
    };

    /// The deadline of a host-run invocation of this session came due on the
    /// scheduler's thread, applied with the ledger's `expire`.
    struct InboxHostInvokeDeadline {
        HostInvokeDeadline deadline;
    };

    /// One input of this machine's inbox: the closed set of what another thread
    /// hands it.
    using InboxInput = std::variant<InboxEvent, InboxHostInvokeEnding, InboxHostInvokeDeadline>;

    /// How the calling thread stands to this machine when it hands it an input.
    enum class Standing {
        /// It is running the machine's macrostep: the input is taken there.
        Running,
        /// No thread was: it owns the machine now, until its drive ends.
        Claimed,
        /// Another thread is running the machine: the input is posted.
        Busy,
    };

    /// The calling thread's hold on this machine for one drive. Defined in
    /// StateMachine.cpp.
    class DriveHold;

    /// How the calling thread stands to this machine, claiming it when no thread
    /// runs it.
    Standing standHere();
    /// Claim this machine for a call that cannot be posted (`start`, `stop`, the
    /// destructor), waiting for a drive another thread is running to end. True
    /// when this call claimed it, false when the calling thread was running it.
    bool holdForLifecycle();
    /// The calling thread's drive is over: release the machine, and drive what
    /// other threads posted while it ran and it did not apply.
    void finishDrive();
    /// A drive of a claimed machine for what other threads posted: the main
    /// event loop, which applies it at its first boundary.
    void driveWhatWasPosted();
    /// Post @p input to this machine's inbox, and drive it if no thread runs the
    /// machine by now; whether the inbox took it. An event it refused is counted
    /// as unseen.
    bool post(InboxInput input);
    /// Apply, on the owner, what the inbox held when this was called, oldest
    /// first; how many inputs were applied. Called at each macrostep boundary,
    /// and before the owner puts an event of its own on the external queue, so
    /// that queue takes events in the order they arrived. None while a drain is
    /// already applying.
    std::size_t drainInbox();
    /// Before the owner puts an event of its own on the external queue: apply
    /// what the inbox holds, when the calling thread runs this machine.
    void applyHeldBeforeExternalEnqueue();
    /// Close the inbox and apply what it still holds: the run has ended or was
    /// stopped, and takes no more posts. The session then leaves the tree's
    /// directory.
    void closeInbox();
    /// Enter this session in the tree's directory as its run starts, before the
    /// run's first macrostep (docs/adr/0084, D2 as amended at step 10).
    void enterTree();
    /// Apply one posted @p input by the operation a direct call makes.
    void applyInboxInput(InboxInput &&input);
    /// Refuse @p operation, which only the owner may make, on a thread that does
    /// not own this machine (debug builds).
    void requireOwnedHere(const char *operation) const;
    /// Post @p event, handed to this machine while another thread runs it, and
    /// answer the caller as `processEvent` answers.
    TransitionResult postDelivery(Core::EventMetadata event, bool fromExternalQueue);

    // docs/adr/0084, D2 as amended at step 10: the directory of the tree's sessions,
    // shared as the tree's registries are (`adoptHostProcessorsOf`), and this
    // session's entry in it, made when a run starts (`enterTree`) and removed when the
    // run ends (`closeInbox`) or the machine goes.
    std::shared_ptr<Core::TreeSessions> treeSessions_ = std::make_shared<Core::TreeSessions>();
    Core::TreeSessions::Membership treeMembership_;

    // docs/adr/0084: what other threads posted, applied at each macrostep
    // boundary of the drive that runs when they post, and the record of which
    // thread runs this machine now. Open from construction, so what is posted
    // while the first run is entered is kept for it.
    Core::EngineInboxOwner<InboxInput> inbox_;
    /// A drain of the inbox is applying what it held; the owner's only.
    bool drainingInbox_ = false;

    // Thread-safe: accessed from EventRaiser callback (main thread) and from
    // scheduler threads
    std::atomic<bool> isRunning_{false};
    bool autoProcessQueuedEvents_ = true;  // Interactive mode: the host steps queued events itself

    /// Set on entering a top-level `<final>`. The entry point that owns the
    /// macrostep finishes the session once the microstep is over.
    bool topLevelFinalReached_ = false;

    /// §scxml-D-enterStates: the top-level `<final>` the run ended in; set on
    /// entering it, cleared when a run starts (`publishEnd`). Guarded by
    /// `hierarchyManagerMutex_`: the scheduler's thread enters the final of a run
    /// that a delayed send ends, while the host asks where the run ended.
    std::optional<std::string> terminalState_;

    /// Guards what a drive records for a host to read, which a host may do while
    /// the scheduler's thread drives: the last transitions, the counts of
    /// `getStatistics` and the names beside them, `stats_` and the data of the
    /// current event. Held for the access alone: what is recorded is made before
    /// it is taken, no other lock of this machine is taken under it, and nothing is
    /// called back.
    mutable std::mutex recordMutex_;

    // Last executed transition tracking (for interactive visualizer)
    std::string lastTransitionSource_{};
    std::string lastTransitionTarget_{};

    // WHICH transition of that source state fired, by its position in the
    // state's transition list — the order the document declares them in, and
    // the order `getTransitions()` returns.
    //
    // ⚠ Source, target and event do not identify a transition. W3C SCXML
    // lets several share all three and differ only by `cond`, which is the
    // ordinary way to write a branch; measured over this repository's
    // documents, 33 keys of the form `source_event_target` name more than
    // one transition and one names thirteen. Without this the visualizer
    // could say "one of these thirteen fired" and no more.
    //
    // -1 means "not known", which is honest for a restored snapshot: the
    // position is not part of what a snapshot carries.
    int lastTransitionIndex_{-1};

    // What the last microstep's selection found and what survived
    // preemption, for the interactive visualizer.
    std::vector<TransitionDescriptorString> lastEnabledTransitions_{};
    std::vector<TransitionDescriptorString> lastOptimalTransitions_{};
    /// What the selection now running has found, before conflicts are
    /// removed. Published to `lastEnabledTransitions_` only when a microstep
    /// is taken, so an eventless selection that finds nothing does not erase
    /// what the visualizer shows about the event before it.
    std::vector<Transition> selectionCandidates_{};

    /// How many microsteps one macrostep may take before this engine stops
    /// taking them; `Statistics::truncatedMacrosteps` publishes the decline. The
    /// number, and why it is that one, is `Core::MAX_MACROSTEP_MICROSTEPS`,
    /// shared with the AOT engine.
    static constexpr uint32_t MAX_MACROSTEP_MICROSTEPS = Core::MAX_MACROSTEP_MICROSTEPS;

    /// Macrosteps stopped at that ceiling with the chain still going, and the
    /// state the drain was in when it last happened. `macrostepTruncated_`
    /// is cleared where a macrostep starts: the host's call, and each
    /// external event this machine takes off its own queue.
    uint32_t truncatedMacrosteps_ = 0;
    std::string lastTruncatedMacrostepState_;
    bool macrostepTruncated_ = false;
    /// The budget of one invocation of the main event loop, the invocations
    /// handed back with an external event still queued, and the name of the
    /// event at the head of the queue when that last happened. The AOT engine
    /// holds the same class, so the number and the arithmetic are written once.
    /// Reported through `Statistics::truncatedEventChains`.
    Core::ExternalEventBudget<std::string> externalEventBudget_;
    /// §scxml-B-2-8-1: deliveries whose payload announced structure and could
    /// not be read as one, and the name of the last such event. Reported
    /// through `Statistics::undecodablePayloads` — the count lives here
    /// because the executor binds one event at a time and this is the object a
    /// host holds.
    uint32_t undecodablePayloads_ = 0;
    std::string lastUndecodablePayloadEvent_;
    /// §scxml-3.13: external events refused because this machine had stopped,
    /// or left on its external queue when it did, and the name of the last
    /// one. Reported through `Statistics::unseenExternalEvents`. Guarded by
    /// `unseenEventsMutex_`, since an event the inbox refused is counted on the
    /// thread that posted it, which does not own the machine.
    uint32_t unseenExternalEvents_ = 0;
    std::string lastUnseenEventName_;
    mutable std::mutex unseenEventsMutex_;
    /// Microsteps this macrostep has taken, on eventless transitions and on
    /// internal events alike — one count, because a document that alternates
    /// the two is one chain. Only the main event loop spends it: the raiser
    /// holds the queues, and the loop is the one party that takes from them
    /// inside a macrostep.
    uint32_t macrostepMicrostepsTaken_ = 0;

    // SCXML model, and the model as Appendix D reads it
    std::shared_ptr<SCXMLModel> model_;
    std::unique_ptr<InterpreterDocument> document_;
    /// The configuration and the histories' records, as the engine keeps them.
    std::unique_ptr<EngineRun> engineRun_;
    /// The event a selection is being made for, which the engine's hook reads
    /// back when it asks for a state's enabled transition.
    std::string selectionEvent_;
    /// Held while the engine writes the histories' records (a microstep, the
    /// entry into the initial configuration) and while the host clears or
    /// reads them. Recursive: content a microstep runs can start another on
    /// this machine's thread.
    mutable std::recursive_mutex historyRecordsMutex_;

    // Script engine integration
    IScriptEngine &scriptEngine_;
    std::string sessionId_;
    // docs/adr/0150, D6: the incarnation of this session's root, drawn with the id of a
    // session the machine starts as a root and taken from the parent's tree by a child
    // (`adoptHostProcessorsOf`); a request to a host invoker carries it beside the id.
    std::optional<::SCE::SessionId::Incarnation> incarnation_ = ::SCE::SessionId::drawIncarnation();
    std::string basicHttpAccessUri_;  // Inbound BasicHTTP endpoint, empty when none is deployed
    // §scxml-6.4: the values the invoking session handed, until the start takes them
    DataModelInitializer::HandedValues handedValues_;
    std::string lastLoadError_;  // Parser error detail from loadSCXMLFromString
    std::string currentEventData_;
    bool jsEnvironmentReady_ = false;
    /// A run has used the script session and it has not been released yet:
    /// it outlives the run's end so its datamodel stays readable, and goes
    /// when the next run starts or the machine is destroyed.
    bool sessionUsedByARun_ = false;

    /// Release the script session (and the `In()` callback registered on it).
    void releaseSession();

    // Action execution infrastructure
    std::shared_ptr<IActionExecutor> actionExecutor_;
    ActionExecutorImpl *cachedExecutorImpl_ = nullptr;  // Cached pointer to avoid dynamic_pointer_cast
    std::shared_ptr<IExecutionContext> executionContext_;

    // The configuration
    std::unique_ptr<StateHierarchyManager> hierarchyManager_;

    // History state management (SOLID architecture)
    std::unique_ptr<HistoryManager> historyManager_;
    std::unique_ptr<HistoryStateAutoRegistrar> historyAutoRegistrar_;

    // W3C SCXML invoke execution (SOLID architecture)
    std::unique_ptr<InvokeExecutor> invokeExecutor_;

    // Event dispatching for delayed events and external targets
    std::shared_ptr<IEventDispatcher> eventDispatcher_;

    // The host this machine's `<sce:action>`s are performed by
    std::shared_ptr<INativeActionHost> nativeActionHost_;
    // Whether the caller accepted a host that only simulates the duties
    // (`setSimulatedNativeActionHost`); false for one installed the plain way.
    bool simulatedNativeActionHostAccepted_ = false;

    // The factory of the Mesh routers of this machine's children (SCE_MESH.md,
    // Child Sessions in Mesh); empty when none was registered.
    ChildMeshRouters childMeshRouters_;

    // EventRaiser: holds both of Appendix D's queues
    std::shared_ptr<IEventRaiser> eventRaiser_;

    // §scxml-6.4.3: Completion callback for invoke done.invoke event
    CompletionCallback completionCallback_;

    // §scxml-5.5 + 6.4.3: donedata payload captured when the machine
    // enters a top-level `<final>`, before `completionCallback_` fires,
    // mirroring `StaticExecutionEngine::stashDonedataAtFinal` on the AOT side.
    // Consumed by `SCXMLInvokeHandler`'s completion callback to populate
    // `done.invoke.<id>._event.data` (`donedataAtFinal()` getter).
    std::string pendingDonedataAtFinal_;
    std::optional<ScriptValue> pendingTypedDonedataAtFinal_;

    // §scxml-6.4: Pending invoke execution (deferred until macrostep end)
    // Uses InvokeHelper for shared logic with AOT engine (ARCHITECTURE.md Zero Duplication)
    struct PendingInvoke {
        std::string invokeId;                 // Invoke ID (for InvokeHelper logging)
        std::string state;                    // State ID (matches InvokeHelper template parameter)
        std::shared_ptr<IInvokeNode> invoke;  // Single invoke node (not vector)
    };

    std::vector<PendingInvoke> pendingInvokes_;
    std::recursive_mutex
        pendingInvokesMutex_;  // Recursive: same-thread re-entry during child invoke initialization (W3C 6.4)

    // docs/adr/0084, D4: the registries of the host processor door, shared by
    // every session of the tree (a child adopts its parent's, `adoptHostProcessorsOf`).
    std::shared_ptr<TreeInvokers> invokers_ = std::make_shared<TreeInvokers>();
    std::shared_ptr<TreeEventProcessors> eventProcessors_ = std::make_shared<TreeEventProcessors>();

    // docs/adr/0084, D5: the host-run invocations of this session, kept by the
    // shared ledger, and the scheduler it arms their deadlines on.
    Core::HostInvokeLedger hostInvokes_;
    /// This engine's scheduler as the ledger asks it (`HostInvokeDeadlineSchedulerTrait`).
    /// Defined in StateMachine.cpp.
    class HostInvokeDeadlines;
    std::unique_ptr<HostInvokeDeadlines> hostInvokeDeadlines_;

    /// Run @p apply as an owner operation of this machine: inside the macrostep
    /// that runs on this thread, or as a drive of its own when no thread runs the
    /// machine, whose main event loop then takes what @p apply queued; and when
    /// another thread runs it, post @p posted, the same input, for that thread to
    /// apply. What @p apply answered, or, posted, whether the inbox took it.
    bool applyAsOwner(const std::function<bool()> &apply, InboxInput posted);
    /// Take @p ending, of a host-run invocation of this session, through this
    /// session's own door (`applyAsOwner`): what `completeHostInvoke`,
    /// `failHostInvoke` and this session's entry in the tree's directory do.
    bool endHostInvokeHere(const HostInvokeEnding &ending);
    /// The one body behind every ending of a host-run invocation: the ledger's
    /// token check, and the `done.invoke` or `error.invoke` on the external queue.
    bool endHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token, bool failed,
                       const std::string &data, const std::optional<Core::EventOrigin> &origin);
    /// Do what a start or a deadline of the ledger left this engine to do.
    void raiseHostInvokeReport(const Core::HostInvokeReport &report);
    /// The deadline of a start came due on the scheduler.
    void expireHostInvoke(const HostInvokeDeadline &deadline);
    /// Put one event of a host-run invocation on the external queue.
    void raiseHostInvokeEvent(const std::string &name, const std::string &data, const std::string &invokeId,
                              const std::optional<Core::EventOrigin> &origin);

    // Where the machine is and where its run ended, read on a script engine's
    // worker and on a host's thread while another thread drives the machine:
    // the reads of `hierarchyManager_`, and `terminalState_` read or written.
    // Held for the access alone, and nothing is called back under it.
    mutable std::mutex hierarchyManagerMutex_;

    // Statistics
    mutable Statistics stats_;

    // §scxml-5.3: Data model initialization (delegated to DataModelInitializer)
    using DataItemInfo = DataModelInitializer::DataItemInfo;
    std::unique_ptr<DataModelInitializer> dataModelInit_;

    bool initializeFromModel();
    void initializeHistoryManager();
    void initializeHistoryAutoRegistrar();

    bool evaluateCondition(const std::string &condition);

    // ── W3C SCXML Appendix D over the parsed model ───────────────────────
    //
    // What Appendix D does with the answers below is the one engine's
    // (`EngineHooks`); these are the answers.

    /// §scxml-D-selectTransitions, or selectEventlessTransitions for an empty
    /// name — the optimal enabled set, in selection order.
    std::vector<Transition> selectTransitions(const std::string &eventName);
    std::optional<Transition> firstEnabledTransition(const std::string &state, const std::string &eventName);
    void takeMicrostep(const std::vector<Transition> &transitions, const std::string &eventName);
    void enterInitialConfiguration();
    /// @param alreadyTaken External events this invocation has spent before it
    ///        starts: `processEvent` handles the host's own event directly and
    ///        then runs the loop, and that event is the first of its invocation.
    void runMainEventLoop(uint32_t alreadyTaken = 0);
    /// The outer loop's one step: take the next external event and start the
    /// macrostep it opens. False when the external queue is empty.
    bool takeNextExternalEvent();
    TransitionResult processTakenEvent(const Core::EventMetadata &event, bool fromExternalQueue);
    void bindCurrentEvent(const Core::EventMetadata &event);
    void applyFinalize(const std::string &senderSessionId, const std::string &eventName);
    void autoforward(const Core::EventMetadata &event);
    void finishAtTopLevelFinal();
    TransitionResult refuseUnseen(const std::string &eventName);
    /// Put an event handed to this machine while its macrostep is running on
    /// this thread onto the queue it belongs to, for the main event loop to
    /// take in turn.
    TransitionResult holdDelivery(const Core::EventMetadata &event, bool fromExternalQueue);
    /// Count an external event this machine will never look at.
    void noteUnseenEvent(const std::string &eventName);
    /// Empty both queues at the end of the interpretation: every external
    /// event still there is counted as unseen.
    void recordUnseenQueuedEvents();

    void exitState(const std::string &state);
    /// Appendix D's exitInterpreter: every active state exited in exit order.
    void exitInterpreter();
    /// What `history` recorded, in document order; none before its parent
    /// was ever exited.
    std::optional<std::vector<std::string>> recordedHistory(const std::string &history) const;
    void cancelInvokesOf(const std::string &state);
    void enterStateInMicrostep(const std::string &state, bool isDefaultEntry);
    void enterFinalState(const std::string &finalState);
    /// Say where the run ended, or, as a run starts, that it has not. The lock and
    /// the order are one decision. The value is written whole under the lock its
    /// readers take, and BEFORE `isRunning_` changes, which a reader asks without
    /// a lock: so no reader finds a run over and its end missing, and none finds a
    /// run going that has the end of the last one. The donedata of the final is
    /// stashed before this too, so it is there for whoever has read the end.
    void publishEnd(std::optional<std::string> terminalState);
    void raiseInternal(const std::string &eventName, const std::string &eventData,
                       std::optional<ScriptValue> typedData);
    void executeTransitionContent(const Transition &transition);
    void executeHistoryDefaultContent(const std::string &history);
    /// Appendix D's isInFinalState over the configuration as it stands now.
    bool stateIsInFinalState(const std::string &state) const;
    TransitionDescriptorString describe(const Transition &transition, const std::string &eventName,
                                        const std::vector<std::string> &configuration);

    /// Record that a macrostep was stopped at `MAX_MACROSTEP_MICROSTEPS` with
    /// its chain still going. Shared by both branches of the main event loop,
    /// so both report the same fact the same way.
    void recordTruncatedMacrostep();

    /// §scxml-3.13: may the macrostep now in progress take another microstep?
    /// Asked before an internal event leaves the queue, so a refusal leaves
    /// it for the next macrostep; publishes the refusal on the way out.
    bool mayTakeMicrostep();

    // IActionNode-based action execution
    bool initializeActionExecutor();
    bool executeActionNodes(const std::vector<std::shared_ptr<SCE::IActionNode>> &actions);
    bool executeExitActions(const std::string &stateId);
    void executeOnEntryActions(const std::string &stateId);

    // JavaScript environment lifecycle (internal use only)
    bool ensureJSEnvironment();
    bool setupJSEnvironment();
    void updateStatistics();

    // Deferred invoke execution for W3C SCXML compliance
    void deferInvokeExecution(const std::string &stateId, const std::vector<std::shared_ptr<IInvokeNode>> &invokes);
    void executePendingInvokes();

    // Helper method to reduce code duplication between isInFinalState() and isInitialStateFinal()
    bool isStateInFinalState(const std::string &stateId) const;

    // §scxml-5.5: donedata, through DoneDataHelper (Zero Duplication)
    void evaluateDoneData(const std::string &finalStateId, std::string &outEventData,
                          std::optional<ScriptValue> &outTypedData);
};

}  // namespace SCE

// Engine-agnostic bindObject template implementation
// Include StateMachineBindObject.h explicitly when using bindObject() with GenericClassBinder API.
// Not auto-included to avoid coupling all StateMachine users to scripting headers.
