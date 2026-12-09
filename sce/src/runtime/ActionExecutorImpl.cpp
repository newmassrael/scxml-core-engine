// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "runtime/ActionExecutorImpl.h"
#include "actions/AssignAction.h"
#include "actions/CancelAction.h"
#include "actions/ForeachAction.h"
#include "actions/IfAction.h"
#include "actions/LogAction.h"
#include "actions/NativeAction.h"
#include "actions/RaiseAction.h"
#include "actions/ScriptAction.h"
#include "actions/SendAction.h"
#include "common/AssignHelper.h"
#include "common/AssignmentExecutionHelper.h"
#include "common/DataModelInitHelper.h"
#include "common/DoneDataHelper.h"
#include "common/EventMetadataHelper.h"
#include "common/EventTypeHelper.h"
#include "common/ForeachValidator.h"
#include "common/GuardHelper.h"
#include "common/IOProcessorHelper.h"
#include "common/LogToLogger.h"
#include "common/NamelistHelper.h"
#include "common/SCXMLConstants.h"
#include "common/SendHelper.h"
#include "common/SendSchedulingHelper.h"
#include "common/StringUtils.h"
#include "common/UniqueIdGenerator.h"
#include "core/ForeachHelper.h"
#include "events/DueActionTarget.h"
#include "events/EventDescriptor.h"
#include "events/EventDispatcherImpl.h"
#include "events/EventRaiserService.h"
#include "events/EventTargetFactoryImpl.h"
#include "events/HeldUntilItsTurnTarget.h"
#include "events/UndeliveredSendReport.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/TypeRegistry.h"

#include "events/IEventDispatcher.h"
#include "events/InvokeEventTarget.h"
#include "events/ParentEventTarget.h"
#include "runtime/ExecutionContextImpl.h"
#include "runtime/INativeActionHost.h"
#include "scripting/ScriptResultUtils.h"
#include "scripting/SessionRegistry.h"
#include <atomic>
#include <cassert>
#include <chrono>
#include <cstdint>
#include <regex>
#include <sstream>

namespace SCE {

ActionExecutorImpl::ActionExecutorImpl(const std::string &sessionId, IScriptEngine &scriptEngine,
                                       std::shared_ptr<IEventDispatcher> eventDispatcher)
    : scriptEngine_(scriptEngine), sessionId_(sessionId), eventDispatcher_(std::move(eventDispatcher)) {
    // EventRaiser will be injected via setEventRaiser() following dependency injection pattern
    SCE_LOG_DEBUG("ActionExecutorImpl created for session: {} at address: {}", sessionId_, static_cast<void *>(this));
}

ActionExecutorImpl::~ActionExecutorImpl() {
    // Unregister from SessionRegistry EventDispatcher registry for proper cleanup (RAII)
    if (eventDispatcher_) {
        try {
            SessionRegistry::instance().unregisterEventDispatcher(sessionId_);
            SCE_LOG_DEBUG("ActionExecutorImpl: Unregistered EventDispatcher for session: {} during destruction",
                          sessionId_);
        } catch (const std::exception &e) {
            SCE_LOG_WARN("ActionExecutorImpl: Failed to unregister EventDispatcher during destruction: {}", e.what());
        }
    }
    SCE_LOG_DEBUG("ActionExecutorImpl destroyed for session: {}", sessionId_);
}

bool ActionExecutorImpl::executeScript(const std::string &script) {
    if (script.empty()) {
        SCE_LOG_WARN("Attempted to execute empty script");
        return true;  // Empty script is considered successful
    }

    if (!isSessionReady()) {
        SCE_LOG_ERROR("Session {} not ready for script execution", sessionId_);
        return false;
    }

    try {
        // Ensure current event is available in JavaScript context
        ensureCurrentEventSet();

        auto result = scriptEngine_.executeScript(sessionId_, script).get();

        if (!result.isSuccess()) {
            // §scxml-5.8: a script that fails raises error.execution; returning
            // false ends the block (§scxml-4.9).
            handleJSError("script execution", "Script execution failed");
            if (eventRaiser_ && eventRaiser_->isReady()) {
                eventRaiser_->raiseError(Common::ErrorReason::ScriptFailed, "<script> failed to execute");
            }
            return false;
        }

        SCE_LOG_DEBUG("Script executed successfully in session {}", sessionId_);
        return true;

    } catch (const std::exception &e) {
        handleJSError("script execution", e.what());
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ScriptFailed, "<script> failed to execute");
        }
        return false;
    }
}

bool ActionExecutorImpl::assignVariable(const std::string &location, const std::string &expr) {
    return assignVariable(location, ScriptSource(expr), AssignedValue::Expression);
}

bool ActionExecutorImpl::assignVariable(const std::string &location, const ScriptSource &given, AssignedValue kind) {
    // §scxml-5.4: Empty location check (shared with AOT via AssignHelper)
    // ARCHITECTURE.md: Zero Duplication - Use shared AssignHelper for cross-engine consistency
    if (!AssignHelper::isValidLocation(location)) {
        SCE_LOG_ERROR("W3C SCXML 5.4/B.2: {}", AssignHelper::getInvalidLocationErrorMessage(location));
        // §scxml-5.4: Raise error.execution for invalid location
        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::LocationInvalid,
                                     AssignHelper::getInvalidLocationErrorMessage(location));
        }
        return false;
    }

    // §scxml-B-2-4: any ECMAScript left-hand-side expression is a legal location, so
    // member and index paths reach the script engine intact.
    // §scxml-B-2-7: <assign> replaces the existing value at 'location' with the result
    // of 'expr', and queues error.execution when it cannot (e.g. a read-only target).
    // Implementation-specific: Variable name format validation (Interpreter engine only)
    // Checks regex pattern for valid variable identifiers (not shared with AOT)
    if (!isValidLocation(location)) {
        SCE_LOG_ERROR("Invalid variable location: {}", location);
        // §scxml-5.4: Raise error.execution for invalid location
        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::LocationInvalid, "Invalid assignment location: " + location);
        }
        return false;
    }

    if (!isSessionReady()) {
        SCE_LOG_ERROR("Session {} not ready for variable assignment", sessionId_);
        // §scxml-5.9: Raise error.execution for session not ready
        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::AssignmentFailed, "Session not ready for assignment");
        }
        return false;
    }

    try {
        // §scxml-5.4: in-line children specify the value 'expr' would have,
        // read as every in-line value is read — the expression's value when
        // they are one, their space-normalized text otherwise (the reading
        // sce-build's `to_*_assign_content` gives the generated machines).
        // Read once, after the location is accepted, and assigned as the
        // literal of that value, so the assignment evaluates nothing the
        // author wrote a second time.
        const ScriptSource expr = kind == AssignedValue::InlineContent
                                      ? DataModelInitHelper::inlineContentValueLiteral(scriptEngine_, sessionId_, given)
                                      : given;

        // Transform numeric variable names to JavaScript-compatible identifiers
        std::string jsLocation = transformVariableName(location);

        // ARCHITECTURE.md: Zero Duplication - Use shared AssignmentExecutionHelper
        // §scxml-5.4: the engine runs the assignment itself, so the value is
        // never read out of the data model and written back; the read-only
        // §scxml-5.10 locations were refused above, before anything ran.
        bool success = AssignmentExecutionHelper::executeAssignment(
            scriptEngine_, sessionId_, jsLocation, expr, [this, &location, &expr](const std::string &error) {
                handleJSError("assignment execution", error);
                // §scxml-5.9.3: the value expression did not return a legal data
                // value, so error.execution goes on the internal queue
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::AssignmentFailed,
                                             "Assignment failed - location: " + location + ", expr: " + expr.source());
                }
            });

        if (!success) {
            return false;
        }

        SCE_LOG_DEBUG("Variable assigned: {} = {} (JS: {})", location, expr.source(), jsLocation);
        return true;

    } catch (const std::exception &e) {
        handleJSError("variable assignment", e.what());
        // §scxml-5.9.3: an expression that threw returned no legal data value
        // either, and the same error is owed
        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::AssignmentFailed,
                                     std::string("Assignment exception: ") + e.what());
        }
        return false;
    }
}

std::string ActionExecutorImpl::evaluateExpression(const std::string &expression) {
    if (expression.empty()) {
        SCE_LOG_DEBUG("Empty expression, returning empty string");
        return "";
    }

    SCE_LOG_DEBUG("Evaluating expression: '{}'", expression);

    // CRITICAL: Check session ready state first - return empty string if session not ready
    // This ensures backward compatibility and matches expected behavior in tests
    if (!isSessionReady()) {
        SCE_LOG_DEBUG("Session not ready, returning empty string for expression: '{}'", expression);
        return "";
    }

    // SCXML compliance: Try JavaScript evaluation first (most accurate approach)
    // This follows W3C SCXML specification delegating expression evaluation to native data model
    // §scxml-5.9.4: SCE takes the runtime option — an ill-formed or illegally-valued
    // expression is not rejected at load time, it raises the error at the point where
    // the expression is evaluated.
    std::string jsResult;
    if (tryJavaScriptEvaluation(expression, jsResult)) {
        SCE_LOG_DEBUG("JavaScript evaluation succeeded: '{}' -> '{}'", expression, jsResult);
        return jsResult;
    }

    // §scxml-6.2: If JavaScript evaluation fails (e.g., undefined variable in namelist),
    // throw exception to propagate error up the call stack (test 553)
    // This ensures send actions with invalid namelist are properly aborted
    SCE_LOG_ERROR("JavaScript evaluation failed for expression: '{}'", expression);
    throw std::runtime_error("Failed to evaluate expression: " + expression);
}

