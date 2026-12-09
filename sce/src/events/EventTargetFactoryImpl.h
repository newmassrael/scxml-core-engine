// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "IEventTarget.h"
#include <functional>
#include <map>
#include <memory>
#include <string>

namespace SCE {

// Forward declarations
class IActionExecutor;
class IEventRaiser;

/**
 * @brief Concrete implementation of IEventTargetFactory
 *
 * This factory creates appropriate event targets based on target URIs.
 * It supports registration of target creators and automatic target
 * selection based on URI schemes.
 *
 * Supported target types:
 * - "#_internal" - Internal events using action executor
 * - Future: "http://", "https://", "scxml:", etc.
 */
class EventTargetFactoryImpl : public IEventTargetFactory {
public:
    /**
     * @brief Target creator function type
     */
    /**
     * @brief Construct factory with event raiser for internal events
     *
     * @param eventRaiser Event raiser for internal event delivery
     *
     * No scheduler: a target delivers, and a `delay` is the dispatcher's,
     * which schedules the event together with the target this creates.
     */
    explicit EventTargetFactoryImpl(std::shared_ptr<IEventRaiser> eventRaiser);

    /**
     * @brief Destructor
     */
    virtual ~EventTargetFactoryImpl() = default;

    // IEventTargetFactory implementation
    std::shared_ptr<IEventTarget> createTarget(const std::string &targetUri,
                                               const std::string &sessionId = "") override;
    void registerTargetType(const std::string &scheme,
                            std::function<std::shared_ptr<IEventTarget>(const std::string &)> creator) override;
    bool isSchemeSupported(const std::string &scheme) const override;
    std::vector<std::string> getSupportedSchemes() const override;

    /**
     * @brief Unregister a target creator for a URI scheme
     *
     * @param scheme URI scheme to unregister
     */
    void unregisterTargetCreator(const std::string &scheme);

    /**
     * @brief The factory of a child session this factory's session starts
     *        (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043)
     *
     * Every scheme this factory reaches, with `childRaiser` as the session's own
     * raiser, except a Mesh peer: the child reaches one only through
     * `meshTargets`, the router its parent's host answered for it, and through
     * nothing when that is empty, so its peer send is refused as one with no
     * router is. Never through the creator registered here, which would send
     * the child's event under its parent's name.
     *
     * @param childRaiser The child session's raiser
     * @param meshTargets The creator of the child's Mesh targets, or empty
     */
    std::shared_ptr<EventTargetFactoryImpl>
    forChildSession(std::shared_ptr<IEventRaiser> childRaiser,
                    std::function<std::shared_ptr<IEventTarget>(const std::string &)> meshTargets) const;

    /**
     * @brief Whether a session the sender names by its id is one it reaches
     *
     * The sessions a session's SCXML processor dispatches to by id, besides
     * its own: the session that invoked it, and a running child it invoked.
     * Read when a send is made (ActionExecutorImpl) and when its target is
     * created (createSessionTarget), so the two cannot disagree.
     *
     * @param targetSessionId The session the target names
     * @param senderSessionId The sending session
     */
    static bool reachesSession(const std::string &targetSessionId, const std::string &senderSessionId);

private:
    /// Whether `targetSessionId` is the session that invoked `senderSessionId`.
    static bool isParentSession(const std::string &targetSessionId, const std::string &senderSessionId);

    /// Whether `targetSessionId` is a child `senderSessionId` invoked that is running now.
    static bool isRunningChildSession(const std::string &targetSessionId, const std::string &senderSessionId);

    /**
     * @brief Extract scheme from target URI
     *
     * @param targetUri URI to parse
     * @return Scheme part (e.g., "http" from "http://example.com")
     */
    std::string extractScheme(const std::string &targetUri) const;

    /**
     * @brief Create internal event target
     *
     * @param targetUri Target URI (should be "#_internal")
     * @param sessionId Session ID for session-specific EventRaiser
     * @return Internal event target
     */
    std::shared_ptr<IEventTarget> createInternalTarget(const std::string &targetUri, const std::string &sessionId);

    /**
     * @brief Create external event target (for W3C SCXML external queue compliance)
     *
     * @return External event target that uses EXTERNAL priority
     */
    std::shared_ptr<IEventTarget> createExternalTarget(const std::string &sessionId = "");

    /**
     * @brief Create parent event target for #_parent routing
     *
     * @param targetUri Target URI (should be "#_parent")
     * @param sessionId Child session ID for parent-child relationship tracking
     * @return Parent event target
     */
    std::shared_ptr<IEventTarget> createParentTarget(const std::string &targetUri, const std::string &sessionId);

    /**
     * @brief Create invoke event target for #_invokeId routing
     *
     * @param invokeId Invoke ID to target
     * @param sessionId Current session ID (parent session)
     * @return Invoke event target
     */
    /**
     * @brief Create a target addressing another SCXML session
     *
     * The clause this realizes is cited on the definition; a declaration
     * describes the shape, not the requirement.
     *
     * @param targetSessionId Session the target names, not the sender's own
     *                        (SendHelper::classifySessionTarget reads that one
     *                        as the sender's external queue)
     * @param originSessionId Session doing the sending — reported to the
     *                        receiver as the event's origin
     * @return Target for the addressed session, or nullptr when it is neither
     *         the sender's parent nor a running child of the sender
     */
    std::shared_ptr<IEventTarget> createSessionTarget(const std::string &targetSessionId,
                                                      const std::string &originSessionId);

    std::shared_ptr<IEventTarget> createInvokeTarget(const std::string &invokeId, const std::string &sessionId);

    std::shared_ptr<IEventRaiser> eventRaiser_;
    std::map<std::string, std::function<std::shared_ptr<IEventTarget>(const std::string &)>> targetCreators_;
};

}  // namespace SCE