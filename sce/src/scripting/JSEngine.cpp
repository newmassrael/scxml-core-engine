// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "scripting/JSEngine.h"
#include "common/JsonText.h"
#include "common/LogToLogger.h"
#include "common/UniqueIdGenerator.h"
#include "events/EventRaiserRegistry.h"
#include "events/EventRaiserService.h"
#include "events/IEventDispatcher.h"
#include "quickjs.h"
#include "scripting/DOMBinding.h"
#include "scripting/PlatformExecutionHelper.h"
#include "scripting/QuickJSLimits.h"
#include "scripting/ScriptResultUtils.h"
#include "scripting/SessionRegistry.h"
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <optional>
#include <sstream>
#include <utility>

namespace SCE {

// Static instance
JSEngine &JSEngine::instance() {
    static JSEngine instance;
    return instance;
}

JSEngine::JSEngine() {
    SCE_LOG_DEBUG("JSEngine: Starting initialization in constructor...");
    initializeInternal();

    // Initialize EventRaiserService with dependency injection
    initializeEventRaiserService();

    SCE_LOG_DEBUG("JSEngine: Constructor completed - fully initialized");
}

JSEngine::~JSEngine() {
    shutdown();
}

void JSEngine::shutdown() {
    SCE_LOG_DEBUG("JSEngine: shutdown() called");

    if (shouldStop_) {
        SCE_LOG_DEBUG("JSEngine: Already shut down");
        return;
    }

    shouldStop_ = true;

    // W3C SCXML + QuickJS Thread Safety: Destroy sessions BEFORE freeing runtime
    // QuickJS contexts must be freed on the same thread where they were created
    std::vector<std::string> sessionIds;
    {
        std::lock_guard<std::mutex> lock(sessionsMutex_);
        for (const auto &[sessionId, _] : sessions_) {
            sessionIds.push_back(sessionId);
        }
    }

    SCE_LOG_DEBUG("JSEngine: shutdown() - Found {} sessions to clean up", sessionIds.size());

    // Destroy each session via executeAsync
    // WASM: Executes immediately on main thread (synchronous)
    // Native: Executes on worker thread (queued)
    std::vector<std::future<ScriptResult>> futures;
    for (const auto &sessionId : sessionIds) {
        SCE_LOG_DEBUG("JSEngine: shutdown() - Destroying session: {}", sessionId);
        auto future = platformExecutor_->executeAsync([this, sessionId]() {
            destroySessionInternal(sessionId);
            return ScriptResult::createSuccess();
        });
        futures.push_back(std::move(future));
    }

    // Wait for all session cleanup to complete. The result is discarded on
    // purpose: the task above always returns success, so `get()` is here to
    // join and to propagate an exception, not to report an outcome.
    for (auto &future : futures) {
        (void)future.get();
    }

    SCE_LOG_DEBUG("JSEngine: shutdown() - All sessions destroyed");

    // Zero Duplication Principle: Platform-specific shutdown logic through Helper
    // Now safe to shutdown worker thread (all QuickJS contexts freed)
    if (platformExecutor_) {
        platformExecutor_->shutdown();
    }

    // §scxml-B-2: Reset DOM class ID before freeing runtime
    DOMBinding::resetClassId();

    // Note: Runtime will be freed by PlatformExecutionHelper (shutdown already called)
    runtime_ = nullptr;

    initialized_ = false;
    SCE_LOG_DEBUG("JSEngine: Shutdown complete");
}

bool JSEngine::initialize() {
    if (initialized_.load()) {
        return true;
    }

    // Only `shutdown()` clears `initialized_`, and it leaves a joined worker
    // thread and a null runtime behind. `reset()` is the documented path back
    // from that state, and it is safe to call here: `shutdown()` already
    // destroyed every session, so `reset()`'s session-teardown loop is empty
    // and the executor shutdown it performs is idempotent. Rebuilding through
    // `reset()` rather than through a second copy of the sequence keeps one
    // description of what "initialized" means — the registries and the DOM
    // class id are part of it, and `initializeInternal()` alone restores
    // neither.
    reset();
    return initialized_.load();
}

void JSEngine::reset() {
    SCE_LOG_DEBUG("JSEngine: reset() called");

    // W3C SCXML + QuickJS Thread Safety: Destroy sessions on worker thread BEFORE stopping it
    std::vector<std::string> sessionIds;
    {
        std::lock_guard<std::mutex> lock(sessionsMutex_);
        for (const auto &[sessionId, _] : sessions_) {
            sessionIds.push_back(sessionId);
        }
    }

    // Destroy each session via executeAsync (executes on worker thread)
    if (platformExecutor_) {
        std::vector<std::future<ScriptResult>> futures;
        for (const auto &sessionId : sessionIds) {
            auto future = platformExecutor_->executeAsync([this, sessionId]() {
                destroySessionInternal(sessionId);
                return ScriptResult::createSuccess();
            });
            futures.push_back(std::move(future));
        }

        // Wait for all session cleanup to complete on worker thread. Result
        // discarded on purpose — the task always returns success.
        for (auto &future : futures) {
            (void)future.get();
        }

        // Zero Duplication Principle: Platform-specific cleanup logic through Helper
        // Now safe to shutdown worker thread (all QuickJS contexts freed)
        platformExecutor_->shutdown();
        platformExecutor_.reset();  // Release unique_ptr
    }

    // Note: Runtime will be freed by PlatformExecutionHelper (shutdown already called)
    runtime_ = nullptr;

    // Clear global functions
    {
        std::lock_guard<std::mutex> lock(globalFunctionsMutex_);
        globalFunctions_.clear();
    }

    // Clear EventRaiser registry
    clearEventRaiserRegistry();

    // Clear SessionRegistry (invoke mappings, file paths, event dispatchers)
    SessionRegistry::instance().reset();

    // §scxml-B-2: Reset DOM class ID for new QuickJS runtime
    DOMBinding::resetClassId();

    // Reinitialize
    initializeInternal();

    SCE_LOG_DEBUG("JSEngine: reset() completed");
}

void JSEngine::initializeInternal() {
    SCE_LOG_DEBUG("JSEngine: initializeInternal() - Creating platform executor");

    // Zero Duplication Principle: Platform-specific execution logic abstracted through Helper
    // WASM: Synchronous direct execution | Native: Pthread queue execution
    platformExecutor_ = createPlatformExecutor();

    // QuickJS Thread Safety: Wait for executor to create runtime on appropriate thread
    // WASM: Runtime created on main thread (synchronous)
    // Native: Runtime created on worker thread (must wait for initialization)
    platformExecutor_->waitForRuntimeInitialization();
    runtime_ = platformExecutor_->getRuntimePointer();

    if (!runtime_) {
        SCE_LOG_ERROR("JSEngine: Failed to get QuickJS runtime from platform executor");
        return;
    }

    initialized_ = true;
    shouldStop_ = false;

    SCE_LOG_DEBUG("JSEngine: initializeInternal() completed - runtime and executor ready");
}

// === Session Management ===

std::optional<ScriptSessionFailure> JSEngine::createSessionChecked(const std::string &sessionId,
                                                                   const std::string &parentSessionId) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper.
    // `executeAsyncReturning` rather than `executeAsync` because this call
    // answers with the step that failed, not only whether it did.
    return platformExecutor_
        ->executeAsyncReturning<std::optional<ScriptSessionFailure>>(
            [this, sessionId, parentSessionId]() { return createSessionInternal(sessionId, parentSessionId); },
            // A shut-down executor refuses rather than runs: no session was
            // made, which is the create step failing, in the refusal's words.
            [](const ScriptResult &refused) {
                return std::optional<ScriptSessionFailure>(
                    ScriptSessionFailure{ScriptSessionStage::Create, refused.getErrorMessage()});
            })
        .get();
}