void ActionExecutorImpl::log(const std::string &level, const std::string &message) {
    // §scxml-4.7.3: how the message is surfaced is platform-dependent, so it is routed
    // to the host logger and left with no effect on document interpretation.
    // Map SCXML log levels to our logging system
    if (level == "error") {
        SCE_LOG_ERROR("SCXML: {}", message);
    } else if (level == "warn") {
        SCE_LOG_WARN("SCXML: {}", message);
    } else if (level == "debug") {
        SCE_LOG_DEBUG("SCXML: {}", message);
    } else {
        SCE_LOG_INFO("SCXML: {}", message);
    }
}

bool ActionExecutorImpl::tryJavaScriptEvaluation(const std::string &expression, std::string &result) const {
    // Early return if session not ready - avoid unnecessary operations
    if (!isSessionReady()) {
        SCE_LOG_DEBUG("Session not ready for expression: '{}'", expression);
        return false;
    }

    try {
        // SCXML Compliance: Ensure _event variable is available for expressions
        // This is safe to call multiple times due to internal state checking
        const_cast<ActionExecutorImpl *>(this)->ensureCurrentEventSet();

        SCE_LOG_DEBUG("Attempting JavaScript evaluation: '{}'", expression);

        // IMPORTANT: Do NOT transform variable names here
        // TXMLConverter already transforms numeric IDs to varN format:
        //   - conf:location="1" -> location="var1"
        //   - conf:namelist="1" -> namelist="var1"
        //   - conf:expr="1" -> expr="1" (literal number, NOT variable reference)
        // Transforming again would incorrectly convert literal "1" to "var1"
        std::string jsExpression = expression;

        // Perform JavaScript evaluation using the engine
        auto jsResult = scriptEngine_.evaluateExpression(sessionId_, jsExpression).get();

        if (!jsResult.isSuccess()) {
            SCE_LOG_DEBUG("JavaScript evaluation failed for '{}': not a "
                          "valid expression or runtime error",
                          expression);
            return false;
        }

        // Convert JavaScript result to string using the integrated API
        result = ScriptResultUtils::resultToString(jsResult, &scriptEngine_, sessionId_, jsExpression);
        SCE_LOG_DEBUG("JavaScript evaluation successful: '{}' -> '{}' (JS: '{}')", expression, result, jsExpression);
        return true;

    } catch (const std::exception &e) {
        SCE_LOG_DEBUG("Exception during JavaScript evaluation: '{}', error: {}", expression, e.what());
        return false;
    } catch (...) {
        SCE_LOG_ERROR("Unknown exception during JavaScript evaluation: '{}'", expression);
        return false;
    }
}

std::string ActionExecutorImpl::interpretAsLiteral(const std::string &value) const {
    SCE_LOG_DEBUG("Processing literal value: '{}'", value);

    // Handle quoted string literals according to SCXML specification
    if (value.length() >= 2) {
        char first = value.front();
        char last = value.back();

        // Check for matching quotes (double or single)
        if ((first == '"' && last == '"') || (first == '\'' && last == '\'')) {
            std::string unquoted = value.substr(1, value.length() - 2);
            SCE_LOG_DEBUG("Unquoted string literal: '{}' -> '{}'", value, unquoted);
            return unquoted;
        }
    }

    // For all other values, return as-is (numbers, booleans, identifiers, etc.)
    // SCXML Specification: If a value cannot be evaluated as an expression,
    // it should be treated as a literal value
    SCE_LOG_DEBUG("Returning literal as-is: '{}'", value);
    return value;
}

bool ActionExecutorImpl::hasVariable(const std::string &location) {
    if (location.empty() || !isSessionReady()) {
        return false;
    }

    try {
        // Transform numeric variable names to JavaScript-compatible identifiers
        std::string jsLocation = transformVariableName(location);

        // W3C SCXML Compliance: Use engine's native hasVariable for reliable cross-engine support
        return scriptEngine_.hasVariable(sessionId_, jsLocation);

    } catch (const std::exception &e) {
        SCE_LOG_DEBUG("Error checking variable existence: {}", e.what());
        return false;
    }
}

std::string ActionExecutorImpl::getSessionId() const {
    return sessionId_;
}

void ActionExecutorImpl::setEventRaiser(std::shared_ptr<IEventRaiser> eventRaiser) {
    SCE_LOG_DEBUG("ActionExecutorImpl: Setting EventRaiser - eventRaiser is: {}", eventRaiser ? "VALID" : "NULL");
    eventRaiser_ = eventRaiser;

    // Use centralized EventRaiserService to eliminate code duplication
    if (eventRaiser) {
        if (EventRaiserService::getInstance().registerEventRaiser(sessionId_, eventRaiser)) {
            SCE_LOG_DEBUG("ActionExecutorImpl: EventRaiser automatically registered via Service for session: {}",
                          sessionId_);
        } else {
            SCE_LOG_DEBUG("ActionExecutorImpl: EventRaiser already registered for session: {}", sessionId_);
        }
    }
}

void ActionExecutorImpl::setCurrentEvent(const EventMetadata &metadata) {
    // §scxml-5.10: Set all event metadata fields
    currentEventName_ = metadata.name;
    currentEventData_ = metadata.data;
    currentSendId_ = metadata.sendId;
    currentInvokeId_ = metadata.invokeId;
    currentOrigin_ = metadata.origin;
    currentSender_ = metadata.sender;
    currentTypedData_ = metadata.typedData;

    // §scxml-5.10.1: Auto-detect event type if not provided
    // ARCHITECTURE.md: Zero Duplication - Uses EventTypeHelper for Single Source of Truth
    if (metadata.type.empty()) {
        // Default to false for isExternal since explicit type will be set by EventRaiser if needed
        currentEventType_ = EventTypeHelper::classifyEventType(metadata.name, false);
    } else {
        currentEventType_ = metadata.type;
    }

    // Update _event variable in JavaScript context
    ensureCurrentEventSet();
}

EventMetadata ActionExecutorImpl::getCurrentEvent() const {
    return EventMetadata(currentEventName_, currentEventData_, currentEventType_, currentSendId_, currentInvokeId_,
                         currentOrigin_, currentSender_);
}

void ActionExecutorImpl::clearCurrentEvent() {
    currentEventName_.clear();
    currentEventData_.clear();
    currentSendId_.clear();
    currentInvokeId_.clear();
    currentOrigin_.reset();
    currentEventType_.clear();
    currentSender_.clear();

    // Clear _event variable in JavaScript context by setting null event
    if (isSessionReady()) {
        try {
            std::shared_ptr<Event> nullEvent;
            auto result = scriptEngine_.setCurrentEvent(sessionId_, nullEvent).get();
            if (!result.status.isSuccess()) {
                SCE_LOG_DEBUG("Failed to clear current event");
            }
        } catch (const std::exception &e) {
            SCE_LOG_DEBUG("Error clearing current event: {}", e.what());
        }
    }
}

bool ActionExecutorImpl::isSessionReady() const {
    // W3C SCXML: Check if script engine session is available without blocking
    try {
        bool hasSessionResult = scriptEngine_.hasSession(sessionId_);
        SCE_LOG_DEBUG("ActionExecutorImpl: hasSession({}) returned: {}", sessionId_, hasSessionResult);
        return hasSessionResult;
    } catch (const std::exception &e) {
        SCE_LOG_WARN("Script engine not available for session check: {}", e.what());
        return false;
    }
}

void ActionExecutorImpl::setEventDispatcher(std::shared_ptr<IEventDispatcher> eventDispatcher) {
    // §scxml-6.2: Unregister old EventDispatcher if one exists
    if (eventDispatcher_) {
        try {
            SessionRegistry::instance().unregisterEventDispatcher(sessionId_);
            SCE_LOG_DEBUG("ActionExecutorImpl: Unregistered previous EventDispatcher for session: {}", sessionId_);
        } catch (const std::exception &e) {
            SCE_LOG_WARN("ActionExecutorImpl: Failed to unregister previous EventDispatcher: {}", e.what());
        }
    }

    // Store new EventDispatcher
    eventDispatcher_ = std::move(eventDispatcher);

    // §scxml-6.2: Register new EventDispatcher with SessionRegistry for automatic delayed event cancellation
    if (eventDispatcher_) {
        try {
            SessionRegistry::instance().registerEventDispatcher(sessionId_, eventDispatcher_);
            SCE_LOG_DEBUG("ActionExecutorImpl: Registered EventDispatcher for session: {}", sessionId_);
        } catch (const std::exception &e) {
            SCE_LOG_ERROR("ActionExecutorImpl: Failed to register EventDispatcher: {}", e.what());
        }
    }

    SCE_LOG_DEBUG("ActionExecutorImpl: Event dispatcher set for session: {}", sessionId_);
}

