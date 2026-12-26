// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "events/IEventDispatcher.h"
#include "model/IInvokeNode.h"
#include "runtime/StateSnapshot.h"
#include "scripting/IScriptEngine.h"
#include <deque>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace SCE {

// Forward declarations
class StateMachine;
class StateMachineContext;

/**
 * @brief Interface for invoke handler implementations (Open/Closed Principle)
 *
 * Allows extension for different invoke types (SCXML, HTTP, etc.)
 * without modifying existing code.
 */
class IInvokeHandler {
public:
    virtual ~IInvokeHandler() = default;

    /**
     * @brief Start an invoke operation
     * @param invoke Invoke node containing configuration
     * @param parentSessionId Parent session ID for hierarchical sessions
     * @param eventDispatcher Event dispatcher for communication
     * @return Generated invokeid for tracking
     */
    virtual std::string startInvoke(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                                    std::shared_ptr<IEventDispatcher> eventDispatcher) = 0;

    /**
     * @brief Start an invoke operation with pre-allocated session ID (architectural fix for timing)
     * @param invoke Invoke node containing configuration
     * @param parentSessionId Parent session ID for hierarchical sessions
     * @param eventDispatcher Event dispatcher for communication
     * @param childSessionId Pre-allocated child session ID to ensure mapping consistency
     * @param isRestoration If true, skip completion callback and start() (restoration without side
     * effects)
     * @return Generated invokeid for tracking (should match invoke ID)
     */
    virtual std::string startInvokeWithSessionId(const std::shared_ptr<IInvokeNode> &invoke,
                                                 const std::string &parentSessionId,
                                                 std::shared_ptr<IEventDispatcher> eventDispatcher,
                                                 const std::string &childSessionId, bool isRestoration = false) = 0;

    /**
     * @brief Cancel an ongoing invoke operation
     * @param invokeid ID of the invoke to cancel
     * @return true if successfully cancelled
     */
    virtual bool cancelInvoke(const std::string &invokeid) = 0;

    /**
     * @brief Check if invoke is still active
     * @param invokeid ID of the invoke to check
     * @return true if invoke is active
     */
    virtual bool isInvokeActive(const std::string &invokeid) const = 0;

    /**
     * @brief Get supported invoke type
     * @return Type string (e.g., "scxml", "http")
     */
    virtual std::string getType() const = 0;
};

/**
 * @brief SCXML invoke handler implementation
 *
 * Handles SCXML-to-SCXML invocation using IScriptEngine sessions
 * and hierarchical parent-child relationships.
 */
class SCXMLInvokeHandler : public IInvokeHandler {
public:
    explicit SCXMLInvokeHandler(IScriptEngine &scriptEngine);
    ~SCXMLInvokeHandler() override;

    std::string startInvoke(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                            std::shared_ptr<IEventDispatcher> eventDispatcher) override;

    std::string startInvokeWithSessionId(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                                         std::shared_ptr<IEventDispatcher> eventDispatcher,
                                         const std::string &childSessionId, bool isRestoration = false) override;

    bool cancelInvoke(const std::string &invokeid) override;
    bool isInvokeActive(const std::string &invokeid) const override;
    std::string getType() const override;

    /**
     * @brief Get all active child state machines with autoForward enabled
     * @param parentSessionId Parent session ID
     * @return Vector of child StateMachine shared_ptrs with autoForward=true (prevents use-after-free during iteration)
     */
    std::vector<std::shared_ptr<StateMachine>> getAutoForwardSessions(const std::string &parentSessionId);

    /**
     * @brief Get all active invoke sessions for visualization (§scxml-6.4)
     * @param parentSessionId Parent session ID
     * @return Vector of child StateMachine shared_ptrs regardless of autoForward setting
     */
    std::vector<std::shared_ptr<StateMachine>> getAllInvokedSessions(const std::string &parentSessionId);

    /**
     * @brief Get finalize script for an event from an invoked child session
     * @param childSessionId Child session ID that sent the event
     * @return Finalize script if found, empty string otherwise
     */
    std::string getFinalizeScriptForChildSession(const std::string &childSessionId) const;