bool JSEngine::destroySession(const std::string &sessionId) {
    // Check if JSEngine is already shutdown
    if (shouldStop_.load()) {
        SCE_LOG_DEBUG("JSEngine: Already shutdown, skipping destroySession for: {}", sessionId);
        return true;
    }

    // Zero Duplication Principle: Platform-agnostic execution through Helper
    auto future = platformExecutor_->executeAsync([this, sessionId]() {
        bool success = destroySessionInternal(sessionId);
        return success ? ScriptResult::createSuccess() : ScriptResult::createError("Failed to destroy session");
    });
    auto result = future.get();
    return result.isSuccess();
}

bool JSEngine::hasSession(const std::string &sessionId) const {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    auto future = const_cast<JSEngine *>(this)->platformExecutor_->executeAsync([this, sessionId]() {
        std::lock_guard<std::mutex> lock(sessionsMutex_);
        bool exists = sessions_.find(sessionId) != sessions_.end();
        return exists ? ScriptResult::createSuccess() : ScriptResult::createError("Session not found");
    });
    auto result = future.get();
    return result.isSuccess();
}

std::vector<std::string> JSEngine::getActiveSessions() const {
    // Note: This method doesn't use QuickJS, so no platform executor needed
    // Just read sessions_ map directly
    std::vector<std::string> sessions;
    std::lock_guard<std::mutex> lock(sessionsMutex_);
    for (const auto &[sessionId, _] : sessions_) {
        sessions.push_back(sessionId);
    }
    return sessions;
}

std::string JSEngine::getParentSessionId(const std::string &sessionId) const {
    std::lock_guard<std::mutex> lock(sessionsMutex_);

    auto it = sessions_.find(sessionId);
    if (it != sessions_.end()) {
        return it->second.parentSessionId;
    }

    return "";  // Session not found or no parent
}

// === JavaScript Execution ===

// The three hooks take a ScriptSource but read only `text()`: this engine
// accepts one language, so the seam's other half — the author's source kept
// alongside a lowered text — has nothing to distinguish here. `text()` IS the
// author's text on every call that reaches these.
std::future<ScriptResult> JSEngine::doExecuteScript(const std::string &sessionId, const ScriptSource &script) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync(
        [this, sessionId, script = script.text()]() { return executeScriptInternal(sessionId, script); });
}

std::future<ScriptResult> JSEngine::doEvaluateExpression(const std::string &sessionId, const ScriptSource &expression) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync([this, sessionId, expression = expression.text()]() {
        return evaluateExpressionInternal(sessionId, expression);
    });
}

std::future<ScriptResult> JSEngine::doValidateExpression(const std::string &sessionId, const ScriptSource &expression) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync([this, sessionId, expression = expression.text()]() {
        return validateExpressionInternal(sessionId, expression);
    });
}

std::future<ScriptResult> JSEngine::doAssign(const std::string &sessionId, const ScriptSource &location,
                                             const ScriptSource &expr) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync(
        [this, sessionId, target = location.text(), operand = assignmentOperand(expr).text()]() {
            return assignInternal(sessionId, target, operand);
        });
}

std::future<ScriptResult> JSEngine::setVariable(const std::string &sessionId, const std::string &name,
                                                const ScriptValue &value) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync(
        [this, sessionId, name, value]() { return setVariableInternal(sessionId, name, value); });
}

std::future<ScriptResult> JSEngine::setVariableAsDOM(const std::string &sessionId, const std::string &name,
                                                     const std::string &xmlContent) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync([this, sessionId, name, xmlContent]() {
        // §scxml-B-2: Set variable to XML DOM object
        SessionContext *session = getSession(sessionId);
        if (!session || !session->jsContext) {
            return ScriptResult::createError("Session not found");
        }

        JSContext *ctx = session->jsContext;
        ::JSValue domObject = SCE::DOMBinding::createDOMObject(ctx, xmlContent);

        if (JS_IsException(domObject)) {
            return createErrorFromException(ctx);
        }

        ::JSValue global = JS_GetGlobalObject(ctx);
        int setResult = JS_SetPropertyStr(ctx, global, name.c_str(), domObject);
        JS_FreeValue(ctx, global);

        // QuickJS answers this with TRUE on success, FALSE when the write
        // did not happen, and -1 with a pending exception — the reading
        // `JSEngineImpl::setVariableInternal` sixty lines away already
        // uses. Reading FALSE as success inverted the whole result:
        // measured 2026-08-18, every `<data>` with XML content reported
        // "Failed to set DOM variable" while the variable was in fact
        // bound, so W3C test557 passed on this engine with an error
        // logged for the initialization that had worked.
        if (setResult < 0) {
            return createErrorFromException(ctx);
        }
        return (setResult > 0) ? ScriptResult::createSuccess()
                               : ScriptResult::createError("Failed to set DOM variable");
    });
}

std::future<ScriptResult> JSEngine::getVariable(const std::string &sessionId, const std::string &name) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync([this, sessionId, name]() { return getVariableInternal(sessionId, name); });
}

std::future<SetCurrentEventResult> JSEngine::setCurrentEvent(const std::string &sessionId,
                                                             const std::shared_ptr<Event> &event) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper.
    // `executeAsyncReturning` rather than `executeAsync` because this call
    // answers with the §scxml-B-2-8-1 rung as well as success.
    return platformExecutor_->executeAsyncReturning<SetCurrentEventResult>(
        [this, sessionId, event]() { return setCurrentEventInternal(sessionId, event); },
        // A shut-down executor refuses rather than runs, and this says what
        // that means here: the binding did not happen, so no rung was chosen
        // and `Absent` is the only honest answer. The refusal's own message is
        // carried through unchanged — it names the engine state, which is what
        // the caller has to act on.
        [](const ScriptResult &refused) { return SetCurrentEventResult{refused, PayloadReading::Absent}; });
}