bool ActionExecutorImpl::isAddressedSessionReachable(const std::string &target) const {
    // ARCHITECTURE.md Zero Duplication: the spellings are SendHelper's, read
    // by the one reading every engine shares (docs/adr/0214, the amendment of
    // 2026-12-09); this asks only whether what they name is reached now: this
    // session, its parent, or a running child (§scxml-C-1).
    if (const std::optional<SendHelper::SendTarget> session = SendHelper::classifySessionTarget(target, sessionId_)) {
        return session->kind == SendHelper::SendTarget::Kind::SelfExternal ||
               (session->kind == SendHelper::SendTarget::Kind::Session &&
                EventTargetFactoryImpl::reachesSession(session->id, sessionId_));
    }
    if (SendHelper::isChildInvokeTarget(target)) {
        return !SessionRegistry::instance().getInvokeSessionId(sessionId_, SendHelper::extractInvokeId(target)).empty();
    }
    // §scxml-C-1: `#_parent`, written or evaluated, names the session that
    // invoked this one, and a session its host started has none. Judged here,
    // with the others, so the error ends the block (4.9) instead of arriving
    // from the dispatcher after the rest of the block has run.
    if (target == "#_parent") {
        return !SessionRegistry::instance().getParentSessionId(sessionId_).empty();
    }
    return true;
}

bool ActionExecutorImpl::isValidLocation(const std::string &location) const {
    if (location.empty()) {
        return false;
    }

    // Allow simple variable names and dot notation paths
    // This is a basic validation - could be enhanced
    // SCXML W3C Compliance: Support numeric data model IDs like "1", "2", "3"
    std::regex locationPattern("^([a-zA-Z_][a-zA-Z0-9_]*|[0-9]+)(\\.[a-zA-Z_][a-zA-Z0-9_]*)*$");
    return std::regex_match(location, locationPattern);
}

std::string ActionExecutorImpl::transformVariableName(const std::string &name) const {
    // Transform numeric variable names to valid JavaScript identifiers
    // "1" -> "var1", "2" -> "var2", etc.
    if (std::regex_match(name, std::regex("^\\d+$"))) {
        return "var" + name;
    }
    return name;
}

void ActionExecutorImpl::handleJSError(const std::string &operation, const std::string &errorMessage) const {
    SCE_LOG_ERROR("JavaScript {} failed in session {}: {}", operation, sessionId_, errorMessage);
}

bool ActionExecutorImpl::ensureCurrentEventSet() {
    if (!isSessionReady()) {
        return false;
    }

    try {
        // _event should only be updated during event processing
        // For assign actions, we should not update _event as it's not related to current event context
        // This prevents violating the read-only _event specification during variable assignments

        // Skip _event update during assign actions - only update when processing actual events
        if (currentEventName_.empty()) {
            SCE_LOG_DEBUG("Skipping _event update - no current event in context");
            return true;
        }

        // Create Event object and use setCurrentEvent API
        // §scxml-5.10: Use the event type set by setCurrentEvent()
        // This is separate from originType - eventType is "internal", "platform", or "external"
        // while originType is the processor URI
        std::string eventType = currentEventType_.empty() ? "internal" : currentEventType_;

        auto event = std::make_shared<Event>(currentEventName_, eventType);

        if (!currentEventData_.empty()) {
            // Set raw JSON data for the new architecture
            event->setRawJsonData(currentEventData_);
        }

        // §scxml-5.10: Set typed event data if available (engine-agnostic, avoids JSON round-trip)
        if (currentTypedData_.has_value()) {
            event->setTypedData(currentTypedData_.value());
        }

        // §scxml-5.10: Set event metadata using EventMetadataHelper (Single Source of Truth)
        // ARCHITECTURE.md: Zero Duplication Principle - shared logic with AOT engine
        //
        // §scxml-C-1: `_event.origin` is the sender's published `_ioprocessors`
        // location. The processor that delivered the event wrote it, with its
        // type, as one pair where it built the event (docs/adr/0090), so it is
        // bound here as it is — both fields empty for an event with none — and
        // nothing converts a session id at this boundary.
        SCE::Common::EventMetadataHelper::setEventMetadata(*event,
                                                           currentOrigin_,   // origin and origintype (test253, 336)
                                                           currentSendId_,   // sendId (test332)
                                                           currentInvokeId_  // invokeId (test338)
        );

        auto result = scriptEngine_.setCurrentEvent(sessionId_, event).get();
        // §scxml-B-2-8-1: the Interpreter records which rung the payload got,
        // so a host driving it can ask the same question the AOT engines
        // answer — see `IActionExecutor::lastPayloadReading`.
        lastPayloadReading_ = result.reading;
        return result.status.isSuccess();

    } catch (const std::exception &e) {
        SCE_LOG_DEBUG("Error setting current event: {}", e.what());
        return false;
    }
}

// High-level action execution methods (Command pattern)

bool ActionExecutorImpl::executeScriptAction(const ScriptAction &action) {
    SCE_LOG_DEBUG("Executing script action: {}", action.getId());
    return executeScript(action.getContent());
}

bool ActionExecutorImpl::executeAssignAction(const AssignAction &action) {
    SCE_LOG_DEBUG("Executing assign action: {}", action.getId());
    if (action.hasInlineContent()) {
        // The Interpreter parses SCXML at run time, so the children are the
        // author's own text; no build step could have lowered them.
        return assignVariable(action.getLocation(), ScriptSource::ecmascript(action.getInlineContent()),
                              AssignedValue::InlineContent);
    }
    return assignVariable(action.getLocation(), action.getExpr());
}

bool ActionExecutorImpl::executeLogAction(const LogAction &action) {
    // §scxml-4.7.1: <log> lets an application emit a logging or debug message.
    SCE_LOG_DEBUG("Executing log action: {}", action.getId());

    try {
        // §scxml-4.7.1: the message is the label, then the value `expr` returns,
        // as the generated engines write it: "<label>: <value>", the value alone
        // with no label, and the label alone with no expr. The value is what the
        // expression returned, the empty text included (undefined and null read
        // as empty, ScriptResultUtils::scalarText). Logging the expression's own
        // source in its place made two expressions that both yield nothing read
        // as two different values, which is what W3C test 307 compares.
        std::string message = action.getLabel();
        if (!action.getExpr().empty()) {
            const std::string value = evaluateExpression(action.getExpr());
            message = message.empty() ? value : message + ": " + value;
        }

        // Log with specified level
        std::string level = action.getLevel().empty() ? "info" : action.getLevel();
        log(level, message);

        return true;
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Failed to execute log action: {}", e.what());

        // §scxml-5.9: Raise error.execution event for expression evaluation failure
        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                     std::string("Log action failed: ") + e.what());
        }

        return false;
    }
}

bool ActionExecutorImpl::executeRaiseAction(const RaiseAction &action) {
    SCE_LOG_DEBUG("ActionExecutorImpl: Executing raise action: {} with event: '{}'", action.getId(), action.getEvent());

    if (action.getEvent().empty()) {
        SCE_LOG_ERROR("Raise action has empty event name");
        return false;
    }

    try {
        // Evaluate data expression if provided
        std::string eventData;
        if (!action.getData().empty()) {
            eventData = evaluateExpression(action.getData());
            if (eventData.empty()) {
                SCE_LOG_WARN("Raise action data expression evaluated to empty: {}", action.getData());
                eventData = action.getData();  // Fallback to raw data
            }
        }

        SCE_LOG_DEBUG("ActionExecutorImpl: Calling raiseEvent with event: '{}', data: '{}', EventRaiser instance: {}",
                      action.getEvent(), eventData, (void *)eventRaiser_.get());
        if (!eventRaiser_) {
            SCE_LOG_ERROR("ActionExecutorImpl: EventRaiser not available - incomplete setup");
            return false;
        }
        // §scxml-4.2.2: the generated event goes to the rear of this session's
        // internal event queue, never straight to the front.
        bool result = eventRaiser_->raiseEvent(action.getEvent(), eventData);
        SCE_LOG_DEBUG("ActionExecutorImpl: eventRaiser returned: {}", result);
        return result;
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Failed to execute raise action: {}", e.what());
        return false;
    }
}

