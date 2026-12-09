// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "events/EventTargetFactoryImpl.h"
#include "common/LogToLogger.h"
#include "common/SendHelper.h"
#include "common/StringUtils.h"
#include "events/EventRaiserService.h"
#include "events/InternalEventTarget.h"
#include "events/InvokeEventTarget.h"
#include "events/ParentEventTarget.h"
#include "runtime/IEventRaiser.h"
#include "scripting/SessionRegistry.h"
#include <algorithm>
#include <optional>
#include <stdexcept>

#ifdef SCE_ENABLE_HTTP
#include "events/HttpEventTarget.h"
#endif

namespace SCE {

EventTargetFactoryImpl::EventTargetFactoryImpl(std::shared_ptr<IEventRaiser> eventRaiser)
    : eventRaiser_(std::move(eventRaiser)) {
    if (!eventRaiser_) {
        throw std::invalid_argument("EventTargetFactoryImpl requires a valid event raiser");
    }

    // Register internal target creator
    registerTargetType("internal",
                       [this](const std::string &targetUri) { return createInternalTarget(targetUri, ""); });

#ifdef SCE_ENABLE_HTTP
    // Register HTTP target creator (both native and WASM)
    // §scxml-C-2: BasicHTTP Event I/O Processor
    // Native: Uses cpp-httplib, WASM: Uses EmscriptenFetchClient
    registerTargetType("http", [](const std::string &targetUri) {
        SCE_LOG_DEBUG("EventTargetFactoryImpl: Creating HTTP target for URI: {}", targetUri);
        auto target = std::make_shared<HttpEventTarget>(targetUri);
        SCE_LOG_DEBUG("EventTargetFactoryImpl: HTTP target created successfully: {}", target->getDebugInfo());
        return target;
    });

    // Register HTTPS target creator (both native and WASM)
    registerTargetType("https", [](const std::string &targetUri) {
        SCE_LOG_DEBUG("EventTargetFactoryImpl: Creating HTTPS target for URI: {}", targetUri);
        auto target = std::make_shared<HttpEventTarget>(targetUri);
        SCE_LOG_DEBUG("EventTargetFactoryImpl: HTTPS target created successfully: {}", target->getDebugInfo());
        return target;
    });

#ifdef __EMSCRIPTEN__
    SCE_LOG_DEBUG("EventTargetFactoryImpl: Factory created with internal, HTTP, and HTTPS target support (WASM with "
                  "EmscriptenFetchClient)");
#else
    SCE_LOG_DEBUG("EventTargetFactoryImpl: Factory created with internal, HTTP, and HTTPS target support (Native with "
                  "cpp-httplib)");
#endif
#else
    SCE_LOG_DEBUG("EventTargetFactoryImpl: Factory created with internal target support (HTTP disabled)");
#endif
}

std::shared_ptr<IEventTarget> EventTargetFactoryImpl::createTarget(const std::string &targetUri,
                                                                   const std::string &sessionId) {
    if (targetUri.empty()) {
        // W3C SCXML compliance: Empty target means external queue (Test 189)
        SCE_LOG_DEBUG("EventTargetFactoryImpl: Empty target URI, creating external queue target");
        return createExternalTarget(sessionId);
    }

    // §scxml-C-1: Handle special internal target URI
    // ARCHITECTURE.md: Zero Duplication - use SendHelper (Single Source of Truth)
    if (SendHelper::isInternalTarget(targetUri)) {
        return createInternalTarget(targetUri, sessionId);
    }

    // Handle special parent target URI (#_parent)
    if (targetUri == "#_parent") {
        SCE_LOG_DEBUG("EventTargetFactoryImpl::createTarget() - Creating #_parent target");
        return createParentTarget(targetUri, sessionId);
    }

    // §scxml-C-1 (test 190, 350): `#_scxml_<sessionid>` addresses the session
    // with that id, and the location a session publishes in `_ioprocessors`
    // — the value `_event.origin` carries — is the other spelling of the same
    // address, or the receiver could not answer the sender. Both are read by
    // the one reading every engine shares (SendHelper::classifySessionTarget,
    // docs/adr/0214, the amendment of 2026-12-09): the sender's own id is its
    // own external queue, a location naming no session reaches no one, and
    // any other id is reached only when it is the sender's parent or a
    // running child of the sender (createSessionTarget).
    if (const std::optional<SendHelper::SendTarget> session = SendHelper::classifySessionTarget(targetUri, sessionId)) {
        switch (session->kind) {
        case SendHelper::SendTarget::Kind::SelfExternal:
            SCE_LOG_DEBUG("EventTargetFactoryImpl::createTarget() - session target '{}' → own external queue",
                          targetUri);
            return createExternalTarget(sessionId);
        case SendHelper::SendTarget::Kind::Session:
            SCE_LOG_DEBUG("EventTargetFactoryImpl::createTarget() - session target '{}' → session '{}'", targetUri,
                          session->id);
            return createSessionTarget(session->id, sessionId);
        default:
            SCE_LOG_ERROR("EventTargetFactoryImpl: '{}' names no session", targetUri);
            return nullptr;
        }
    }

    // §scxml-6.4 (test192): Handle child invoke target (#_<invokeid>)
    // ARCHITECTURE.md Zero Duplication: Uses SendHelper (Single Source of Truth)
    if (SendHelper::isChildInvokeTarget(targetUri)) {
        std::string invokeId = SendHelper::extractInvokeId(targetUri);
        SCE_LOG_DEBUG("EventTargetFactoryImpl::createTarget() - Creating invoke target for ID: {}", invokeId);
        return createInvokeTarget(invokeId, sessionId);
    }

    // SCE_MESH.md: `#<name>` addresses a Mesh peer, which this factory reaches only
    // through a router the host registered under SendHelper::MESH_TARGET_SCHEME.
    // With none the target is not created, and the dispatcher reports it as not
    // configured: it is no internal target, which is what an address with no
    // scheme falls to below, and a peer's event is not the sender's own.
    const bool meshPeer = SendHelper::isMeshTarget(targetUri);
    if (meshPeer && targetCreators_.find(SendHelper::MESH_TARGET_SCHEME) == targetCreators_.end()) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: no Mesh router is registered for target: {}", targetUri);
        return nullptr;
    }