std::future<SetCurrentEventResult> JSEngine::setCurrentEvent(const std::string &sessionId,
                                                             const SetCurrentEventArgs &args) {
    // For AOT engine: Create simple Event object from string parameters
    auto event = std::make_shared<Event>(args.eventName, args.eventType);
    if (!args.eventData.empty()) {
        event->setRawJsonData(args.eventData);
    }
    // §scxml-5.10.1: Set sendid if provided (test332)
    if (!args.sendId.empty()) {
        event->setSendId(args.sendId);
    }
    // §scxml-5.10.1: Set origin if provided (test336)
    if (!args.origin.empty()) {
        event->setOrigin(args.origin);
    }
    // §scxml-5.10.1: Set originType if provided (test352)
    if (!args.originType.empty()) {
        event->setOriginType(args.originType);
    }
    // §scxml-5.10.1: Set invokeid if provided (test338)
    if (!args.invokeId.empty()) {
        event->setInvokeId(args.invokeId);
    }

    // Delegate to Event object version
    return setCurrentEvent(sessionId, event);
}

std::future<ScriptResult> JSEngine::setupSystemVariables(const std::string &sessionId, const std::string &sessionName,
                                                         const std::vector<IOProcessorDescriptor> &ioProcessors) {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    return platformExecutor_->executeAsync([this, sessionId, sessionName, ioProcessors]() {
        return setupSystemVariablesInternal(sessionId, sessionName, ioProcessors);
    });
}

// === Engine Information ===

std::string JSEngine::getEngineInfo() const {
    return "QuickJS Session-based Engine v1.0";
}

size_t JSEngine::getMemoryUsage() const {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    auto future = const_cast<JSEngine *>(this)->platformExecutor_->executeAsync([this]() {
        if (runtime_) {
            JSMemoryUsage usage;
            JS_ComputeMemoryUsage(runtime_, &usage);
            return ScriptResult::createSuccess(static_cast<int64_t>(usage.memory_used_size));
        }
        return ScriptResult::createSuccess(static_cast<int64_t>(0));
    });

    auto result = future.get();
    if (result.isSuccess() && std::holds_alternative<int64_t>(result.getInternalValue())) {
        return static_cast<size_t>(std::get<int64_t>(result.getInternalValue()));
    }
    return 0;
}

void JSEngine::collectGarbage() {
    // Zero Duplication Principle: Platform-agnostic execution through Helper
    auto future = platformExecutor_->executeAsync([this]() {
        if (runtime_) {
            JS_RunGC(runtime_);
        }
        return ScriptResult::createSuccess();
    });

    // Wait for completion but ignore result — the task always returns
    // success, so `get()` is a join point rather than a status read.
    (void)future.get();
}

// === Thread-safe Execution Worker ===

// === Internal Implementation (Part 1) ===

std::optional<ScriptSessionFailure> JSEngine::createSessionInternal(const std::string &sessionId,
                                                                    const std::string &parentSessionId) {
    // Validate session ID is not empty
    if (sessionId.empty()) {
        SCE_LOG_ERROR("JSEngine: Session ID cannot be empty");
        return ScriptSessionFailure{ScriptSessionStage::Create, "a session id cannot be empty"};
    }

    if (sessions_.find(sessionId) != sessions_.end()) {
        SCE_LOG_ERROR("JSEngine: Session already exists: {}", sessionId);
        return ScriptSessionFailure{ScriptSessionStage::Create, "a session '" + sessionId + "' exists already"};
    }

    // The runtime is made on the worker thread when the engine initializes,
    // and a runtime QuickJS would not allocate is only logged there; a
    // context asked of none is a session that cannot be created.
    if (!runtime_) {
        SCE_LOG_ERROR("JSEngine: no QuickJS runtime to create session {} in", sessionId);
        return ScriptSessionFailure{ScriptSessionStage::Create, "the QuickJS runtime was not created"};
    }

    // Create QuickJS context
    JSContext *ctx = JS_NewContext(runtime_);
    if (!ctx) {
        SCE_LOG_ERROR("JSEngine: Failed to create context for session: {}", sessionId);
        return ScriptSessionFailure{ScriptSessionStage::Create,
                                    "QuickJS could not allocate a context for session '" + sessionId + "'"};
    }

    // docs/adr/0096: the session is kept only once all of it is there; a
    // context whose builtins did not install is freed, not kept.
    if (auto notInstalled = setupQuickJSContext(ctx, sessionId)) {
        SCE_LOG_ERROR("JSEngine: the library did not install into session {}: {}", sessionId, *notInstalled);
        JS_FreeContext(ctx);
        return ScriptSessionFailure{ScriptSessionStage::Library, "session '" + sessionId + "': " + *notInstalled};
    }

    // Create session info
    SessionContext session;
    session.jsContext = ctx;
    session.sessionId = sessionId;
    session.parentSessionId = parentSessionId;

    sessions_[sessionId] = std::move(session);
    {
        std::lock_guard<std::mutex> lock(stateQueryCallbacksMutex_);
        contextSessions_[ctx] = sessionId;
    }

    // §scxml-6.4: Register parent-child relationship in SessionRegistry
    // Enables engine-agnostic parent session lookup for event routing
    if (!parentSessionId.empty()) {
        SessionRegistry::instance().registerParentChild(sessionId, parentSessionId);
    }

    SCE_LOG_DEBUG("JSEngine: Created session '{}' - sessions_ map size now: {}", sessionId, sessions_.size());
    return std::nullopt;
}