    /**
     * @brief Set parent StateMachine for completion callback state checking
     * @param stateMachine Shared pointer to parent StateMachine
     */
    void setParentStateMachine(std::shared_ptr<StateMachine> stateMachine);

    /**
     * @brief Check if event should be filtered due to cancelled invoke
     * @param childSessionId Child session ID that sent the event
     * @return true if event should be filtered (from cancelled invoke), false otherwise
     */
    bool shouldFilterCancelledInvokeEvent(const std::string &childSessionId) const;

    /**
     * @brief Capture child state machine state for snapshot
     *
     * Child state is part of invoke configuration
     * Zero Duplication: Delegates to child StateMachine for state capture
     *
     * @return Shared pointer to child StateSnapshot, or nullptr if not applicable
     */
    std::shared_ptr<StateSnapshot> captureChildState() const;

    /**
     * @brief Restore child state machine from snapshot
     *
     * Restore child configuration without side effects
     *
     * @param childSnapshot Child state to restore
     * @param childSessionId Pre-allocated child session ID
     */
    void restoreChildState(const StateSnapshot &childSnapshot, const std::string &childSessionId);

    /**
     * @brief Get child session ID for active invoke
     * @return Child session ID if active, empty string otherwise
     */
    std::string getChildSessionId() const;

    /**
     * @brief Get SCXML content used for this invoke
     * @return SCXML content string
     */
    std::string getSCXMLContent() const;

    /**
     * @brief Get autoForward flag for active invoke
     *
     * §scxml-6.4: Autoforward determines if parent forwards events to child
     *
     * @return true if autoForward enabled, false otherwise
     */
    bool getAutoForward() const;

private:
    IScriptEngine &scriptEngine_;

    // SCE_MESH.md, Child Sessions in Mesh: the Mesh router a child session was
    // given, told once that the session ended. Defined in InvokeExecutor.cpp.
    struct ChildMeshAttachment;

    struct InvokeSession {
        std::string invokeid;
        std::string sessionId;
        std::string parentSessionId;
        std::shared_ptr<IEventDispatcher> eventDispatcher;
        // Declared before `smContext`, so it is destroyed after it: a session let
        // go stops its child first (which tells the routers of the child's own
        // children), and then tells the child's router. Empty for a child given
        // no router.
        std::shared_ptr<ChildMeshAttachment> mesh;
        std::unique_ptr<StateMachineContext> smContext;  // RAII wrapper (shared_ptr ownership)
        bool isActive = true;
        bool autoForward = false;
        std::string finalizeScript;  // W3C SCXML: finalize handler script to execute before processing child events
        std::string scxmlContent;    // SCXML content for snapshot restoration
    };

    // Which sessions there are and which of them are active is written by the
    // thread that drives the machine and read from any other one (what
    // `StateMachine::getInvokedChildren` answers), so it is written and handed
    // out under this lock. The driving thread alone adds, ends and lets go of a
    // session, so it reads what it wrote without the lock and keeps a reference
    // to a session past it.
    //
    // Never held while a session is started, stopped or let go of: each runs the
    // child's content, which hands events to its parent and may wait for another
    // thread's drive. Taken after `InvokeExecutor::handlersMutex_` where both are.
    // Declared before the sessions, which are let go of before it is.
    mutable std::mutex sessionsMutex_;
    std::unordered_map<std::string, InvokeSession> activeSessions_;

    /// Track @p session; the reference stays good until `releaseSession`.
    InvokeSession &keepSession(const std::string &invokeid, InvokeSession session);

    /// Take the session of @p invokeid out of the tracked ones, then let go of it.
    void releaseSession(const std::string &invokeid);

    // W3C SCXML Test 252: Track cancelled invoke child sessions to filter their events
    // Bounded FIFO cache to prevent memory leak while maintaining safety for queued events
    static constexpr size_t MAX_CANCELLED_SESSIONS = 10000;
    std::deque<std::string> cancelledSessionsOrder_;          // FIFO order for eviction
    std::unordered_set<std::string> cancelledChildSessions_;  // Fast lookup
    mutable std::mutex cancelledSessionsMutex_;               // Thread safety