bool ActionExecutorImpl::executeIfAction(const IfAction &action) {
    SCE_LOG_DEBUG("Executing if action: {}", action.getId());

    try {
        const auto &branches = action.getBranches();
        if (branches.empty()) {
            SCE_LOG_WARN("If action has no branches");
            return true;  // Empty if is valid but does nothing
        }

        // §scxml-4.3.2: execute the first partition in document order whose defining
        // tag has a 'cond' that evaluates to true; <else> defines an unconditional one.
        // §scxml-5.9.1: a cond that cannot be evaluated counts as false, so the
        // selection goes on; the <if> is then the element whose processing raised,
        // and §scxml-4.9 ends its block once the selection is done.
        bool condFailed = false;
        for (const auto &branch : branches) {
            bool shouldExecute = false;

            if (branch.isElseBranch) {
                // Else branch - always execute
                shouldExecute = true;
                SCE_LOG_DEBUG("Executing else branch");
            } else if (!branch.condition.empty()) {
                const auto value = evaluateConditionReportingFailure(branch.condition);
                condFailed = condFailed || !value.has_value();
                shouldExecute = value.value_or(false);
                SCE_LOG_DEBUG("Condition '{}' evaluated to: {}", branch.condition, shouldExecute);
            } else {
                SCE_LOG_WARN("Branch has empty condition and is not else branch");
                continue;
            }

            if (shouldExecute) {
                // Create execution context for nested actions
                auto sharedThis = std::shared_ptr<IActionExecutor>(this, [](IActionExecutor *) {});
                ExecutionContextImpl context(sharedThis, sessionId_);

                for (const auto &branchAction : branch.actions) {
                    if (branchAction && !branchAction->execute(context)) {
                        // §scxml-4.9: the element raised its error; the rest of the
                        // branch does not run, and returning false ends the block
                        // that contains this <if>.
                        SCE_LOG_DEBUG("Action in if branch failed; the block ends");
                        return false;
                    }
                }
                return !condFailed;  // Stop after first matching branch
            }
        }

        // No branch matched
        SCE_LOG_DEBUG("No branch condition matched in if action");
        return !condFailed;
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Failed to execute if action: {}", e.what());
        return false;
    }
}

bool ActionExecutorImpl::evaluateCondition(const std::string &condition) {
    return evaluateConditionReportingFailure(condition).value_or(false);
}

std::optional<bool> ActionExecutorImpl::evaluateConditionReportingFailure(const std::string &condition) {
    // §scxml-5.9: Conditional expressions in <if> elements
    // ARCHITECTURE.md: Zero Duplication - Use shared GuardHelper for conditional evaluation
    if (condition.empty()) {
        return true;  // Empty condition is always true
    }

    auto result = GuardHelper::evaluateGuard(scriptEngine_, sessionId_, condition);

    if (!result.has_value()) {
        // §scxml-5.9: Evaluation failed → raise error.execution AND return false
        SCE_LOG_ERROR("W3C SCXML 5.9: Guard evaluation failed: '{}'", condition);

        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed, "Guard evaluation failed: " + condition);
        }
        return std::nullopt;
    }

    return *result;
}