bool JSEngine::destroySessionInternal(const std::string &sessionId) {
    SCE_LOG_DEBUG("JSEngine: destroySessionInternal() - Destroying session: {}", sessionId);

    auto it = sessions_.find(sessionId);
    if (it == sessions_.end()) {
        SCE_LOG_DEBUG("JSEngine: destroySessionInternal() - Session not found: {}", sessionId);
        return false;
    }

    // §scxml-6.4: Unregister parent-child relationship
    SessionRegistry::instance().unregisterParentChild(sessionId);
    // §scxml-6.2: Delegate session cleanup to SessionRegistry
    SessionRegistry::instance().cleanupSession(sessionId);

    if (it->second.jsContext) {
        {
            std::lock_guard<std::mutex> lock(stateQueryCallbacksMutex_);
            contextSessions_.erase(it->second.jsContext);
        }
        SCE_LOG_DEBUG("JSEngine: destroySessionInternal() - Freeing JSContext for session: {}", sessionId);
        // Force garbage collection before freeing context
        if (runtime_) {
            JS_RunGC(runtime_);
            SCE_LOG_DEBUG("JSEngine: destroySessionInternal() - GC completed for session: {}", sessionId);
        }
        JS_FreeContext(it->second.jsContext);
        SCE_LOG_DEBUG("JSEngine: destroySessionInternal() - JSContext freed for session: {}", sessionId);
    }

    sessions_.erase(it);
    SCE_LOG_DEBUG("JSEngine: Destroyed session '{}' - sessions_ map size now: {}", sessionId, sessions_.size());

    // Clean up EventRaiser from global registry to prevent memory leaks
    auto registry = getEventRaiserRegistry();
    if (registry && registry->hasEventRaiser(sessionId)) {
        bool unregistered = registry->unregisterEventRaiser(sessionId);
        if (unregistered) {
            SCE_LOG_DEBUG("JSEngine: Cleaned up EventRaiser for destroyed session: {}", sessionId);
        } else {
            SCE_LOG_WARN("JSEngine: Failed to clean up EventRaiser for destroyed session: {}", sessionId);
        }
    }

    // Clean up state query callback to prevent dangling pointer access
    // CRITICAL: AOT state machines register lambda callbacks with [this] capture
    // When state machine is destroyed, callback must be removed to prevent ASAN errors
    {
        std::lock_guard<std::mutex> lock(stateQueryCallbacksMutex_);
        auto callbackIt = stateQueryCallbacks_.find(sessionId);
        if (callbackIt != stateQueryCallbacks_.end()) {
            stateQueryCallbacks_.erase(callbackIt);
            SCE_LOG_DEBUG("JSEngine: Cleaned up state query callback for destroyed session: {}", sessionId);
        }
    }

    SCE_LOG_DEBUG("JSEngine: Destroyed session '{}'", sessionId);
    return true;
}

JSEngine::SessionContext *JSEngine::getSession(const std::string &sessionId) {
    auto it = sessions_.find(sessionId);
    return (it != sessions_.end()) ? &it->second : nullptr;
}

std::optional<std::string> JSEngine::setupQuickJSContext(JSContext *ctx, const std::string &sessionId) {
    // Set engine instance as context opaque for callbacks
    JS_SetContextOpaque(ctx, this);

    // Setup SCXML-specific builtin functions and objects
    return setupSCXMLBuiltins(ctx, sessionId);
}

namespace {

/// Install @p value as the property @p name of @p target. A value QuickJS could
/// not make (an exception, which owns nothing) or a property it would not set
/// is a builtin that did not install (docs/adr/0096). `JS_SetPropertyStr` takes
/// @p value whether or not it sets it.
bool installProperty(JSContext *ctx, ::JSValue target, const char *name, ::JSValue value) {
    if (JS_IsException(value)) {
        return false;
    }
    return JS_SetPropertyStr(ctx, target, name, value) >= 0;
}

}  // namespace

// === SCXML-specific Setup ===

std::optional<std::string> JSEngine::setupSCXMLBuiltins(JSContext *ctx, [[maybe_unused]] const std::string &sessionId) {
    ::JSValue global = JS_GetGlobalObject(ctx);
    std::optional<std::string> notInstalled;

    // Setup In() function for state checking
    if (!installProperty(ctx, global, "In", JS_NewCFunction(ctx, inFunctionWrapper, "In", 1))) {
        notInstalled = "the In() predicate did not install";
    } else if (!setupConsoleObject(ctx)) {
        notInstalled = "the console object did not install";
    } else if (!QuickJSLimits::boundJsonParse(ctx)) {
        // Before the objects of the language are held, so the JSON held for the
        // engine's own script is the one a document's scripts read.
        notInstalled = "the bounded JSON.parse did not install";
    } else if (!holdLanguageObjects(ctx)) {
        notInstalled = "the objects of the language the engine reads did not install";
    } else if (!setupSystemVariables(ctx)) {
        notInstalled = "the system variables' placeholders did not install";
    } else {
        // §scxml-5.10: _event is bound lazily on first event (see JSEngineImpl::setCurrentEventInternal)

        // Bind all registered global functions
        std::lock_guard<std::mutex> lock(globalFunctionsMutex_);
        for (const auto &[name, callback] : globalFunctions_) {
            ::JSValue funcName = JS_NewString(ctx, name.c_str());
            if (JS_IsException(funcName)) {
                notInstalled = "the registered global function '" + name + "' did not install";
                break;
            }
            ::JSValue func = JS_NewCFunctionData(ctx, globalFunctionWrapper, -1, 0, 1, &funcName);
            const bool installed = installProperty(ctx, global, name.c_str(), func);
            JS_FreeValue(ctx, funcName);  // Free the string after using it
            if (!installed) {
                notInstalled = "the registered global function '" + name + "' did not install";
                break;
            }
            SCE_LOG_DEBUG("JSEngine: Bound registered global function '{}' to JavaScript context", name);
        }
    }

    JS_FreeValue(ctx, global);
    return notInstalled;
}

void JSEngine::defineReadOnlyView(JSContext *ctx, const std::string &sessionId) {
    ::JSValue global = JS_GetGlobalObject(ctx);
    ::JSValue existing = JS_GetPropertyStr(ctx, global, "_scxmlReadOnlyView");
    const bool defined = JS_IsFunction(ctx, existing);
    JS_FreeValue(ctx, existing);
    if (defined) {
        JS_FreeValue(ctx, global);
        return;
    }

    // §scxml-5.10: a view of `target` that refuses every change — a write of
    // any key, a new one included, a definition, a deletion — with
    // error.execution. A non-extensible or frozen object would not do: outside
    // strict mode ECMAScript ignores a write to one silently, and the clause
    // asks for the error. `_event` (setupEventObject) and `_ioprocessors`
    // (setupSystemVariablesInternal) are both built from it, and either may be
    // set up first, so each asks for it here. The rule is
    // tests/ecmascript/system_variable_writes.json.
    //
    // The session id reaches the script as a value, not as source text, for
    // the reason setupSystemVariablesInternal stashes its values.
    //
    // `Object`, `Proxy`, `Error` and `String` are the ones the session took
    // when it was created (holdLanguageObjects): the view is first built
    // when an event arrives, after a document's variables are, and its traps
    // run whenever a script writes.
    JS_SetPropertyStr(ctx, global, "__scxmlReadOnlyViewSession", JS_NewString(ctx, sessionId.c_str()));
    static const std::string kSetup = withLanguageObjects({"Object", "Proxy", "Error", "String"}, R"(
            var sessionId = this.__scxmlReadOnlyViewSession;
            delete this.__scxmlReadOnlyViewSession;
            Object.defineProperty(this, '_scxmlReadOnlyView', {
                value: function(target, what) {
                    function refuse(key) {
                        _queueErrorEvent(sessionId, 'error.execution');
                        throw new Error('Cannot modify read-only system variable ' + what +
                                        (key === undefined ? '' : '.' + String(key)));
                    }
                    return new Proxy(target, {
                        set: function(t, key) { refuse(key); },
                        defineProperty: function(t, key) { refuse(key); },
                        deleteProperty: function(t, key) { refuse(key); },
                        setPrototypeOf: function() { refuse(); },
                        preventExtensions: function() { refuse(); }
                    });
                },
                enumerable: false,
                writable: false,
                configurable: false
            });
    )");
    ::JSValue result = JS_Eval(ctx, kSetup.c_str(), kSetup.length(), "<read_only_view_setup>", JS_EVAL_TYPE_GLOBAL);
    if (JS_IsException(result)) {
        ::JSValue exception = JS_GetException(ctx);
        const char *errorStr = JS_ToCString(ctx, exception);
        SCE_LOG_ERROR("JSEngine: read-only view setup error: {}", errorStr ? errorStr : "unknown");
        if (errorStr) {
            JS_FreeCString(ctx, errorStr);
        }
        JS_FreeValue(ctx, exception);
    }
    JS_FreeValue(ctx, result);
    JS_FreeValue(ctx, global);
}