    // W3C SCXML Test 233, 234: Finalize script mapping (childSessionId -> script)
    // Separate storage ensures finalize scripts remain available after invoke cancellation
    std::unordered_map<std::string, std::string> finalizeScripts_;
    mutable std::mutex finalizeScriptsMutex_;  // Thread safety

    // W3C SCXML Test 192: Parent StateMachine weak_ptr for completion callback state checking (thread-safe)
    std::weak_ptr<StateMachine> parentStateMachine_;

    std::string generateInvokeId(const std::string &stateId = "") const;

    /**
     * @brief Internal method containing shared invoke logic (DRY principle)
     * @param invoke Invoke node configuration
     * @param parentSessionId Parent session ID
     * @param eventDispatcher Event dispatcher for communication
     * @param childSessionId Child session ID (either generated or pre-allocated)
     * @param sessionAlreadyExists Whether the child session was pre-created
     * @param isRestoration If true, skip completion callback and start() (restoration without side
     * effects)
     * @return Generated invokeid for tracking
     */
    std::string startInvokeInternal(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                                    std::shared_ptr<IEventDispatcher> eventDispatcher,
                                    const std::string &childSessionId, bool sessionAlreadyExists,
                                    bool isRestoration = false);

    /**
     * @brief Load SCXML content from file, resolving relative paths
     * @param filepath File path (may be relative or have file: prefix)
     * @param parentSessionId Parent session ID for context
     * @return SCXML content as string, or empty string on error
     */
    std::string loadSCXMLFromFile(const std::string &filepath, const std::string &parentSessionId);
};

/**
 * @brief An `<invoke>` of a type the host serves, run by the invoker the host
 *        registered on the machine's tree (docs/adr/0084, D4 and D6)
 *
 * It evaluates the element into the request `core/HostProcessor.h` defines and
 * hands it to its machine (`StateMachine::performHostInvoke`), whose host-invoke
 * ledger keeps the run; the state's exit cancels it through the same machine. No
 * child session exists, so nothing is registered under the invoke's id for a
 * `<send target="#_<id>">`.
 *
 * Held by the invoke executor of @p owner, so it never outlives its machine, and
 * the exits a machine makes as it is destroyed still reach the host.
 */
class HostRunInvokeHandler : public IInvokeHandler {
public:
    HostRunInvokeHandler(IScriptEngine &scriptEngine, StateMachine &owner, std::string type);

    std::string startInvoke(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                            std::shared_ptr<IEventDispatcher> eventDispatcher) override;

    /// As `startInvoke`: a host-run invocation has no child session to pre-allocate.
    std::string startInvokeWithSessionId(const std::shared_ptr<IInvokeNode> &invoke, const std::string &parentSessionId,
                                         std::shared_ptr<IEventDispatcher> eventDispatcher,
                                         const std::string &childSessionId, bool isRestoration = false) override;

    /// Tell the machine the state exited; its ledger stays silent for a run that is over.
    bool cancelInvoke(const std::string &invokeid) override;

    /// Whether this handler started its invocation and its state has not exited since.
    bool isInvokeActive(const std::string &invokeid) const override;

    std::string getType() const override;

private:
    IScriptEngine &scriptEngine_;
    StateMachine &owner_;
    std::string type_;
    std::string startedId_;
};

/**
 * @brief Factory for creating invoke handlers (Factory Pattern)
 *
 * §scxml-6.4.1 leaves the set of invocable types to the platform. The
 * platform's own processor answers first (`isSupportedType`), then an
 * invoker the host registered on the machine's tree (docs/adr/0084, D4), then
 * nothing: the factory returns null and the caller raises `error.execution`. A
 * value the platform does not serve is never substituted with the SCXML
 * processor. A Mesh request with no router registered takes that last path,
 * which is the degradation SCE_MESH.md §9.5 relies on.
 */