bool ActionExecutorImpl::executeSendAction(const SendAction &action) {
    SCE_LOG_DEBUG("Executing send action: {}", action.getId());

    try {
        // CRITICAL: Complete ALL script engine operations first to avoid deadlock
        // Evaluate all expressions before calling EventDispatcher

        // §scxml-5.10 & 6.2.4: Generate and store sendid BEFORE validation
        //
        // IMPORTANT DESIGN DECISION: sendid generation moved before event/type validation
        // Rationale:
        //   1. §scxml-5.10 requirement: error.execution events from failed sends
        //      MUST include the sendid field (test 332)
        //   2. §scxml-6.2.3 requirement: idlocation variable must be set even
        //      when send fails (test 332: compares idlocation sendid == _event.sendid)
        //   3. If we generate sendid AFTER validation, failed sends cannot include
        //      sendid in error events or idlocation variables
        //
        // This ordering ensures proper W3C compliance while maintaining the ability
        // to include sendid in all error scenarios.
        std::string sendId;
        if (!action.getSendId().empty()) {
            sendId = action.getSendId();
        } else {
            // Generate unique sendid as required by SCXML specification
            sendId = generateUniqueSendId();
        }

        // §scxml-6.2: a written delay must be the CSS2 time the clause names
        // (ARCHITECTURE.md, "Durations"). It is known before anything is
        // evaluated, so a send whose delay is not one ends here with the
        // argument error — error.execution with the send id, nothing stored,
        // nothing delivered, and the block ends (§scxml-4.9) — as on every
        // generated engine, where the build decided the same fact.
        if (!action.getDelay().empty() && !SendSchedulingHelper::parseDelayString(action.getDelay())) {
            SCE_LOG_ERROR("ActionExecutorImpl: <send> delay '{}' is not a CSS2 time", action.getDelay());
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::SendDelayInvalid, "<send> delay is not a CSS2 time",
                                         sendId);
            }
            return false;
        }

        // §scxml-6.2.4: Store sendid in idlocation variable if specified
        // This happens BEFORE validation so the variable is set even if send fails.
        // It is the assignment <assign> makes, so a member path lands; a location
        // that cannot take the id has raised error.execution, and the message is
        // discarded (§scxml-5.9.2). The id is quoted by the helper generated
        // machines use, so the two engines store the same literal.
        if (!action.getIdLocation().empty()) {
            if (!assignVariable(action.getIdLocation(),
                                ScriptSource::stringLiteral(sendId, ScriptLanguage::ECMAScript).text())) {
                return false;
            }
            SCE_LOG_DEBUG("ActionExecutorImpl: Stored sendid '{}' in variable '{}'", sendId, action.getIdLocation());
        }

        // §scxml-6.2 (test 174): Evaluate type or typeexpr for send action
        std::string sendType = action.getType();
        if (sendType.empty() && !action.getTypeExpr().empty()) {
            // §scxml-6.2: typeexpr uses current datamodel value (not initial value)
            sendType = evaluateExpression(action.getTypeExpr());
            SCE_LOG_DEBUG("ActionExecutorImpl: Evaluated typeexpr '{}' to type: '{}'", action.getTypeExpr(), sendType);
        }
        // §scxml-6.2: a processor's alias is read as its type URI where the type
        // is resolved, so the type the event is delivered under — its
        // `_event.origintype` — is never the author's spelling (docs/adr/0090).
        sendType = IOProcessorHelper::canonicalProcessorType(sendType);

        // §scxml-C-2 (test 577): Check if this is HTTP event processor (needed for validation)
        bool isHttpEventProcessor = (sendType.find("BasicHTTPEventProcessor") != std::string::npos ||
                                     sendType == "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor");

        // Determine event name
        std::string eventName;
        if (!action.getEvent().empty()) {
            eventName = action.getEvent();
        } else if (!action.getEventExpr().empty()) {
            eventName = evaluateExpression(action.getEventExpr());
            if (eventName.empty()) {
                SCE_LOG_ERROR("Send action eventexpr evaluated to empty: {}", action.getEventExpr());
                // §scxml-5.10: Generate error.execution event with sendid for failed send
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                             "Send action eventexpr evaluated to empty: " + action.getEventExpr(),
                                             sendId);
                }
                return false;
            }
        } else {
            // §scxml-C-2: For HTTP event processors, event name is optional when content is provided
            // The content will be sent as the HTTP message body

            if (!isHttpEventProcessor) {
                // For non-HTTP processors, event name is required
                SCE_LOG_ERROR("Send action has no event or eventexpr");
                // §scxml-5.10: Generate error.execution event with sendid for failed send
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                             "Send action has no event or eventexpr", sendId);
                }
                return false;
            }
            // For HTTP processors, leave eventName empty - content will be sent as HTTP body
            SCE_LOG_DEBUG("ActionExecutorImpl: HTTP send without event name - content will be sent as HTTP body");
        }

        // Determine target with W3C SCXML type processing compliance
        std::string target = action.getTarget();
        if (target.empty() && !action.getTargetExpr().empty()) {
            target = evaluateExpression(action.getTargetExpr());
        }

        // §scxml-6.2.4 (tests 159, 194): a target value this processor does not
        // support raises error.execution — SendHelper::classifyTarget decides it,
        // for a written target and an evaluated targetexpr alike.
        std::string targetErrorMsg;
        if (!SendHelper::validateTarget(sendType, target, targetErrorMsg)) {
            SCE_LOG_ERROR("ActionExecutorImpl: {}", targetErrorMsg);
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::SendTargetInvalid, targetErrorMsg, sendId);
            }
            return false;
        }

        // §scxml-C-1 (test 496): Check for unreachable target using SendHelper (ARCHITECTURE.md Zero Duplication)
        // Note: Only applies when targetexpr is explicitly set, not for normal internal sends
        if (!action.getTargetExpr().empty() && SendHelper::isUnreachableTarget(target)) {
            SCE_LOG_ERROR("ActionExecutorImpl: Send target evaluation resulted in invalid target: '{}'", target);
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::TargetUnreachable,
                                         "Target session does not exist or is inaccessible: " + action.getTargetExpr(),
                                         sendId);
            }
            return false;
        }

        // §scxml-C-2 (test 577): Validate BasicHTTP send using SendHelper (Zero Duplication)
        std::string errorMsg;
        if (!SendHelper::validateBasicHttpSend(sendType, target, action.getTargetExpr(), errorMsg)) {
            SCE_LOG_ERROR("ActionExecutorImpl: {}", errorMsg);
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::HttpTargetInvalid, errorMsg, sendId);
            }
            return false;
        }

        // §scxml-6.2 (test 199): Validate send type using SendHelper (Zero Duplication)
        // ARCHITECTURE.md: Single Source of Truth - both Interpreter and AOT use SendHelper
        // The platform's processors answer first, then one the host registered
        // for the type (docs/adr/0084, D4), then nothing, which is the error.
        const bool platformServed = SendHelper::isSupportedSendType(sendType);
        const bool hostServed = !platformServed && hostEventProcessors_ &&
                                hostEventProcessors_->handlers.find(sendType) != hostEventProcessors_->handlers.end();
        if (!platformServed && !hostServed) {
            SCE_LOG_ERROR("ActionExecutorImpl: Unsupported send type: {}", sendType);
            // §scxml-5.10: Generate error.execution event with sendid for failed send
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::SendTypeUnsupported, "Unsupported send type: " + sendType,
                                         sendId);
            }
            return false;
        }

        // §scxml-6.2.4: All send actions without explicit target go to external queue
        // The type attribute doesn't affect queue routing - it's for event processor selection
        // Only explicit target="#_internal" goes to internal queue
        if (target.empty()) {
            // W3C SCXML: send with no target → external queue (regardless of type)
            SCE_LOG_DEBUG(
                "ActionExecutorImpl: [W3C193 DEBUG] Send event '{}' with type '{}' → external queue (no target "
                "specified)",
                action.getEvent(), action.getType());
        } else {
            SCE_LOG_DEBUG("ActionExecutorImpl: [W3C193 DEBUG] Send event '{}' with type '{}' → target '{}' specified",
                          action.getEvent(), action.getType(), target);
        }

        // Evaluate data if provided
        std::string eventData;
        if (!action.getData().empty()) {
            eventData = evaluateExpression(action.getData());
        }

        // §scxml-C-1: Build event data from namelist and params (Test 354, 178)
        // §scxml-6.2.6: the message body is authored one of two mutually exclusive
        // ways — 'event' with 'namelist' and <param> children, or a single <content>
        // child — and the interpreter forwards it to the target without altering it.
        // W3C SCXML: Supports duplicate param names - all values must be included (Test 178)
        std::map<std::string, std::vector<std::string>> evaluatedParams;
        std::map<std::string, std::vector<ScriptValue>> typedParams;

        // Step 1: Evaluate namelist variables using NamelistHelper (Zero Duplication Principle)
        const std::string &namelist = action.getNamelist();
        if (!namelist.empty()) {
            SCE_LOG_DEBUG("ActionExecutorImpl: Evaluating namelist: '{}'", namelist);

            bool success = NamelistHelper::evaluateNamelist(
                scriptEngine_, sessionId_, namelist, evaluatedParams,
                [this, &sendId](const std::string &errorMsg) {
                    SCE_LOG_ERROR("ActionExecutorImpl: {}", errorMsg);
                    // §scxml-6.2: If evaluation of send's arguments
                    // produces an error, the Processor MUST discard the
                    // message without attempting to deliver it (test 553)
                    if (eventRaiser_) {
                        eventRaiser_->raiseError(Common::ErrorReason::LocationInvalid, errorMsg, sendId);
                    }
                },
                &typedParams);

            if (!success) {
                return false;
            }

            SCE_LOG_DEBUG("ActionExecutorImpl: Namelist evaluation complete");
        }

        // Step 2: Evaluate param elements (W3C SCXML Test 186, 354)
        // Note: params can override namelist values (evaluated after namelist)
        const auto &params = action.getParamsWithExpr();
        // §scxml-4.9: a <param> that could not be read raised an error while
        // this element was processed, so once the message has gone the block
        // stops — the `false` this is returned as below.
        bool aParamFailed = false;
        if (!params.empty()) {
            SCE_LOG_DEBUG("ActionExecutorImpl: Evaluating {} param elements", params.size());

            size_t paramCount = 0;
            for (const auto &param : params) {
                paramCount++;
                // §scxml-5.7.1: a <param> carries 'expr' or 'location'; the
                // value of the named location is what the send carries, so
                // SendParam::valueExpr() picks whichever the document wrote.
                const std::string &paramValueExpr = param.valueExpr();
                // §scxml-5.7.1: an empty location names no location in the
                // data model, so it is the same failure as one that names a
                // missing one — reported, and the pair left out.
                if (paramValueExpr.empty()) {
                    SCE_LOG_ERROR("ActionExecutorImpl: <send> <param name='{}'> names no location", param.name);
                    if (eventRaiser_) {
                        eventRaiser_->raiseError(Common::ErrorReason::LocationInvalid,
                                                 "<send> <param name='" + param.name + "'> names no location");
                    }
                    aParamFailed = true;
                    continue;
                }
                try {
                    // Evaluate and preserve both string (for JSON serialization) and ScriptValue (for typed pipeline)
                    auto evalResult = scriptEngine_.evaluateExpression(sessionId_, paramValueExpr).get();
                    // §scxml-5.7.1: an expression that will not evaluate costs
                    // the document two things — the pair is left out AND the
                    // failure is reported. Pushing the failed reading under the
                    // param's name was the opposite of "ignore the name and
                    // value": a receiver asking whether the field arrived was
                    // told yes, and nothing on any queue said otherwise. The
                    // message itself still goes: the "discard the message" rule
                    // in the <send> section governs that element's own
                    // arguments, and W3C test343 is the fixture that separates
                    // the two — an illegal <param> raises the error AND the
                    // event still arrives, carrying empty data.
                    if (!evalResult.isSuccess()) {
                        SCE_LOG_ERROR("ActionExecutorImpl: Failed to evaluate param '{}' expr '{}'", param.name,
                                      paramValueExpr);
                        if (eventRaiser_) {
                            eventRaiser_->raiseError(param.expr.empty() ? Common::ErrorReason::LocationInvalid
                                                                        : Common::ErrorReason::ExpressionFailed,
                                                     "<send> <param name='" + param.name +
                                                         "'> expr failed to evaluate");
                        }
                        aParamFailed = true;
                        continue;
                    }
                    std::string paramValue =
                        ScriptResultUtils::resultToString(evalResult, &scriptEngine_, sessionId_, paramValueExpr);
                    evaluatedParams[param.name].push_back(
                        paramValue);  // W3C SCXML: Support duplicate param names (Test 178)
                    // Preserve ScriptValue for engine-agnostic typed data pipeline
                    typedParams[param.name].push_back(evalResult.getInternalValue());
                    SCE_LOG_DEBUG("ActionExecutorImpl: Param[{}] {}={} (expr: '{}')", paramCount, param.name,
                                  paramValue, paramValueExpr);
                } catch (const std::exception &e) {
                    SCE_LOG_ERROR("ActionExecutorImpl: Failed to evaluate param '{}' expr '{}': {}", param.name,
                                  paramValueExpr, e.what());
                    // §scxml-5.7.1: a throwing engine is the same failure as a
                    // result that reports one — same two halves, same answer.
                    if (eventRaiser_) {
                        eventRaiser_->raiseError(param.expr.empty() ? Common::ErrorReason::LocationInvalid
                                                                    : Common::ErrorReason::ExpressionFailed,
                                                 "<send> <param name='" + param.name + "'> expr failed to evaluate");
                    }
                    aParamFailed = true;
                }
            }

            SCE_LOG_DEBUG("ActionExecutorImpl: Param evaluation complete: {} params processed", paramCount);
        }

        // §scxml-5.6.2: a <content expr> is evaluated now, with the rest of
        // the send, and its result is the output of <content> — the event's
        // data. "If the evaluation of 'expr' produces an error, the Processor
        // MUST place error.execution in the internal event queue and use the
        // empty string as the value of the <content> element": the clause
        // names the value the content takes, so the message still goes,
        // carrying "", and — like a failing <param> — the error ends the block
        // once it has (§scxml-4.9). The expression used to be parsed and never
        // read, so the event arrived with no data at all.
        bool contentFailed = false;
        std::string contentData = action.getContent();
        if (!action.getContentExpr().empty()) {
            DoneDataHelper::evaluateContent(scriptEngine_, sessionId_, ScriptSource(action.getContentExpr()),
                                            contentData, [this, &contentFailed](const std::string &msg) {
                                                SCE_LOG_ERROR("ActionExecutorImpl: <send> contentexpr: {}", msg);
                                                if (eventRaiser_) {
                                                    eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                                                             "<send> contentexpr failed to evaluate");
                                                }
                                                contentFailed = true;
                                            });
            if (contentFailed) {
                // The empty STRING, as JSON, so it arrives as '' rather than
                // as no data.
                contentData = "\"\"";
            }
        } else if (!action.getContent().empty()) {
            // §scxml-5.6.2: with no 'expr' the children are the output of
            // <content>, and the event's data is what they read as — the one
            // reading every generated machine's send gives them where it is
            // built, so `<content>'v'</content>` arrives as `v` from either
            // engine. An XML document travels as written, and the DOM node
            // is built where `_event.data` is bound. The null data model has
            // no expressions, so it reads none in the text, which is then the
            // space-normalized string: the same reading, not a second one.
            const DataModelInitHelper::ExpressionReading readExpression =
                action.isContentUnderNullDatamodel()
                    ? DataModelInitHelper::nullDataModelExpressionReading()
                    : DataModelInitHelper::engineExpressionReading(scriptEngine_, sessionId_);
            contentData = DataModelInitHelper::inlineContentEventData(readExpression,
                                                                      ScriptSource::ecmascript(action.getContent()));
        }
        // §scxml-C-2: a BasicHTTP message's body is the <content> as written,
        // the text the generated engine posts too; its data reading above is
        // what a session receiving the event is handed.
        const std::string contentBody = action.getContentExpr().empty() ? action.getContent() : contentData;

        // §scxml-6.2: the value of delayexpr must be the CSS2 time the clause
        // names too. One that is not — a bare number included — is an
        // argument that cannot be evaluated: error.execution with the send
        // id, the message discarded rather than scheduled under some default
        // wait, and the block ends (§scxml-4.9). An expression that throws
        // reaches the catch below. A static delay was judged above. The
        // schedulers count microseconds, the precision a delay is read to, so
        // the delay waits its own count (ARCHITECTURE.md, "Durations").
        std::chrono::microseconds delay{0};
        if (!action.getDelay().empty()) {
            delay = *SendSchedulingHelper::parseDelayString(action.getDelay());
        } else if (!action.getDelayExpr().empty()) {
            const std::string delayStr = evaluateExpression(action.getDelayExpr());
            const auto parsed = SendSchedulingHelper::parseDelayString(delayStr);
            if (!parsed) {
                SCE_LOG_ERROR("ActionExecutorImpl: <send> delayexpr value '{}' is not a CSS2 time", delayStr);
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::SendDelayInvalid,
                                             "<send> delayexpr is not a CSS2 time", sendId);
                }
                return false;
            }
            delay = *parsed;
        }

        // ALL script engine operations complete - now safe to call EventDispatcher

        if (hostServed) {
            // docs/adr/0084, D4: the processor takes the whole send, and its target
            // is the processor's to read, so no session is looked up for it. What it
            // is handed is the request core/HostProcessor.h defines, field for field,
            // from this evaluation of the element: the pairs as the text and the
            // `_event.data` a local delivery of this send would carry, and the
            // invokeid of the event being processed now.
            HostSendRequest request;
            request.processorType = sendType;
            request.eventName = eventName;
            request.target = target;
            request.content = action.getContent();
            request.params = evaluatedParams;
            request.sendId = sendId;
            EventDescriptor delivery;
            delivery.data = eventData;
            delivery.params = evaluatedParams;
            delivery.typedParams = typedParams;
            delivery.content = contentData;
            request.eventData = delivery.payload();
            request.invokeId = currentInvokeId_;
            if (!performHostServedSend(request, delay) && eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::SendDelayInvalid,
                                         "<send type='" + sendType + "' delay> could not wait on a scheduler", sendId);
                return false;
            }
            return !aParamFailed && !contentFailed;
        }

        // §scxml-C-1 + 6.4: a target naming a session or an invocation that
        // is not there is decided here, when the send is, as every generated
        // engine decides it — error.communication, nothing delivered, and the
        // error ends the block (§scxml-4.9). Left to the dispatcher, the
        // same error arrived after the rest of the block had already run.
        if (!isAddressedSessionReachable(target)) {
            SCE_LOG_ERROR("ActionExecutorImpl: <send> target '{}' names a session this processor cannot reach", target);
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::TargetUnreachable,
                                         "<send target='" + target + "'> names a session this processor cannot reach",
                                         sendId);
            }
            return false;
        }

        if (eventDispatcher_) {
            SCE_LOG_DEBUG("ActionExecutorImpl: Using event dispatcher for send action");

            // Create event descriptor
            EventDescriptor event;
            event.eventName = eventName;
            event.target = target;
            event.data = eventData;
            event.delay = delay;
            event.sendId = sendId;
            event.sessionId = sessionId_;     // §scxml-6.2: Track session for delayed event cancellation
            event.params = evaluatedParams;   // W3C SCXML compliant: params evaluated at send time
            event.typedParams = typedParams;  // Engine-agnostic typed params (avoids JSON round-trip)
            // §scxml-C-2: Set content for HTTP body
            // §scxml-5.6: <content> is the container whose data is handed to the
            // external service named by the send target: the body a BasicHTTP
            // message posts, and the data any other target's session receives.
            event.content = isHttpEventProcessor ? contentBody : contentData;
            // §scxml-5.10: Set event type for origintype field (test 253, 331, 352, 372)
            event.type = sendType.empty() ? Constants::SCXML_EVENT_PROCESSOR_TYPE : sendType;

            // [EVENT ROUTING] Log parent→child and child→parent event sending
            if (target.find("#_invoked") != std::string::npos || target.find("#_parent") != std::string::npos) {
                SCE_LOG_INFO("[EVENT ROUTING] Session '{}' sending event '{}' to target '{}' with data '{}'",
                             sessionId_, eventName, target, eventData);
            }

            // A delayed send comes due the delay after the instant the turn opened
            // at, not after this statement (docs/adr/0172, D3): the time the host
            // took to reach it reaches no deadline, so two sends of one turn come
            // due in the order of their delays. Named on the clock of the scheduler
            // the dispatcher arms it on, the one the turn's reading was taken off.
            if (delay.count() > 0) {
                if (const auto dispatcher = std::dynamic_pointer_cast<EventDispatcherImpl>(eventDispatcher_)) {
                    event.dueAt = dueInTurn(delay, dispatcher->getScheduler());
                }
            }

            // Send via dispatcher (handles both immediate and delayed events)
            auto resultFuture = eventDispatcher_->sendEvent(event);

            // §scxml-6.2: Fire-and-forget send semantics with proper resource cleanup
            // CRITICAL: Must call get() to ensure thread cleanup and prevent WASM memory leak
            // The sendId is already set immediately by EventSchedulerImpl, so this won't block
            try {
                SCE_LOG_INFO("ActionExecutorImpl: BEFORE future.get() - event: '{}'", eventName);

                auto result = resultFuture.get();

                SCE_LOG_INFO("ActionExecutorImpl: AFTER future.get() - event: '{}', success: {}", eventName,
                             result.isSuccess);

                if (result.isSuccess) {
                    SCE_LOG_DEBUG("ActionExecutorImpl: Send action queued successfully for event: {} (sendId: {})",
                                  eventName, result.sendId);
                } else {
                    SCE_LOG_WARN("ActionExecutorImpl: Send action failed: {}", result.errorMessage);
                    // §scxml-C-1: a send naming a session that does not exist
                    // or is inaccessible MUST put error.communication on the
                    // sending session's internal queue, and a target that was
                    // found and could not be reached (a refused connection, a
                    // timeout) is a send the processor was unable to dispatch,
                    // which is the same error. This used to map the missing
                    // target alone, and a BasicHTTP POST that never reached its
                    // server was dropped with nothing raised. A Mesh peer with
                    // no router registered is the host's configuration fault
                    // (SCE_MESH.md, Errors): error.execution, as every other
                    // backend raises it. One reading of why a send failed for
                    // this and the delayed delivery (UndeliveredSendReport.h).
                    const auto reason = errorReasonForFailedSend(result.errorType);
                    if (reason && eventRaiser_) {
                        eventRaiser_->raiseError(*reason, result.errorMessage, sendId);
                    }
                }
            } catch (const std::exception &e) {
                SCE_LOG_ERROR("ActionExecutorImpl: Exception while getting send result: {}", e.what());
            }

            // SCXML 6.2.4: "Fire and forget" semantics - event is queued regardless of delivery status
            return !aParamFailed && !contentFailed;
        } else {
            // SCXML 3.12.1: Generate error.execution event instead of throwing
            SCE_LOG_ERROR("ActionExecutorImpl: EventDispatcher not available for send action - generating error event");

            // §scxml-5.10: Generate error.execution event with sendid for failed send
            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::ProcessorUnregistered,
                                         "EventDispatcher not available for send action", sendId);
            }

            // SCXML send actions should follow fire-and-forget - infrastructure failures don't affect action success
            return !aParamFailed && !contentFailed;  // Fire and forget semantics
        }

    } catch (const std::exception &e) {
        // §scxml-6.2: an argument of <send> that could not be evaluated
        // (eventexpr, targetexpr, typeexpr, delayexpr, ...) raises
        // error.execution and the message is discarded; returning false ends
        // the block (§scxml-4.9).
        SCE_LOG_ERROR("Failed to execute send action: {}", e.what());
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed, "<send> argument failed to evaluate");
        }
        return false;
    }
}