void JSEngine::setupEventObject(JSContext *ctx, const std::string &sessionId) {
    ::JSValue global = JS_GetGlobalObject(ctx);

    // Register native function for error event queueing (SOLID: Interface Segregation)
    ::JSValue queueErrorFunc = JS_NewCFunction(ctx, queueErrorEventWrapper, "_queueErrorEvent", 2);
    JS_SetPropertyStr(ctx, global, "_queueErrorEvent", queueErrorFunc);
    defineReadOnlyView(ctx, sessionId);

    // Create a SCXML W3C compliant read-only _event object using JavaScript
    // This approach uses Object.defineProperty with getters to enforce read-only behavior.
    // It runs on the first event, after a document's variables are initialised,
    // so the objects it reads are the ones the session held (holdLanguageObjects).
    std::string eventSetupCode = withLanguageObjects({"Object", "Error", "console"}, R"(
            var sessionId = ')" + sessionId +
                                                                                         R"(';
            // Global event data object that C++ can access directly. A
            // field the Processor leaves blank reads as ECMAScript
            // undefined, never as the empty string, as
            // setCurrentEventInternal binds it.
            this.__eventData = {
                name: '',
                type: '',
                sendid: undefined,
                origin: undefined,
                origintype: undefined,
                invokeid: undefined,
                data: null,
                raw: ''  // W3C SCXML testing extension for event data inspection
            };

            // Create the _event object with read-only properties
            var eventObject = {};
            var eventView;
            Object.defineProperty(this, '_event', {
                get: function() { return eventView; },
                set: function(value) {
                    // SCXML W3C Spec: Attempts to modify system variables should fail
                    console.log('SCE Error: Attempt to assign to read-only system variable _event');
                    // Queue error.execution event per SCXML W3C specification
                    _queueErrorEvent(sessionId, 'error.execution');
                    throw new Error('Cannot assign to read-only system variable _event');
                },
                enumerable: true,
                configurable: false
            });

            // Each field reads the current event; every write reaches the view's
            // traps instead, which refuse it, so the fields need no setter.
            var eventProps = ['name', 'type', 'sendid', 'origin', 'origintype', 'invokeid', 'data', 'raw'];
            for (var i = 0; i < eventProps.length; i++) {
                (function(propName) {
                    Object.defineProperty(eventObject, propName, {
                        get: function() { return __eventData[propName]; },
                        enumerable: true,
                        configurable: false
                    });
                })(eventProps[i]);
            }
            eventView = _scxmlReadOnlyView(eventObject, '_event');

            // C++ directly accesses __eventData, no helper function needed

            return true;
    )");

    ::JSValue result =
        JS_Eval(ctx, eventSetupCode.c_str(), eventSetupCode.length(), "<event_setup>", JS_EVAL_TYPE_GLOBAL);
    if (JS_IsException(result)) {
        SCE_LOG_ERROR("JSEngine: Failed to setup _event object");
        ::JSValue exception = JS_GetException(ctx);
        const char *errorStr = JS_ToCString(ctx, exception);
        if (errorStr) {
            SCE_LOG_ERROR("JSEngine: _event setup error: {}", errorStr);
            JS_FreeCString(ctx, errorStr);
        }
        JS_FreeValue(ctx, exception);
    }
    JS_FreeValue(ctx, result);
    JS_FreeValue(ctx, global);
}

bool JSEngine::setupConsoleObject(JSContext *ctx) {
    ::JSValue consoleObj = JS_NewObject(ctx);
    if (JS_IsException(consoleObj)) {
        return false;
    }

    // Setup console.log function
    if (!installProperty(ctx, consoleObj, "log", JS_NewCFunction(ctx, consoleFunctionWrapper, "log", 1))) {
        JS_FreeValue(ctx, consoleObj);
        return false;
    }

    // Set console in global scope
    ::JSValue global = JS_GetGlobalObject(ctx);
    const bool installed = installProperty(ctx, global, "console", consoleObj);
    JS_FreeValue(ctx, global);
    return installed;
}

namespace {

/// What `holdLanguageObjects` holds: the objects of the language the engine's
/// own script reads while a document runs, and SCE's `console`.
constexpr const char *HELD_LANGUAGE_OBJECTS[] = {"JSON", "Array", "Object", "Proxy", "Error", "String", "console"};

}  // namespace

bool JSEngine::holdLanguageObjects(JSContext *ctx) {
    // docs/adr/0213, "The Interpreter": a document's variable is a global of
    // this scope under its id, and an id may be any of these names. Read here,
    // when the session is created and before any text of a document, each is
    // still the language's object; from here on the engine's own script reads
    // it only as held, a member of a name that holds a `$`, which no
    // `<data id>` does. The holder is read-only and frozen, so a script that
    // writes the name or a member changes nothing the engine reads.
    std::string held;
    for (const char *object : HELD_LANGUAGE_OBJECTS) {
        held += std::string(held.empty() ? "" : ", ") + object + ": " + object;
    }
    const std::string script = std::string("(function(Object, held) {\n"
                                           "    Object.defineProperty(this, '") +
                               LANGUAGE_OBJECTS +
                               "', {value: Object.freeze(held), enumerable: false, writable: false, "
                               "configurable: false});\n"
                               "}).call(this, Object, {" +
                               held + "});";
    ::JSValue result = JS_Eval(ctx, script.c_str(), script.length(), "<language_objects>", JS_EVAL_TYPE_GLOBAL);
    const bool installed = !JS_IsException(result);
    if (!installed) {
        ::JSValue exception = JS_GetException(ctx);
        const char *errorStr = JS_ToCString(ctx, exception);
        SCE_LOG_ERROR("JSEngine: the language objects did not install: {}", errorStr ? errorStr : "unknown");
        if (errorStr) {
            JS_FreeCString(ctx, errorStr);
        }
        JS_FreeValue(ctx, exception);
    }
    JS_FreeValue(ctx, result);
    return installed;
}