    // Extract scheme and find appropriate creator
    std::string scheme = meshPeer ? std::string(SendHelper::MESH_TARGET_SCHEME) : extractScheme(targetUri);

    auto creatorIt = targetCreators_.find(scheme);
    if (creatorIt != targetCreators_.end()) {
        SCE_LOG_DEBUG("EventTargetFactoryImpl: Creating '{}' target for URI: {}", scheme, targetUri);

        try {
            auto target = creatorIt->second(targetUri);
            if (!target) {
                SCE_LOG_ERROR("EventTargetFactoryImpl: Target creator returned null for URI: {}", targetUri);
                return nullptr;
            }

            // Validate the created target
            auto errors = target->validate();
            if (!errors.empty()) {
                SCE_LOG_ERROR("EventTargetFactoryImpl: Target validation failed for URI '{}': {}", targetUri,
                              errors.front());
                return nullptr;
            }

            return target;

        } catch (const std::exception &e) {
            SCE_LOG_ERROR("EventTargetFactoryImpl: Error creating target for URI '{}': {}", targetUri, e.what());
            return nullptr;
        }
    }

    SCE_LOG_WARN("EventTargetFactoryImpl: No creator found for scheme '{}' in URI: {}", scheme, targetUri);
    return nullptr;
}

std::vector<std::string> EventTargetFactoryImpl::getSupportedSchemes() const {
    std::vector<std::string> schemes;
    schemes.reserve(targetCreators_.size() + 1);  // +1 for internal

    schemes.push_back("internal");  // Always supported

    for (const auto &pair : targetCreators_) {
        if (pair.first != "internal") {  // Avoid duplicating internal
            schemes.push_back(pair.first);
        }
    }

    return schemes;
}

void EventTargetFactoryImpl::registerTargetType(
    const std::string &scheme, std::function<std::shared_ptr<IEventTarget>(const std::string &)> creator) {
    if (scheme.empty()) {
        throw std::invalid_argument("Target scheme cannot be empty");
    }

    if (!creator) {
        throw std::invalid_argument("Target creator cannot be null");
    }

    SCE_LOG_DEBUG("EventTargetFactoryImpl: Registering target type for scheme: {}", scheme);
    targetCreators_[scheme] = creator;
}

bool EventTargetFactoryImpl::isSchemeSupported(const std::string &scheme) const {
    if (scheme.empty()) {
        return false;
    }

    if (scheme == "internal") {
        return true;  // Internal scheme always supported
    }

    return targetCreators_.find(scheme) != targetCreators_.end();
}

void EventTargetFactoryImpl::unregisterTargetCreator(const std::string &scheme) {
    if (scheme == "internal") {
        SCE_LOG_WARN("EventTargetFactoryImpl: Cannot unregister internal target creator");
        return;
    }

    auto removed = targetCreators_.erase(scheme);
    if (removed > 0) {
        SCE_LOG_DEBUG("EventTargetFactoryImpl: Unregistered target creator for scheme: {}", scheme);
    } else {
        SCE_LOG_DEBUG("EventTargetFactoryImpl: No target creator found for scheme: {}", scheme);
    }
}

