// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/// A policy that can run as the child session of an `<invoke>` (§scxml-6.4): it holds
/// the queue its parent installs, and the id its parent derives for it.
///
/// Every generated policy is one: a root has no queue and keeps the id and the
/// incarnation it drew, and a child is handed all three by the machine that starts it.
/// They are the whole of what a parent needs from a child besides its engine.
public protocol InvocablePolicy: StatePolicy {
    /// The queue of what this session sends `#_parent`, installed by the invoking
    /// parent and drained by it (§scxml-6.2.4 + §scxml-6.4). Its presence is the
    /// link to the parent.
    var parentEventQueue: ParentEventQueue? { get set }

    /// This session's id, `_sessionid` (§scxml-5.10): a child's is the id its parent
    /// started it under.
    var sessionID: String { get set }

    /// The incarnation of this session's root (docs/adr/0150, D6), drawn with a root's
    /// id and held by every session of its tree. Nil for a tree restored from a saved
    /// state that held none, which keeps the identity it was started under.
    var incarnation: Incarnation? { get set }
}

/// One invoked child session: a policy and the engine that runs it, behind the
/// `ChildEngine` surface a parent drives (§scxml-6.4).
///
/// The parent's policy and the child's are different types, so a parent holds its
/// children through `ChildEngine` and not through `Engine<ChildPolicy>`. This class is
/// the one conformance every child needs, written once: each member forwards to the
/// engine, and `parentEventQueue` to the policy that owns it.
public final class InvokedSession<Policy: InvocablePolicy>: ChildEngine {
    /// The child's engine, for a host that drives it directly and a test that
    /// reads it.
    public let engine: Engine<Policy>

    /// Builds the session of `policy` under `sessionID` and its root's `incarnation`
    /// (docs/adr/0150, D6), whose sends to `#_parent` reach `queue` (§scxml-6.4). The
    /// engine is not running yet: the parent calls `initialize()` once the session is
    /// registered, as it does for a child it builds any other way.
    public init(policy: Policy, sessionID: String, incarnation: Incarnation?, queue: ParentEventQueue) {
        policy.sessionID = sessionID
        policy.incarnation = incarnation
        policy.parentEventQueue = queue
        engine = Engine(policy: policy)
    }

    public func initialize() throws {
        try engine.initialize()
    }

    public func tick() {
        engine.tick()
    }

    public func stop() {
        engine.stop()
    }

    public var isInFinalState: Bool {
        engine.isInFinalState
    }

    public func raiseExternalByName(_ eventName: String, eventData: String) {
        engine.raiseExternalByName(eventName, eventData: eventData)
    }

    public func step() {
        engine.step()
    }

    public func raiseExternalByNameWithMeta(_ eventName: String, metadata: EventMetadata) {
        engine.raiseExternalByNameWithMeta(eventName, metadata: metadata)
    }

    public func setCompletionCallback(_ callback: (() -> Void)?) {
        engine.setCompletionCallback(callback)
    }

    public var parentEventQueue: ParentEventQueue? {
        engine.policy.parentEventQueue
    }

    public var donedataAtFinal: String {
        engine.donedataAtFinal
    }

    public func timeUntilNextScheduled() -> Duration? {
        engine.timeUntilNextScheduled()
    }

    public func applyMeshCalls() {
        engine.applyMeshCalls()
    }

    public func detachMesh() {
        engine.detachMesh()
    }

    public func installMeshRouter(_ router: any ChildMeshRouter) {
        engine.installChildMeshRouter(router)
    }
}

/// A child session that takes the host invokers of the tree it is in from its parent (docs/adr/0045, section 3).
protocol SharesHostInvokers {
    func shareHostInvokers(_ registry: HostInvokerRegistry)
}

extension InvokedSession: SharesHostInvokers {
    func shareHostInvokers(_ registry: HostInvokerRegistry) {
        engine.hostInvokes.shared = registry
    }
}