std::string JSEngine::withLanguageObjects(std::initializer_list<const char *> objects, const std::string &body) {
    std::string parameters;
    std::string arguments;
    for (const char *object : objects) {
        parameters += std::string(parameters.empty() ? "" : ", ") + object;
        arguments += std::string(", ") + LANGUAGE_OBJECTS + "." + object;
    }
    return "(function(" + parameters + ") {" + body + "}).call(this" + arguments + ");";
}

bool JSEngine::setupSystemVariables(JSContext *ctx) {
    ::JSValue global = JS_GetGlobalObject(ctx);

    // Setup _sessionid (unique identifier for this session)
    // In a real implementation, this would be provided by the SCXML engine
    std::string sessionId = "session_" + std::to_string(std::chrono::duration_cast<std::chrono::milliseconds>(
                                                            std::chrono::system_clock::now().time_since_epoch())
                                                            .count());
    bool installed = installProperty(ctx, global, "_sessionid", JS_NewString(ctx, sessionId.c_str()));

    // Placeholder, not the binding. Both values here are overwritten by
    // `setupSystemVariablesInternal`, which `StateMachine::setupJSEnvironment`
    // calls unconditionally right after creating the session and before any
    // document script runs — that is where the `<scxml>` element's name
    // attribute actually arrives, carried as `sessionName`, and that is the
    // symbol the ledger binds. No section is cited here on purpose: this
    // function does not implement the requirement, it only guarantees the
    // globals exist on a context that has not been through session setup.
    //
    // The comment here used to read "from <scxml> element name attribute"
    // above a hardcoded literal, which describes the neighbouring function
    // rather than this one and reads as a defect that is not there.
    installed = installed && installProperty(ctx, global, "_name", JS_NewString(ctx, "RSMStateMachine"));

    // Setup _ioprocessors (Event I/O Processors)
    installed = installed && installProperty(ctx, global, "_ioprocessors", JS_NewObject(ctx));

    JS_FreeValue(ctx, global);
    return installed;
}

// === Static callback functions ===

::JSValue JSEngine::inFunctionWrapper(JSContext *ctx, JSValue /*this_val*/, int argc, JSValue *argv) {
    if (argc != 1) {
        JS_ThrowSyntaxError(ctx, "In() function requires exactly one argument");
        return JS_EXCEPTION;
    }

    // Get the state name argument
    const char *stateName = JS_ToCString(ctx, argv[0]);
    if (!stateName) {
        JS_ThrowTypeError(ctx, "In() function argument must be a string");
        return JS_EXCEPTION;
    }

    // SCXML W3C Section 5.9.2: In() predicate function
    // §scxml-B-1-2: In(id) is true exactly when that state is a member of the current
    // configuration; it is the whole of the null data model's boolean expression
    // language, and carries the same meaning under the ECMAScript one.
    // Recover this-engine via context opaque (set in setupQuickJSContext).
    auto *engine = static_cast<JSEngine *>(JS_GetContextOpaque(ctx));
    if (!engine) {
        JS_FreeCString(ctx, stateName);
        return JS_ThrowInternalError(ctx, "JSEngine instance not bound to context");
    }
    std::string stateNameStr(stateName);
    bool result = engine->checkStateActive(ctx, stateNameStr);

    JS_FreeCString(ctx, stateName);
    return JS_NewBool(ctx, result);
}

::JSValue JSEngine::consoleFunctionWrapper(JSContext *ctx, JSValue /*this_val*/, int argc, JSValue *argv) {
    std::stringstream ss;

    for (int i = 0; i < argc; i++) {
        if (i > 0) {
            ss << " ";
        }

        // Written by its length, so a text that holds a U+0000 is logged whole.
        size_t length = 0;
        const char *str = JS_ToCStringLen(ctx, &length, argv[i]);
        if (str) {
            ss.write(str, static_cast<std::streamsize>(length));
            JS_FreeCString(ctx, str);
        } else {
            ss << "[object]";
        }
    }

    // Log to our SCE logging system
    // For now, just print to stderr for testing
    SCE_LOG_INFO("SCE console.log: {}", ss.str());
    return JS_UNDEFINED;
}

::JSValue JSEngine::queueErrorEventWrapper(JSContext *ctx, JSValue /*this_val*/, int argc, JSValue *argv) {
    if (argc < 2) {
        return JS_UNDEFINED;
    }

    // Get sessionId from first argument
    const char *sessionId = JS_ToCString(ctx, argv[0]);
    // Get event name from second argument
    const char *eventName = JS_ToCString(ctx, argv[1]);

    if (sessionId && eventName) {
        // Recover this-engine via context opaque (set in setupQuickJSContext).
        auto *engine = static_cast<JSEngine *>(JS_GetContextOpaque(ctx));
        if (engine) {
            engine->queueInternalEvent(std::string(sessionId), std::string(eventName));
            SCE_LOG_DEBUG("JSEngine: Queued internal event '{}' for session '{}'", eventName, sessionId);
        } else {
            SCE_LOG_ERROR("JSEngine: queueErrorEventWrapper called with no engine bound to JSContext");
        }
    }

    if (sessionId) {
        JS_FreeCString(ctx, sessionId);
    }
    if (eventName) {
        JS_FreeCString(ctx, eventName);
    }

    return JS_UNDEFINED;
}

::JSValue JSEngine::globalFunctionWrapper(JSContext *ctx, [[maybe_unused]] JSValue this_val, int argc, JSValue *argv,
                                          [[maybe_unused]] int magic, JSValue *func_data) {
    // 1. Extract function name from func_data[0]
    const char *funcName = JS_ToCString(ctx, func_data[0]);
    if (!funcName) {
        return JS_ThrowTypeError(ctx, "Invalid function data");
    }

    // 2. Get JSEngine instance and find callback in globalFunctions_ map
    JSEngine *engine = static_cast<JSEngine *>(JS_GetContextOpaque(ctx));
    if (!engine) {
        JS_FreeCString(ctx, funcName);
        return JS_ThrowInternalError(ctx, "Engine instance not found in context");
    }

    std::function<ScriptValue(const std::vector<ScriptValue> &)> callback;
    {
        std::lock_guard<std::mutex> lock(engine->globalFunctionsMutex_);
        auto it = engine->globalFunctions_.find(funcName);
        if (it == engine->globalFunctions_.end()) {
            JS_FreeCString(ctx, funcName);
            return JS_ThrowReferenceError(ctx, "Function not found: %s", funcName);
        }
        callback = it->second;
    }

    SCE_LOG_DEBUG("JSEngine: Calling registered global function: {}", funcName);
    JS_FreeCString(ctx, funcName);

    // 3. Convert JSValue arguments to ScriptValue vector
    std::vector<ScriptValue> args;
    args.reserve(argc);
    for (int i = 0; i < argc; ++i) {
        std::optional<ScriptValue> argument = engine->quickJSToJSValue(ctx, argv[i]);
        if (!argument) {
            // Thrown into the script that made the call: the host is not called with
            // a value the engine kept.
            return JS_ThrowRangeError(ctx, "%s", JsonText::valueNestsTooDeep().c_str());
        }
        args.push_back(*std::move(argument));
    }

    // 4. Call C++ callback
    try {
        ScriptValue result = callback(args);

        // 5. Convert ScriptValue result back to JSValue
        return engine->jsValueToQuickJS(ctx, result);
    } catch (const std::exception &e) {
        return JS_ThrowInternalError(ctx, "Global function execution failed: %s", e.what());
    }
}