std::shared_ptr<EventTargetFactoryImpl> EventTargetFactoryImpl::forChildSession(
    std::shared_ptr<IEventRaiser> childRaiser,
    std::function<std::shared_ptr<IEventTarget>(const std::string &)> meshTargets) const {
    auto child = std::make_shared<EventTargetFactoryImpl>(std::move(childRaiser));
    // The internal creator is the child factory's own, bound to the child's
    // raiser by its constructor; the Mesh one is never inherited.
    for (const auto &[scheme, creator] : targetCreators_) {
        if (scheme == "internal" || scheme == SendHelper::MESH_TARGET_SCHEME) {
            continue;
        }
        child->targetCreators_[scheme] = creator;
    }
    if (meshTargets) {
        child->targetCreators_[SendHelper::MESH_TARGET_SCHEME] = std::move(meshTargets);
    }
    return child;
}

std::string EventTargetFactoryImpl::extractScheme(const std::string &targetUri) const {
    if (targetUri.empty()) {
        return "internal";
    }

    // Handle special internal URI
    if (targetUri == "#_internal") {
        return "internal";
    }

    // Find scheme separator
    size_t colonPos = targetUri.find(':');
    if (colonPos == std::string::npos) {
        // No scheme specified, assume internal
        return "internal";
    }

    std::string scheme = targetUri.substr(0, colonPos);

    // Convert to lowercase for case-insensitive matching
    lowerAsciiInPlace(scheme);

    return scheme;
}

std::shared_ptr<IEventTarget> EventTargetFactoryImpl::createInternalTarget(const std::string &targetUri,
                                                                           const std::string &sessionId) {
    try {
        // Use session-specific EventRaiser if sessionId is provided
        std::shared_ptr<IEventRaiser> targetEventRaiser = eventRaiser_;  // Default fallback

        if (!sessionId.empty()) {
            SCE_LOG_DEBUG("EventTargetFactoryImpl: Looking up EventRaiser for sessionId='{}'", sessionId);

            auto sessionEventRaiser = EventRaiserService::getInstance().getEventRaiser(sessionId);
            if (sessionEventRaiser) {
                targetEventRaiser = sessionEventRaiser;
                SCE_LOG_DEBUG("EventTargetFactoryImpl: Found session-specific EventRaiser for session: '{}', ready={}",
                              sessionId, sessionEventRaiser->isReady());
            } else {
                SCE_LOG_DEBUG("EventTargetFactoryImpl: Session EventRaiser not found for session: '{}', using default",
                              sessionId);
            }
        }

        // §scxml-5.10: Pass sessionId for _event.origin (test 336)
        auto target =
            std::make_shared<InternalEventTarget>(targetEventRaiser, false, sessionId);  // Internal queue priority

        SCE_LOG_DEBUG("EventTargetFactoryImpl: Created internal target for URI: {} with session: {}", targetUri,
                      sessionId);
        return target;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: Error creating internal target: {}", e.what());
        return nullptr;
    }
}

std::shared_ptr<IEventTarget> EventTargetFactoryImpl::createExternalTarget(const std::string &sessionId) {
    try {
        // Use session-specific EventRaiser if sessionId is provided
        std::shared_ptr<IEventRaiser> targetEventRaiser = eventRaiser_;  // Default fallback

        if (!sessionId.empty()) {
            auto sessionEventRaiser = EventRaiserService::getInstance().getEventRaiser(sessionId);
            if (sessionEventRaiser) {
                targetEventRaiser = sessionEventRaiser;
                SCE_LOG_DEBUG(
                    "EventTargetFactoryImpl: Using session-specific EventRaiser for EXTERNAL target, session: {}",
                    sessionId);
            } else {
                SCE_LOG_DEBUG("EventTargetFactoryImpl: Session EventRaiser not found for EXTERNAL target, session: {}, "
                              "using default",
                              sessionId);
            }
        }

        // W3C SCXML compliance: External target uses EXTERNAL priority for proper queue ordering
        // §scxml-5.10: Pass sessionId for _event.origin (test 336)
        auto target =
            std::make_shared<InternalEventTarget>(targetEventRaiser, true, sessionId);  // External queue priority

        SCE_LOG_DEBUG("EventTargetFactoryImpl: Created external target for W3C SCXML compliance with session: {}",
                      sessionId);
        return target;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: Error creating external target: {}", e.what());
        return nullptr;
    }
}