bool ActionExecutorImpl::executeCancelAction(const CancelAction &action) {
    SCE_LOG_DEBUG("Executing cancel action: {} in session: '{}'", action.getId(), sessionId_);

    try {
        // Determine sendId to cancel
        std::string sendId;
        if (!action.getSendId().empty()) {
            sendId = action.getSendId();
        } else if (!action.getSendIdExpr().empty()) {
            // A sendidexpr that fails throws, and is reported below. One that
            // yields the empty string names no pending send, and cancelling a
            // send that does not exist is not an error.
            sendId = evaluateExpression(action.getSendIdExpr());
        } else {
            SCE_LOG_ERROR("Cancel action has no sendid or sendidexpr");
            return false;
        }

        // SCXML Event System: Use event dispatcher if available
        if (eventDispatcher_) {
            SCE_LOG_DEBUG("ActionExecutorImpl: Using event dispatcher for cancel action - sendId: '{}', session: '{}'",
                          sendId, sessionId_);

            bool cancelled = eventDispatcher_->cancelEvent(sendId, sessionId_);
            // docs/adr/0172, D3: a send its scheduler released while a turn ran, held
            // for the next turn, has not been delivered either, and is cancelled too.
            if (const auto raiser = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_)) {
                cancelled = raiser->cancelHeld(sendId) || cancelled;
            }
            if (cancelled) {
                SCE_LOG_INFO("ActionExecutorImpl: Successfully cancelled event with sendId: {}", sendId);
                return true;
            } else {
                SCE_LOG_INFO("ActionExecutorImpl: Event with sendId '{}' not found or already executed", sendId);
                // W3C SCXML: Cancelling non-existent events is not an error
                return true;
            }
        } else {
            // Fallback to basic event raising behavior
            SCE_LOG_INFO("Cancel action for sendId: {} (no event dispatcher available - no-op)", sendId);
            // Without a dispatcher, we can't cancel anything, but this is not an error
            return true;
        }

    } catch (const std::exception &e) {
        // §scxml-5.9: a sendidexpr that fails raises error.execution; returning
        // false ends the block (§scxml-4.9).
        SCE_LOG_ERROR("Failed to execute cancel action: {}", e.what());
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed, "<cancel> sendidexpr failed to evaluate");
        }
        return false;
    }
}