bool JSEngine::checkStateActive(JSContext *ctx, const std::string &stateName) const {
    std::lock_guard<std::mutex> lock(stateQueryCallbacksMutex_);

    // §scxml-5.9.1: In() predicate function. Every engine that runs a
    // session registers its state query here — the interpreter as well as
    // the generated machines — so this tier asks a callback and never
    // reaches into the runtime tier for a state machine of its own.
    //
    // It asks the callback of the session the expression is evaluated in,
    // and no other: In() is about that session's configuration. This engine
    // is one instance for every session, and asking each registered
    // callback in turn made In('s') true in one session whenever any other
    // session — a parent, an invoked child, an unrelated machine — was in a
    // state of that id. A session with no state query answers false.
    auto session = contextSessions_.find(ctx);
    if (session == contextSessions_.end()) {
        return false;
    }
    auto callback = stateQueryCallbacks_.find(session->second);
    return callback != stateQueryCallbacks_.end() && callback->second && callback->second(stateName);
}

bool JSEngine::registerGlobalFunction(const std::string &functionName,
                                      std::function<ScriptValue(const std::vector<ScriptValue> &)> callback) {
    if (functionName.empty() || !callback) {
        SCE_LOG_ERROR("JSEngine: Invalid function name or callback for global function registration");
        return false;
    }

    std::lock_guard<std::mutex> lock(globalFunctionsMutex_);
    globalFunctions_[functionName] = std::move(callback);

    SCE_LOG_DEBUG("JSEngine: Registered global function: {}", functionName);
    return true;
}

void JSEngine::queueInternalEvent(const std::string &sessionId, const std::string &eventName) {
    std::lock_guard<std::mutex> lock(internalEventQueuesMutex_);

    // Create queue for session if it doesn't exist
    if (internalEventQueues_.find(sessionId) == internalEventQueues_.end()) {
        internalEventQueues_[sessionId] = InternalEventQueue{};
    }

    std::lock_guard<std::mutex> queueLock(*internalEventQueues_[sessionId].mutex);
    internalEventQueues_[sessionId].events.push(eventName);

    SCE_LOG_DEBUG("JSEngine: Queued internal event '{}' for session '{}'", eventName, sessionId);
}

void JSEngine::setStateQueryCallback(StateQueryCallback callback, const std::string &sessionId) {
    std::lock_guard<std::mutex> lock(stateQueryCallbacksMutex_);
    if (callback) {
        stateQueryCallbacks_[sessionId] = callback;
        SCE_LOG_DEBUG("JSEngine: State query callback set for session: {}", sessionId);
    } else {
        auto it = stateQueryCallbacks_.find(sessionId);
        if (it != stateQueryCallbacks_.end()) {
            stateQueryCallbacks_.erase(it);
            SCE_LOG_DEBUG("JSEngine: State query callback removed for session: {}", sessionId);
        }
    }
}

JSContext *JSEngine::getContextForBinding(const std::string &sessionId) {
    std::lock_guard<std::mutex> lock(sessionsMutex_);
    SessionContext *session = getSession(sessionId);
    return session ? session->jsContext : nullptr;
}

// Static callback for bindNativeObject-created JS functions
static JSValue bindNativeObjectCallback(JSContext *ctx, [[maybe_unused]] JSValueConst this_val, int argc,
                                        JSValueConst *argv, [[maybe_unused]] int magic, JSValue *func_data) {
    // Retrieve the NativeMethod pointer stored as int64 in func_data[0]
    int64_t ptr = 0;
    JS_ToInt64(ctx, &ptr, func_data[0]);
    auto *method = reinterpret_cast<IScriptEngine::NativeMethod *>(ptr);
    if (!method) {
        return JS_ThrowTypeError(ctx, "Invalid native method binding");
    }

    // Convert JS arguments to ScriptValue vector
    std::vector<ScriptValue> args;
    args.reserve(argc);
    for (int i = 0; i < argc; i++) {
        if (JS_IsBool(argv[i])) {
            args.emplace_back(static_cast<bool>(JS_ToBool(ctx, argv[i])));
        } else if (JS_IsString(argv[i])) {
            // Taken with its length, as `JSEngine::quickJSToJSValue` takes a
            // text: a U+0000 it holds is a character of it, not its end.
            size_t length = 0;
            const char *str = JS_ToCStringLen(ctx, &length, argv[i]);
            args.emplace_back(str ? std::string(str, length) : std::string());
            JS_FreeCString(ctx, str);
        } else if (JS_IsNumber(argv[i])) {
            double dVal = 0;
            JS_ToFloat64(ctx, &dVal, argv[i]);
            // Distinguish integer vs float
            auto iVal = static_cast<int64_t>(dVal);
            if (static_cast<double>(iVal) == dVal && !std::isinf(dVal) && !std::isnan(dVal)) {
                args.emplace_back(iVal);
            } else {
                args.emplace_back(dVal);
            }
        } else if (JS_IsNull(argv[i])) {
            args.emplace_back(ScriptNull{});
        } else {
            args.emplace_back(ScriptUndefined{});
        }
    }

    // Call the native method
    ScriptValue result = (*method)(args);

    // Convert ScriptValue result back to JSValue
    return std::visit(
        [ctx](auto &&v) -> JSValue {
            using VT = std::decay_t<decltype(v)>;
            if constexpr (std::is_same_v<VT, bool>) {
                return JS_NewBool(ctx, v);
            } else if constexpr (std::is_same_v<VT, int64_t>) {
                return JS_NewInt64(ctx, v);
            } else if constexpr (std::is_same_v<VT, double>) {
                return JS_NewFloat64(ctx, v);
            } else if constexpr (std::is_same_v<VT, std::string>) {
                return JS_NewStringLen(ctx, v.data(), v.size());
            } else if constexpr (std::is_same_v<VT, ScriptNull>) {
                return JS_NULL;
            } else {
                return JS_UNDEFINED;
            }
        },
        result);
}