class InvokeHandlerFactory {
public:
    /**
     * @brief §scxml-6.4.1: Test whether a `type` value names the platform's own processor
     *
     * Accepts the `scxml` shorthand and the SCXML processor URI with and
     * without its trailing slash. An absent `type` defaults to SCXML
     * before reaching here, so the empty string is not a member.
     *
     * @param type Resolved invoke type (post-`typeexpr` evaluation)
     * @return true when the platform runs this type itself
     */
    static bool isSupportedType(const std::string &type);

    /**
     * @brief Create the handler for an invoke type
     *
     * @param type Resolved invoke type (post-`typeexpr` evaluation)
     * @param scriptEngine Script engine injected into the handler
     * @param owner The machine whose `<invoke>` this is, asked for an invoker the
     *              host registered on its tree; none leaves the platform's own set
     * @return Handler for a served type, nullptr otherwise
     */
    static std::shared_ptr<IInvokeHandler> createHandler(const std::string &type, IScriptEngine &scriptEngine,
                                                         const std::shared_ptr<StateMachine> &owner = nullptr);

private:
    // No static registration - handlers created directly with engine injection
};

/**
 * @brief Main invoke execution coordinator (Single Responsibility Principle)
 *
 * Coordinates invoke lifecycle management by delegating to appropriate handlers
 * while maintaining SCXML W3C compliance. Leverages existing infrastructure:
 * - IScriptEngine for session management
 * - IEventDispatcher for event communication
 * - IInvokeNode for parsed invoke data
 */
class InvokeExecutor {
public:
    /**
     * @brief Constructor with dependency injection (Dependency Inversion Principle)
     * @param scriptEngine Script engine for expression evaluation and session management
     * @param eventDispatcher Event dispatcher for inter-session communication
     */
    explicit InvokeExecutor(IScriptEngine &scriptEngine, std::shared_ptr<IEventDispatcher> eventDispatcher = nullptr);

    /**
     * @brief Destructor - ensures cleanup of active invokes
     */
    ~InvokeExecutor();

    /**
     * @brief Execute invoke nodes for a state entry
     * @param invokes Vector of invoke nodes to execute
     * @param sessionId Current session ID (parent for child invokes)
     * @return true if all invokes started successfully
     */
    bool executeInvokes(const std::vector<std::shared_ptr<IInvokeNode>> &invokes, const std::string &sessionId);

    /**
     * @brief Execute a single invoke node
     * @param invoke Invoke node to execute
     * @param sessionId Current session ID (parent for child invoke)
     * @return Generated invokeid, empty string on failure
     */
    std::string executeInvoke(const std::shared_ptr<IInvokeNode> &invoke, const std::string &sessionId);

    /**
     * @brief Set parent StateMachine for invoke completion callback
     * @param stateMachine Shared pointer to parent StateMachine
     */
    void setParentStateMachine(std::shared_ptr<StateMachine> stateMachine);

    /**
     * @brief Cancel specific invoke by ID
     * @param invokeid ID of invoke to cancel
     * @return true if successfully cancelled
     */
    bool cancelInvoke(const std::string &invokeid);

    /**
     * @brief Cancel all invokes for a session (W3C SCXML compliance)
     * @param sessionId Session whose invokes should be cancelled
     * @return Number of invokes cancelled
     */
    size_t cancelInvokesForSession(const std::string &sessionId);

    /**
     * @brief Cancel all active invokes
     * @return Number of invokes cancelled
     */
    size_t cancelAllInvokes();

    /**
     * @brief Check if invoke is active
     * @param invokeid ID of invoke to check
     * @return true if invoke is active
     */
    bool isInvokeActive(const std::string &invokeid) const;

    /**
     * @brief Get statistics for monitoring
     * @return Statistics string
     */
    std::string getStatistics() const;

    /**
     * @brief Set event dispatcher (for late binding)
     * @param eventDispatcher Event dispatcher instance
     */
    void setEventDispatcher(std::shared_ptr<IEventDispatcher> eventDispatcher);

    /**
     * @brief Get all active invoke sessions with autoForward enabled
     * @param parentSessionId Parent session ID
     * @return Vector of child StateMachine shared_ptrs with autoForward=true (prevents use-after-free during iteration)
     */
    std::vector<std::shared_ptr<StateMachine>> getAutoForwardSessions(const std::string &parentSessionId);