std::shared_ptr<SCE::IEventTarget> SCE::EventTargetFactoryImpl::createParentTarget(const std::string &targetUri,
                                                                                   const std::string &sessionId) {
    try {
        // §scxml-6.4: Use provided sessionId for parent-child relationship tracking
        // Session ID should always be provided during invoke creation
        if (sessionId.empty()) {
            SCE_LOG_ERROR("EventTargetFactoryImpl: Empty sessionId for parent target creation - cannot route events");
            return nullptr;
        }

        std::string childSessionId = sessionId;

        // Create parent target with child session ID for proper event routing
        auto target = std::make_shared<SCE::ParentEventTarget>(childSessionId, eventRaiser_);

        SCE_LOG_DEBUG("EventTargetFactoryImpl: Created parent target for URI: {} with child session: {}", targetUri,
                      childSessionId);
        return target;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: Error creating parent target: {}", e.what());
        return nullptr;
    }
}

bool SCE::EventTargetFactoryImpl::isParentSession(const std::string &targetSessionId,
                                                  const std::string &senderSessionId) {
    if (targetSessionId.empty() || senderSessionId.empty()) {
        return false;
    }
    return SessionRegistry::instance().getParentSessionId(senderSessionId) == targetSessionId;
}

bool SCE::EventTargetFactoryImpl::isRunningChildSession(const std::string &targetSessionId,
                                                        const std::string &senderSessionId) {
    if (targetSessionId.empty() || senderSessionId.empty()) {
        return false;
    }
    return SessionRegistry::instance().getParentSessionId(targetSessionId) == senderSessionId &&
           EventRaiserService::getInstance().getEventRaiser(targetSessionId) != nullptr;
}

bool SCE::EventTargetFactoryImpl::reachesSession(const std::string &targetSessionId,
                                                 const std::string &senderSessionId) {
    return isParentSession(targetSessionId, senderSessionId) || isRunningChildSession(targetSessionId, senderSessionId);
}

std::shared_ptr<SCE::IEventTarget>
SCE::EventTargetFactoryImpl::createSessionTarget(const std::string &targetSessionId,
                                                 const std::string &originSessionId) {
    // §scxml-C-1: the session that invoked this one is reached by its id as
    // it is by `#_parent`, the address a reply to an event the parent sent
    // goes to (docs/adr/0090): one delivery, so the event the parent receives
    // is the same whichever spelling the child wrote.
    if (isParentSession(targetSessionId, originSessionId)) {
        return createParentTarget("#_parent", originSessionId);
    }

    // §scxml-C-1: any other session is reached only when it is a running
    // child of the sender, as every generated engine reaches it. A session of
    // the process that is neither is not one this session's processor can
    // dispatch to, whatever registry happens to hold it.
    if (!isRunningChildSession(targetSessionId, originSessionId)) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: session '{}' is neither the parent nor a running child of '{}'",
                      targetSessionId, originSessionId);
        return nullptr;
    }

    // The two session ids play DIFFERENT roles and must not be conflated:
    // the addressee decides which queue receives the event, the sender is
    // what `_event.origin` reports to the receiver (§scxml-5.10, test 336).
    // They coincide only when a session addresses itself, which is why one
    // parameter served both for as long as that was the only case tested.
    auto targetEventRaiser = EventRaiserService::getInstance().getEventRaiser(targetSessionId);
    if (!targetEventRaiser) {
        // No silent fallback. Routing an unreachable addressee to the
        // sender's own queue reports success at every layer above while the
        // addressee waits forever; returning null makes the dispatcher answer
        // TARGET_NOT_FOUND, which is a fact the caller can act on.
        SCE_LOG_ERROR("EventTargetFactoryImpl: No session registered for target session '{}' (from session '{}')",
                      targetSessionId, originSessionId);
        return nullptr;
    }

    // External priority: §scxml-C-1 delivers a session-addressed event to the
    // addressee's EXTERNAL queue, the same queue an empty target uses.
    auto target = std::make_shared<InternalEventTarget>(targetEventRaiser, true, originSessionId);
    SCE_LOG_DEBUG("EventTargetFactoryImpl: Created session target for '{}' with origin '{}'", targetSessionId,
                  originSessionId);
    return target;
}

std::shared_ptr<SCE::IEventTarget> SCE::EventTargetFactoryImpl::createInvokeTarget(const std::string &invokeId,
                                                                                   const std::string &sessionId) {
    try {
        // Create invoke event target for routing to child session
        auto target = std::make_shared<SCE::InvokeEventTarget>(invokeId, sessionId);

        SCE_LOG_DEBUG("EventTargetFactoryImpl: Created invoke target for ID '{}' from session '{}'", invokeId,
                      sessionId);
        return target;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventTargetFactoryImpl: Error creating invoke target for ID '{}': {}", invokeId, e.what());
        return nullptr;
    }
}

}  // namespace SCE