bool JSEngine::bindNativeObject(const std::string &sessionId, const std::string &objectName,
                                const std::vector<std::pair<std::string, NativeMethod>> &methods) {
    std::lock_guard<std::mutex> lock(sessionsMutex_);
    SessionContext *session = getSession(sessionId);
    if (!session || !session->jsContext) {
        SCE_LOG_ERROR("JSEngine::bindNativeObject: Session '{}' not found", sessionId);
        return false;
    }

    JSContext *ctx = session->jsContext;
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue obj = JS_NewObject(ctx);

    if (JS_IsException(obj)) {
        SCE_LOG_ERROR("JSEngine::bindNativeObject: Failed to create object '{}' in session '{}'", objectName,
                      sessionId);
        JS_FreeValue(ctx, global);
        return false;
    }

    for (const auto &[methodName, method] : methods) {
        // Store method with session ownership for lifetime management
        auto methodPtr = std::make_unique<NativeMethod>(method);
        NativeMethod *rawPtr = methodPtr.get();
        session->boundMethods.push_back(std::move(methodPtr));

        // Create JS function wrapping the NativeMethod via func_data pointer
        JSValue ptrVal = JS_NewInt64(ctx, reinterpret_cast<int64_t>(rawPtr));
        JSValue func = JS_NewCFunctionData(ctx, bindNativeObjectCallback, 0, 0, 1, &ptrVal);
        JS_FreeValue(ctx, ptrVal);

        if (JS_IsException(func)) {
            SCE_LOG_ERROR("JSEngine::bindNativeObject: Failed to create function for method '{}' in session '{}'",
                          methodName, sessionId);
            JS_FreeValue(ctx, obj);
            JS_FreeValue(ctx, global);
            return false;
        }

        JS_SetPropertyStr(ctx, obj, methodName.c_str(), func);
    }

    JS_SetPropertyStr(ctx, global, objectName.c_str(), obj);
    JS_FreeValue(ctx, global);

    SCE_LOG_DEBUG("JSEngine::bindNativeObject: Bound object '{}' with {} methods in session '{}'", objectName,
                  methods.size(), sessionId);
    return true;
}

// ===================================================================
// INTEGRATED RESULT PROCESSING IMPLEMENTATION
// ===================================================================

bool JSEngine::resultToBool(const ScriptResult &result) {
    return ScriptResultUtils::resultToBool(result);
}

std::string JSEngine::resultToString(const ScriptResult &result, const std::string &sessionId,
                                     const std::string &originalExpression) {
    return ScriptResultUtils::resultToString(result, &JSEngine::instance(), sessionId, originalExpression);
}

std::vector<std::string> JSEngine::resultToStringArray(const ScriptResult &result, const std::string &sessionId) {
    return ScriptResultUtils::resultToStringArray(result, &JSEngine::instance(), sessionId, "");
}

std::vector<std::string> JSEngine::resultToStringArray(const ScriptResult &result, const std::string &sessionId,
                                                       const std::string &originalExpression) {
    return ScriptResultUtils::resultToStringArray(result, &JSEngine::instance(), sessionId, originalExpression);
}

void JSEngine::requireSuccess(const ScriptResult &result, const std::string &operation) {
    ScriptResultUtils::requireSuccess(result, operation);
}

bool JSEngine::isSuccess(const ScriptResult &result) noexcept {
    return ScriptResultUtils::isSuccess(result);
}

bool JSEngine::hasVariable(const std::string &sessionId, const std::string &variableName) const {
    // §scxml-4.6: Check if variable exists in session scope
    std::string checkExpr;
    auto dotPos = variableName.find('.');
    if (dotPos != std::string::npos) {
        // Dotted path (e.g., "obj.nested.value") — build 'in' operator chain:
        //   'obj' in this && 'nested' in obj && 'value' in obj.nested
        // This correctly distinguishes "property doesn't exist" from "property is undefined".
        std::string root = variableName.substr(0, dotPos);
        checkExpr = "'" + root + "' in this";
        size_t segStart = dotPos + 1;
        while (segStart < variableName.size()) {
            size_t nextDot = variableName.find('.', segStart);
            std::string segment = (nextDot != std::string::npos) ? variableName.substr(segStart, nextDot - segStart)
                                                                 : variableName.substr(segStart);
            std::string parent = variableName.substr(0, segStart - 1);
            checkExpr += " && '" + segment + "' in " + parent;
            segStart = (nextDot != std::string::npos) ? nextDot + 1 : variableName.size();
        }
    } else {
        checkExpr = "'" + variableName + "' in this";
    }
    auto result = const_cast<JSEngine *>(this)->evaluateExpression(sessionId, checkExpr).get();
    if (result.isSuccess() && std::holds_alternative<bool>(result.getInternalValue())) {
        return std::get<bool>(result.getInternalValue());
    }
    return false;
}

// === Invoke Session Management Implementation ===

void JSEngine::initializeEventRaiserService() {
    try {
        auto registry = std::make_shared<EventRaiserRegistry>();
        EventRaiserService::initialize(registry);
        SCE_LOG_DEBUG("JSEngine: EventRaiserService initialized with dependency injection");
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("JSEngine: Failed to initialize EventRaiserService: {}", e.what());
        throw;
    }
}

std::shared_ptr<IEventRaiserRegistry> JSEngine::getEventRaiserRegistry() {
    // Delegate to EventRaiserService for consistency
    try {
        return EventRaiserService::getInstance().getRegistry();
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("JSEngine: Failed to get EventRaiserRegistry: {}", e.what());
        // Fallback to static creation for backward compatibility
        static std::shared_ptr<IEventRaiserRegistry> fallbackRegistry = std::make_shared<EventRaiserRegistry>();
        return fallbackRegistry;
    }
}

void JSEngine::clearEventRaiserRegistry() {
    // Check if EventRaiserService is initialized before accessing
    // Prevents "Not initialized" exception during cleanup when tests are skipped
    if (!EventRaiserService::isInitialized()) {
        SCE_LOG_DEBUG("JSEngine: EventRaiserService not initialized, skipping registry clear");
        return;
    }

    try {
        EventRaiserService::getInstance().clearAll();
        SCE_LOG_DEBUG("JSEngine: EventRaiser registry cleared via EventRaiserService");
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("JSEngine: Failed to clear EventRaiser registry: {}", e.what());
        // Fallback to old method for backward compatibility
        auto registry = getEventRaiserRegistry();
        if (registry) {
            auto concreteRegistry = std::dynamic_pointer_cast<EventRaiserRegistry>(registry);
            if (concreteRegistry) {
                concreteRegistry->clear();
                SCE_LOG_DEBUG("JSEngine: EventRaiser registry cleared using fallback method");
            }
        }
    }
}

// JSEngine internal functions are implemented in JSEngineImpl.cpp

}  // namespace SCE