    /**
     * @brief Get all active invoke sessions for visualization (§scxml-6.4)
     * @param parentSessionId Parent session ID
     * @return Vector of child StateMachine shared_ptrs regardless of autoForward setting
     *
     * Used by visualization tools to display all invoked children.
     * Unlike getAutoForwardSessions(), this returns ALL active children.
     */
    std::vector<std::shared_ptr<StateMachine>> getAllInvokedSessions(const std::string &parentSessionId);

    /**
     * @brief Get finalize script for an event from an invoked child session
     * @param childSessionId Child session ID that sent the event
     * @return Finalize script if found, empty string otherwise
     */
    std::string getFinalizeScriptForChildSession(const std::string &childSessionId) const;

    /**
     * @brief Check if event should be filtered due to cancelled invoke (W3C SCXML Test 252)
     * @param childSessionId Child session ID that sent the event
     * @return true if event should be filtered (from cancelled invoke), false otherwise
     */
    bool shouldFilterCancelledInvokeEvent(const std::string &childSessionId) const;

    /**
     * @brief Capture state of all active invocations for snapshot
     *
     * Invocations are part of invoke configuration
     * Zero Duplication: Single Source of Truth for invoke state
     *
     * Collects all active invoke IDs, child sessions, and child state machine states
     * to enable complete state restoration during step backward/reset operations.
     *
     * @param out Vector to populate with InvokeSnapshot instances
     */
    void captureInvokeState(std::vector<InvokeSnapshot> &out) const;

    /**
     * @brief Restore active invocations from snapshot
     *
     * Restore invoke configuration without side effects
     * Zero Duplication: Delegates to IInvokeHandler for actual restoration
     *
     * Cancels every live invocation first, then creates child state machines
     * for the recorded ones and restores their states using
     * restoreActiveStatesDirectly() to prevent onentry re-execution. The
     * cancel is part of the restore: a step that recorded no invocations
     * restores to none, so an empty `invokes` is a call to make, not to skip.
     *
     * @param invokes Vector of InvokeSnapshot instances to restore
     * @param parentSM Parent state machine (for child creation context)
     */
    void restoreInvokeState(const std::vector<InvokeSnapshot> &invokes, std::shared_ptr<StateMachine> parentSM);

private:
    IScriptEngine &scriptEngine_;
    std::shared_ptr<IEventDispatcher> eventDispatcher_;

    // §scxml-6.4.3: Parent StateMachine weak_ptr for completion callback state checking (thread-safe)
    std::weak_ptr<StateMachine> parentStateMachine_;

    // What is invoked is written by the thread that drives the machine and read
    // from any other one (what `StateMachine::getInvokedChildren` answers), so the
    // two maps below are read and written under this lock. Never held while a
    // handler starts, cancels or is let go of: each runs a child's content or a
    // host's invoker, which hands events to this machine and may wait for another
    // thread's drive. Declared before the maps, which are let go of before it is.
    mutable std::mutex handlersMutex_;

    // Track invoke sessions by parent session (for cancellation on state exit)
    std::unordered_map<std::string, std::vector<std::string>> sessionInvokes_;

    // Track handlers by invokeid for cancellation
    std::unordered_map<std::string, std::shared_ptr<IInvokeHandler>> invokeHandlers_;

    /// Track @p handler under @p invokeid, before it starts anything.
    void keepHandler(const std::string &invokeid, std::shared_ptr<IInvokeHandler> handler);

    /// Take the handler of @p invokeid out of the tracked ones, then let go of it.
    void releaseHandler(const std::string &invokeid);

    /// Take every handler out of the tracked ones, then let go of them.
    void releaseAllHandlers();

    /// The tracked handlers as they are now, to call one by one without the lock.
    std::vector<std::pair<std::string, std::shared_ptr<IInvokeHandler>>> trackedHandlers() const;

    std::string generateInvokeId(const std::string &stateId = "") const;
    void cleanupInvoke(const std::string &invokeid);
};

}  // namespace SCE