void ActionExecutorImpl::setNativeActionHost(std::shared_ptr<INativeActionHost> host) {
    nativeActionHost_ = std::move(host);
}

void ActionExecutorImpl::setHostEventProcessors(std::shared_ptr<const TreeEventProcessors> processors) {
    hostEventProcessors_ = std::move(processors);
}

bool ActionExecutorImpl::performHostServedSend(const HostSendRequest &request, std::chrono::microseconds delay) {
    // docs/adr/0084, D4: the act is the registered processor's, and what it
    // answers arrives from outside the machine, on the external queue, in the
    // order the processor wrote it (HostSendHandler).
    const std::shared_ptr<const TreeEventProcessors> processors = hostEventProcessors_;
    const std::shared_ptr<IEventRaiser> raiser = eventRaiser_;
    const auto perform = [processors, raiser](const HostSendRequest &sent) {
        if (!processors) {
            SCE_LOG_ERROR("ActionExecutorImpl: no processor registry for <send type='{}'>", sent.processorType);
            return;
        }
        const auto handler = processors->handlers.find(sent.processorType);
        if (handler == processors->handlers.end()) {
            SCE_LOG_ERROR("ActionExecutorImpl: no processor is registered for <send type='{}'>", sent.processorType);
            return;
        }
        for (const auto &reply : handler->second(sent)) {
            if (!reply.eventName.empty() && raiser) {
                // docs/adr/0090: the reply carries the pair the host named for
                // it, or none, as on the generated engine.
                Core::EventMetadata replied(reply.eventName, reply.eventData);
                replied.origin = reply.origin;
                raiser->raiseExternalEvent(replied);
            }
        }
    };

    // A delay is the send's, not the processor's: zero is no deferral.
    if (delay.count() <= 0) {
        perform(request);
        return true;
    }

    // Armed on the scheduler `<cancel>` asks (the dispatcher's), under the send's
    // id and this session, so a `<cancel>` of the id reaches it as it reaches any
    // delayed send, and the session's end discards it.
    const std::shared_ptr<IEventScheduler> scheduler = delayScheduler();
    if (!scheduler) {
        SCE_LOG_ERROR("ActionExecutorImpl: <send type='{}' delay> has no scheduler to wait on", request.processorType);
        return false;
    }
    EventDescriptor entry;
    entry.eventName = request.eventName;
    entry.target = request.target;
    entry.type = request.processorType;
    entry.sendId = request.sendId;
    entry.sessionId = sessionId_;
    entry.delay = delay;
    entry.params = request.params;
    // Due the delay after the instant the turn opened at, as every delayed send of
    // the turn is (docs/adr/0172, D3).
    entry.dueAt = dueInTurn(delay, scheduler);
    // Performed in a turn of this session whose reading is past the moment it came
    // due, as every delayed send of it is (docs/adr/0172, D3).
    auto target = std::make_shared<HeldUntilItsTurnTarget>(
        std::make_shared<DueActionTarget>("host-processor", [perform, request] { perform(request); }), eventRaiser_);
    try {
        (void)scheduler->scheduleEvent(entry, delay, target, request.sendId, sessionId_).get();
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("ActionExecutorImpl: <send type='{}' delay> could not be armed: {}", request.processorType,
                      e.what());
        return false;
    }
    return true;
}

std::shared_ptr<IEventScheduler> ActionExecutorImpl::delayScheduler() const {
    std::shared_ptr<IEventScheduler> scheduler;
    if (const auto dispatcher = std::dynamic_pointer_cast<EventDispatcherImpl>(eventDispatcher_)) {
        scheduler = dispatcher->getScheduler();
    }
    if (!scheduler && eventRaiser_) {
        scheduler = eventRaiser_->getScheduler();
    }
    return scheduler;
}

namespace {

/// docs/adr/0172, D2 and D3: the global a turn's sample is written into, and the one
/// a document that takes a sample declares its inputs in. The lowering spells them
/// the same (sce-build/src/forge/static_js.rs, `turn_sample!` and `TURN_INPUTS`).
constexpr const char *TURN_SAMPLE = "$SceTurn";
constexpr const char *TURN_INPUTS = "$SceTurnInputs";

}  // namespace

void ActionExecutorImpl::readTurnSampleDeclaration() {
    turnInputs_.reset();
    // A document that declares no sample has no such global, which is the answer
    // for every document but a lowered one that reads an input or the instant.
    const auto declared = scriptEngine_.getVariable(sessionId_, TURN_INPUTS).get();
    if (!declared.isSuccess()) {
        return;
    }
    const ScriptValue &value = declared.getInternalValue();
    if (std::holds_alternative<ScriptUndefined>(value) || std::holds_alternative<ScriptNull>(value)) {
        return;
    }
    const auto names = declared.getArray();
    if (!names) {
        SCE_LOG_ERROR("ActionExecutorImpl: {} of session '{}' is not the list of the document's inputs: it "
                      "takes no turn's sample",
                      TURN_INPUTS, sessionId_);
        return;
    }
    std::vector<std::string> inputs;
    inputs.reserve(names->elements.size());
    for (const auto &name : names->elements) {
        const auto *text = std::get_if<std::string>(&name);
        if (!text) {
            SCE_LOG_ERROR("ActionExecutorImpl: {} of session '{}' names an input by no text: it takes no turn's "
                          "sample",
                          TURN_INPUTS, sessionId_);
            return;
        }
        inputs.push_back(*text);
    }
    turnInputs_ = std::move(inputs);
}

std::optional<int64_t> ActionExecutorImpl::turnReadingOn(const std::shared_ptr<IEventScheduler> &scheduler) const {
    if (!turnNowUs_ || !scheduler || scheduler != turnClock_) {
        return std::nullopt;
    }
    return turnNowUs_;
}

std::optional<int64_t> ActionExecutorImpl::clockReading() const {
    const auto scheduler = delayScheduler();
    if (!scheduler) {
        return std::nullopt;
    }
    const auto reading = scheduler->now().count();
    return reading > 0 ? static_cast<int64_t>(reading) : 0;
}

std::optional<std::chrono::microseconds>
ActionExecutorImpl::dueInTurn(std::chrono::microseconds delay,
                              const std::shared_ptr<IEventScheduler> &scheduler) const {
    const auto reading = turnReadingOn(scheduler);
    if (!reading) {
        return std::nullopt;
    }
    return std::chrono::microseconds(*reading) + delay;
}

bool ActionExecutorImpl::openTurn() {
    // docs/adr/0172, D2 and D3: a turn reads its clock once, and is sampled once,
    // by the call that opens it.
    if (turnsOpen_++ > 0) {
        return false;
    }
    // The reading every delay of the turn is counted from (`dueInTurn`), as a
    // generated engine's turn reads its clock once: read per statement, a host
    // descheduled between two `<send delay>`s of one `<onentry>` gave the later
    // send the earlier deadline, and they came due in the order the host's
    // scheduler made rather than the order the document wrote.
    turnClock_ = delayScheduler();
    turnNowUs_ = clockReading();
    if (!turnInputs_) {
        return true;
    }
    // D3: the instant is that reading, in the whole milliseconds the sample names
    // it in (rounded down, as every engine's is; docs/adr/0134); with no scheduler
    // no delay can be armed, and the reading is the clock's epoch.
    const int64_t nowMs = turnNowUs_.value_or(0) / 1000;
    // D2 and D4: what the host holds for each input, asked by name once. One it
    // answers none for is left out of the sample, so a read of it fails.
    auto inputs = std::make_shared<ScriptObject>();
    for (const auto &name : *turnInputs_) {
        std::optional<ScriptValue> answer;
        if (nativeActionHost_) {
            answer = nativeActionHost_->inputValue(name);
        }
        if (answer) {
            inputs->properties[name] = *answer;
        } else {
            SCE_LOG_DEBUG("ActionExecutorImpl: the host of session '{}' holds no value of the input '{}'", sessionId_,
                          name);
        }
    }
    auto sample = std::make_shared<ScriptObject>();
    sample->properties["now_ms"] = ScriptValue{nowMs};
    sample->properties["inputs"] = ScriptValue{inputs};
    const auto written = scriptEngine_.setVariable(sessionId_, TURN_SAMPLE, ScriptValue{sample}).get();
    if (!written.isSuccess()) {
        SCE_LOG_ERROR("ActionExecutorImpl: the turn's sample of session '{}' was not written: {}", sessionId_,
                      written.getErrorMessage());
    }
    return true;
}

bool ActionExecutorImpl::closeTurn() {
    if (turnsOpen_ > 0 && --turnsOpen_ == 0) {
        turnNowUs_.reset();
        turnClock_.reset();
        return true;
    }
    return false;
}

bool ActionExecutorImpl::executeNativeAction(const NativeAction &action) {
    // §scxml-G-7: a custom action element names an operation the platform
    // performs. The host is the platform here, and an operation nobody performs
    // is not dropped: §scxml-6.4.1 gives an element the processor does not
    // implement `error.execution`, and the same rule applies to this one.
    SCE_LOG_DEBUG("Executing native action: {}", action.getOperation());

    // `code` is the record's reason (docs/adr/0106, #111): an argument that
    // does not evaluate is `expressionFailed`, one no host operation takes is
    // `paramUnfit`, and an operation no installed host performs is
    // `processorUnregistered`, the host's declared part never registered.
    auto fail = [&](Common::ErrorReason code, const std::string &reason) {
        SCE_LOG_ERROR("Native action '{}' failed: {}", action.getOperation(), reason);
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(code, "<sce:action name='" + action.getOperation() + "'>: " + reason);
        }
        return false;
    };

    if (!isSessionReady()) {
        return fail(Common::ErrorReason::ScriptFailed, "the session is not ready");
    }
    if (!nativeActionHost_) {
        return fail(Common::ErrorReason::ProcessorUnregistered, "no host is installed to perform it");
    }

    // Every argument is computed before the host is called: a value that cannot
    // be computed, or is no value a host operation takes, stops the action
    // before it happens, as an expression that fails stops an <assign>.
    std::vector<ScriptValue> values;
    values.reserve(action.getArguments().size());
    try {
        ensureCurrentEventSet();
        for (const auto &argument : action.getArguments()) {
            auto result = scriptEngine_.evaluateExpression(sessionId_, argument.expr).get();
            if (!result.isSuccess()) {
                return fail(Common::ErrorReason::ExpressionFailed,
                            "the argument `" + argument.expr + "` could not be evaluated: " + result.getErrorMessage());
            }
            const ScriptValue &value = result.getInternalValue();
            // `null` is the absent value of an argument declared `optional<T>`
            // (docs/adr/0055, step 10): the host is told it is absent, as a generated
            // host is handed its language's absent optional.
            const bool takenByAHost = std::holds_alternative<bool>(value) || std::holds_alternative<int64_t>(value) ||
                                      std::holds_alternative<double>(value) ||
                                      std::holds_alternative<std::string>(value) ||
                                      std::holds_alternative<ScriptNull>(value);
            if (!takenByAHost) {
                return fail(Common::ErrorReason::ParamUnfit,
                            "the argument `" + argument.expr +
                                "` is not a bool, a number, a string or null, which is what a host operation takes");
            }
            values.push_back(value);
        }
    } catch (const std::exception &e) {
        return fail(Common::ErrorReason::ExpressionFailed,
                    std::string("an argument could not be evaluated: ") + e.what());
    }

    if (!nativeActionHost_->performNativeAction(action.getOperation(), values)) {
        return fail(Common::ErrorReason::ProcessorUnregistered, "the host provides no such operation");
    }
    return true;
}

bool ActionExecutorImpl::executeForeachAction(const ForeachAction &action) {
    // §scxml-4.6.1: <foreach> walks a collection in the data model and runs the
    // actions it contains once for each item.
    SCE_LOG_DEBUG("Executing foreach action: {}", action.getId());

    if (!isSessionReady()) {
        SCE_LOG_ERROR("Session {} not ready for foreach action execution", sessionId_);
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ForeachInvalid, "Session not ready");
        }
        return false;
    }

    // Get array expression and item variable
    std::string arrayExpr = action.getArray();
    std::string itemVar = action.getItem();
    std::string indexVar = action.getIndex();

    // §scxml-4.6: Validate array and item attributes
    std::string validationError;
    if (!SCE::Validation::validateForeachAttributes(arrayExpr, itemVar, validationError)) {
        SCE_LOG_ERROR("Foreach validation failed: {}", validationError);
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ForeachInvalid, validationError);
        }
        return false;
    }

    // Transform numeric variable names for array expression
    std::string jsArrayExpr = transformVariableName(arrayExpr);

    // §scxml-4.6: Use ForeachHelper as Single Source of Truth
    // ARCHITECTURE.md: Zero Duplication Principle - shared logic between Interpreter and AOT engines
    Core::ForeachOutcome outcome = Core::ForeachHelper::executeForeachWithActions(
        scriptEngine_, sessionId_, jsArrayExpr, transformVariableName(itemVar),
        indexVar.empty() ? "" : transformVariableName(indexVar), [&](size_t i) -> bool {
            // Execute nested actions for this iteration
            auto sharedThis = std::shared_ptr<IActionExecutor>(this, [](IActionExecutor *) {});
            ExecutionContextImpl context(sharedThis, sessionId_);

            for (const auto &nestedAction : action.getIterationActions()) {
                if (nestedAction && !nestedAction->execute(context)) {
                    // §scxml-4.9: the element raised its own error; stopping here
                    // ends the iteration, and returning false below ends the block.
                    SCE_LOG_DEBUG("Action in foreach iteration {} failed; the block ends", i);
                    return false;
                }
            }
            return true;  // Continue to next iteration
        });

    // §scxml-4.6: only a collection the <foreach> could not walk is its own error.
    if (outcome == Core::ForeachOutcome::CollectionRejected) {
        SCE_LOG_ERROR("Foreach action execution failed for array expression: {}", arrayExpr);
        if (eventRaiser_ && eventRaiser_->isReady()) {
            eventRaiser_->raiseError(Common::ErrorReason::ForeachInvalid, "Foreach execution failed");
        }
    }

    return outcome == Core::ForeachOutcome::Completed;
}

bool ActionExecutorImpl::setLoopVariable(const std::string &varName, const std::string &value, size_t iteration) {
    // ARCHITECTURE.md: Logic Commonization - Use shared ForeachHelper
    // Single Source of Truth for foreach variable setting logic
    try {
        // Transform numeric variable names to JavaScript-compatible identifiers
        std::string jsVarName = transformVariableName(varName);

        // Use shared ForeachHelper logic (eliminates code duplication with AOT engine)
        bool success = SCE::Core::ForeachHelper::setLoopVariable(scriptEngine_, sessionId_, jsVarName, value);

        if (success) {
            SCE_LOG_DEBUG("Set foreach variable: {} = {} (JS: {}, iteration {})", varName, value, jsVarName, iteration);
        } else {
            SCE_LOG_ERROR("Failed to set foreach variable {} = {} at iteration {}", varName, value, iteration);
        }

        return success;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Exception setting foreach variable {} at iteration {}: {}", varName, iteration, e.what());
        return false;
    }
}

std::string ActionExecutorImpl::generateUniqueSendId() const {
    // REFACTOR: Use centralized UniqueIdGenerator instead of duplicate logic
    return UniqueIdGenerator::generateSendId();
}

}  // namespace SCE