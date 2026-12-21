// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The invoker half of the host processor: what runs an `<invoke>` of a type no
// engine runs itself (§scxml-6.4.1). A port of the Go runtime's
// `backends/go/runtime/host_processor.go` (`PerformHostInvoke` and what follows
// it), field for field, so one host described once keeps one shape in every
// language.

/// An `<invoke>` the host runs, at the point its state was entered.
public struct HostInvokeRequest: Equatable {
    /// The `type` the `<invoke>` named.
    public var processorType: String

    /// The invoke's id (§scxml-6.4.1), auto-derived when the author declared none. The
    /// name the DOCUMENT waits on: a completion is `done.invoke.<invokeID>`, so a host
    /// that finishes later keeps it.
    public var invokeID: String

    /// `<invoke src="...">`, empty when the document named none. What a src means is
    /// the invoked processor's business.
    public var src: String

    /// The `<param>` values by name; a repeated name keeps every value in document
    /// order.
    public var params: [String: [String]]

    /// The namelist and `<param>` pairs as JSON, typed as the data model holds them:
    /// the text a local `<send>` with the same pairs would carry in `_event.data`.
    /// Empty when there are none. Computed once by the generated invoke site, so a
    /// host that forwards the request forwards the engine's serialisation and not a
    /// second one made from `params`, which are text and have lost their types.
    public var eventData: String

    /// Inline `<content>`, empty when the document carried none.
    public var content: String

    /// The session that started the invocation (`_sessionid`). The generated invoke
    /// site fills it; the engine holds no session of its own.
    public var sessionID: String

    /// The incarnation of the root of the session that started the invocation
    /// (docs/adr/0150, D6), filled with `sessionID`: drawn when the root was created,
    /// kept by a restore and drawn anew for a session made again under the same id, so
    /// a host that keys what it keeps of an invocation under it tells the two apart.
    /// Nil for a session restored from a saved state that held none, which keeps the
    /// identity it was started under.
    public var incarnation: Incarnation?

    /// Says this start is a restore starting the invocation again.
    public var restarted: Bool

    /// Which start of this invoke this is. The engine assigns it, and a host that
    /// finishes later hands it back to `completeHostInvoke`.
    ///
    /// The id alone cannot say it: a state that exits and is entered again starts the
    /// same `<invoke>` a second time under the same id, and a result the first run
    /// produces after it was cancelled would otherwise read as the second run's
    /// (§scxml-6.4). Distinct for every start of every invocation within one engine.
    public var token: UInt64

    /// Which start of this `<invoke>` in its session this is, counted from 1
    /// (docs/SCE_HOST_FEATURES.md, section 1, "Identity"). The engine assigns it, and a
    /// saved state carries it with the invocation and the count of each `<invoke>`'s
    /// starts.
    ///
    /// With `sessionID` and `invokeID` it names the invocation across a save and a
    /// restore, which `token` does not: a restore starts a running invocation again
    /// under the number it had, so a host that kept what it answered under that identity
    /// answers the repeat with it (docs/adr/0107, D4). A start the document makes after
    /// the earlier one ended takes the next number.
    public var start: UInt64

    public init(
        processorType: String,
        invokeID: String,
        src: String = "",
        params: [String: [String]] = [:],
        eventData: String = "",
        content: String = "",
        sessionID: String = "",
        incarnation: Incarnation? = nil,
        restarted: Bool = false,
        token: UInt64 = 0,
        start: UInt64 = 0
    ) {
        self.processorType = processorType
        self.invokeID = invokeID
        self.src = src
        self.params = params
        self.eventData = eventData
        self.content = content
        self.sessionID = sessionID
        self.incarnation = incarnation
        self.restarted = restarted
        self.token = token
        self.start = start
    }
}

/// An `<invoke>` the host was running, at the point its state exited.
public struct HostInvokeCancel: Equatable {
    /// The `type` the `<invoke>` named.
    public var processorType: String

    /// The invocation being cancelled: the id its start carried.
    public var invokeID: String

    /// The token its start carried, so a host running more than one start of the same
    /// id stops the right one.
    public var token: UInt64

    public init(processorType: String, invokeID: String, token: UInt64) {
        self.processorType = processorType
        self.invokeID = invokeID
        self.token = token
    }
}

/// One turn of a host-run invoke's lifecycle.
///
/// Both arms go to ONE registered handler and not to two callbacks, because a host
/// that can start an invocation and cannot stop it is not a working invoker, and two
/// registrations would make that state reachable.
public enum HostInvokeEvent: Equatable {
    /// The state was entered and the macrostep has settled: begin the invoked process.
    case start(HostInvokeRequest)

    /// The state exited: stop it. Delivered only for an invocation still running; one
    /// that never started has nothing to tear down, and one that already completed has
    /// nothing left to stop.
    case cancel(HostInvokeCancel)
}

/// A host invoker's answer to a start. Read only for a start; an answer to a cancel is
/// ignored, because there is nothing left for it to mean.
public struct HostInvokeResponse: Equatable {
    /// The payload of an immediate `done.invoke.<invokeID>`, for an invocation that
    /// completed before returning. Nil is the ordinary case: the work outlives the call
    /// and the host reports it through `completeHostInvoke` with the request's token.
    /// The engine never synthesises a completion the host did not report.
    public var doneData: String?

    /// Says the host could not start the invocation at all: `_event.data` of the
    /// `error.execution` the engine raises instead (§scxml-6.4.1: an invocation that
    /// cannot be started is an error of the element, not an `error.invoke` of a process
    /// that ran). A refused invocation never started: no cancel follows, and a
    /// completion reported for it later is refused. It overrides `doneData`, since
    /// nothing ran to complete.
    public var refusal: String?

    public init(doneData: String? = nil, refusal: String? = nil) {
        self.doneData = doneData
        self.refusal = refusal
    }

    /// The invocation completed before the start returned.
    public static func done(_ data: String) -> HostInvokeResponse {
        HostInvokeResponse(doneData: data)
    }

    /// The host could not start the invocation.
    public static func refused(_ reason: String) -> HostInvokeResponse {
        HostInvokeResponse(refusal: reason)
    }
}

/// A registered invoke-lifecycle handler. Nil is the answer of a start that is still
/// running.
public typealias HostInvokeHandler = (HostInvokeEvent) -> HostInvokeResponse?

/// The reserved `<param>` a host-run `<invoke>` names its deadline with, in
/// milliseconds. The engine reads it and does not hand it to the host.
public let hostInvokeDeadlineParam = "_sce_deadline_ms"

/// The end of the time one start of a host-run invocation was given: which start it
/// ends, by the token its start carried.
public struct HostInvokeDeadline: Equatable, Sendable {
    public var processorType: String
    public var invokeID: String
    public var token: UInt64

    public init(processorType: String, invokeID: String, token: UInt64) {
        self.processorType = processorType
        self.invokeID = invokeID
        self.token = token
    }
}

/// Reads the text of a `hostInvokeDeadlineParam` value as milliseconds.
///
/// One or more ASCII digits, optionally followed by `.` and one or more `0` (a
/// `<param expr>` reaches the request as the text of its value, and a script engine may
/// render a whole number `5000.0`), within a signed 64-bit count. Anything else is
/// refused: no sign, no whitespace, no exponent, no digit separator.
///
/// Spelled out and not left to `Int64(_:)`, because every runtime implements it and the
/// languages' parsers disagree; the table they are all held to is
/// `sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`.
public func parseHostInvokeDeadlineMs(_ written: String) -> Int64? {
    let parts = written.utf8.split(separator: UInt8(ascii: "."), maxSplits: 1, omittingEmptySubsequences: false)
    guard let whole = parts.first, !whole.isEmpty, whole.allSatisfy({ $0 >= 0x30 && $0 <= 0x39 }) else {
        return nil
    }
    if parts.count == 2 {
        let fraction = parts[1]
        guard !fraction.isEmpty, fraction.allSatisfy({ $0 == 0x30 }) else {
            return nil
        }
    }
    // All ASCII digits, so the only way this fails is a value past `Int64.max`.
    return Int64(String(decoding: whole, as: UTF8.self), radix: 10)
}

/// Names a run: the `type` and the id of the `<invoke>`.
struct HostInvokeKey: Hashable {
    var processorType: String
    var invokeID: String
}

/// The deadline a restored host-run invocation kept (docs/adr/0045).
enum RestoredHostDeadline: Equatable {
    /// The invocation had none.
    case none

    /// It comes due at this reading of the engine's own clock, in microseconds.
    case at(Int64)

    /// It came due while the machine was away.
    case passed
}

/// A host-run invocation a saved state listed, waiting for the first macrostep the host drives to start it again.
struct RestoredHostInvoke {
    var request: HostInvokeRequest
    var deadline: RestoredHostDeadline
}

/// The invokers a host registered, by type, which serve every session of a machine's tree: a parent hands this very
/// object to each child it starts or resumes, so a registration made later serves the children already running
/// (docs/adr/0045, section 3). The set of invocable types is the processor's (§scxml-6.4.1), not a session's, and an
/// invoker carries no identity.
final class HostInvokerRegistry {
    var handlers: [String: HostInvokeHandler] = [:]
}

/// What an engine holds of its host-run invocations: the handlers, the runs still going
/// and the next token. Internal, held by `Engine.hostInvokes`.
struct HostInvokeBook {
    /// The invokers of the tree this session is in, shared with its parent and its children.
    var shared = HostInvokerRegistry()

    /// The invoker Mesh requests reach (`registerMeshRpcInvoker`), this session's own and never shared: a child's is
    /// its router's, and a parent's would send under the parent's name.
    var meshRpc: HostInvokeHandler?

    /// The invoker serving `processorType` in this session, or nil when none does.
    func handler(for processorType: String) -> HostInvokeHandler? {
        processorType == meshRpcInvokeType ? meshRpc : shared.handlers[processorType]
    }

    /// The token of the start still running under each key.
    var started: [HostInvokeKey: UInt64] = [:]

    /// The request each start still running was made with, by key: what a save holds of it, since the process
    /// that ran it is gone with the process that saved it.
    var requests: [HostInvokeKey: HostInvokeRequest] = [:]

    /// The invocations a restore re-armed and the engine has not started again, in the order a saved state listed
    /// them. Not started by the restore itself: a host registers its invokers after restoring, so they start
    /// where an invocation the document entered would, at the top of the first macrostep the host drives.
    var restored: [RestoredHostInvoke] = []

    /// A run that ended, was cancelled or was refused is no longer running, and has no request to keep.
    mutating func finish(_ key: HostInvokeKey) {
        started[key] = nil
        requests[key] = nil
    }

    var nextToken: UInt64 = 1

    /// How many times each host-run `<invoke>` has started in this session, by its id: what numbers a start
    /// (`HostInvokeRequest.start`; docs/adr/0107, D4). A save writes it and a restore carries it on.
    var starts: [String: UInt64] = [:]

    /// `done.invoke` events refused at dequeue because they did not come through
    /// `completeHostInvoke`.
    var refusedCompletions: UInt64 = 0
}

extension Engine {
    /// Registers what runs every `<invoke type="<processorType>">` this machine executes
    /// (§scxml-6.4.1). Registering twice for one type replaces the handler.
    ///
    /// - Throws: `HostRegistrationError.reservedType` when `processorType` is under
    ///   `reservedProcessorTypePrefix`: a host that registered a handler under it would replace the
    ///   invoker of SCE's own processor with nothing on the wire saying so. The Mesh request has
    ///   its own door, `registerMeshRpcInvoker`.
    public func registerInvoker(
        _ processorType: String, handler: @escaping HostInvokeHandler
    ) throws(HostRegistrationError) {
        if isReservedProcessorType(processorType) {
            throw .reservedType(call: "registerInvoker", type: processorType)
        }
        hostInvokes.shared.handlers[processorType] = handler
    }

    /// Whether an invoker is registered for `processorType`.
    public func hasInvoker(_ processorType: String) -> Bool {
        hostInvokes.handler(for: processorType) != nil
    }

    /// Starts a host-run invocation and reports whether anything ran (§scxml-6.4.1).
    ///
    /// False means no invoker was registered, which the generated site turns into
    /// `error.execution`: an invoke nobody ran is the same fact whether the type was
    /// undeclared or the handler was never wired up.
    ///
    /// The start is recorded here and not in the generated machine, because "is this one
    /// still running?" is the question both the cancel and a completion have to answer.
    /// The token is assigned and recorded BEFORE the handler runs, so a handler that
    /// completes at once completes an invocation the engine already knows is running.
    @discardableResult
    public func performHostInvoke(_ request: HostInvokeRequest) -> Bool {
        guard let handler = hostInvokes.handler(for: request.processorType) else {
            return false
        }
        var request = request
        // A `_sce_deadline_ms` param is the engine's, not the host's: it is taken out of
        // the request and armed with the start. A value that is not a whole number of
        // milliseconds raises `error.execution` and starts nothing (§scxml-6.4.1: an
        // argument of the element that cannot be evaluated), and the call answers true
        // because the report has been made; false is kept for "no invoker ran it".
        var deadlineMs: Int64?
        if let values = request.params.removeValue(forKey: hostInvokeDeadlineParam) {
            guard values.count == 1, let ms = parseHostInvokeDeadlineMs(values[0]) else {
                if let errorEvent = policy.getEventFromName("error.execution") {
                    raise(
                        .platformError(
                            errorEvent,
                            reason: .paramUnfit,
                            message:
                                "<invoke type='\(request.processorType)' id='\(request.invokeID)'>: \(hostInvokeDeadlineParam)=\(values.joined(separator: ",").debugDescription) is not a whole number of milliseconds"
                        )
                    )
                }
                return true
            }
            deadlineMs = ms
        }
        return startHostInvoke(request, handler: handler, deadline: deadlineMs.map { .after($0) } ?? .none)
    }

    /// The deadline a start arms: none, a wait from now in milliseconds, or the reading of the engine's own
    /// clock, in microseconds, a restore carried over.
    enum HostStartDeadline {
        case none
        case after(Int64)
        case at(Int64)
    }

    /// Starts `request` under `handler`: the token is assigned and recorded, with the request, before the handler
    /// runs. The one body behind a start the document's `<invoke>` makes and one a restore makes again.
    ///
    /// A start the document makes is numbered on from the count of its `<invoke>`; a restart keeps the number
    /// the saved state gave it, whose count the restore carried on, since it repeats that start rather than
    /// making another (docs/adr/0107, D4).
    func startHostInvoke(
        _ request: HostInvokeRequest, handler: HostInvokeHandler, deadline: HostStartDeadline
    ) -> Bool {
        var request = request
        let token = hostInvokes.nextToken
        hostInvokes.nextToken += 1
        request.token = token
        if !request.restarted {
            let count = (hostInvokes.starts[request.invokeID] ?? 0) + 1
            hostInvokes.starts[request.invokeID] = count
            request.start = count
        }
        let key = HostInvokeKey(processorType: request.processorType, invokeID: request.invokeID)
        hostInvokes.started[key] = token
        hostInvokes.requests[key] = request
        let armed = HostInvokeDeadline(processorType: request.processorType, invokeID: request.invokeID, token: token)
        switch deadline {
        case .none: break
        case .after(let ms): armHostInvokeDeadline(armed, afterMs: ms)
        case .at(let atUs): armHostInvokeDeadline(armed, atUs: atUs)
        }

        let response = handler(.start(request))
        if let refusal = response?.refusal {
            // §scxml-6.4.1: the host could not start it, so it never started: taken back
            // out of the running set with its deadline dropped, and the element's error
            // raised with what the host said.
            hostInvokes.finish(key)
            dropHostInvokeDeadline(token: token)
            if let errorEvent = policy.getEventFromName("error.execution") {
                // The host's refusal is the event's data as the host wrote it: the
                // host owns the shape of what it refuses with, as a peer owns the
                // status of its reply (docs/adr/0106 #111), so it is not wrapped in a
                // code of the engine's vocabulary.
                var refused = EventWithMetadata.platform(errorEvent)
                refused.metadata.data = refusal
                raise(refused)
            }
            return true
        }
        if let doneData = response?.doneData {
            // §scxml-6.4: a completion the host reported NOW takes the same door as one
            // it reports later, so the two cannot disagree about whether the invocation
            // is over.
            completeHostInvoke(
                processorType: request.processorType,
                invokeID: request.invokeID,
                token: token,
                doneData: doneData
            )
        }
        return true
    }

    /// Reports that a host-run invocation finished, raising its `done.invoke.<invokeID>`
    /// with `doneData` as `_event.data` (§scxml-6.4).
    ///
    /// `token` is the one the invocation's start carried. The completion is accepted
    /// only while that start is still running, and accepting it ends the invocation, so
    /// it is accepted at most once and the state's exit no longer cancels it. False,
    /// raising nothing, for an invocation that was cancelled, already ended, or
    /// restarted since: §scxml-6.4 has the processor ignore what a cancelled process
    /// sends, and a restarted `<invoke>` is a different process under the same id.
    ///
    /// `origin` is the completion's `_event.origin` and `_event.origintype` as one pair
    /// (§scxml-5.10.1, docs/adr/0090), for a host whose invocation stands for a party it
    /// can name, in the host's own terms: its declared type and the address a `<send>` of
    /// that type reaches the party at. Nil for a host that names no party: both fields
    /// then read empty, and the engine fills in no type.
    @discardableResult
    public func completeHostInvoke(
        processorType: String,
        invokeID: String,
        token: UInt64,
        doneData: String,
        origin: EventOrigin? = nil
    ) -> Bool {
        endHostInvoke(
            processorType: processorType,
            invokeID: invokeID,
            token: token,
            failed: false,
            data: doneData,
            origin: origin
        )
    }

    /// Reports that a host-run invocation failed, raising its `error.invoke.<invokeID>`
    /// with `errorData` as `_event.data` (§scxml-6.4). The same door and the same rules
    /// as `completeHostInvoke`, so a run ends once: by success, failure or deadline,
    /// whichever comes first.
    @discardableResult
    public func failHostInvoke(
        processorType: String,
        invokeID: String,
        token: UInt64,
        errorData: String,
        origin: EventOrigin? = nil
    ) -> Bool {
        endHostInvoke(
            processorType: processorType,
            invokeID: invokeID,
            token: token,
            failed: true,
            data: errorData,
            origin: origin
        )
    }

    /// The one body behind a host-run invocation's completion and failure: the token
    /// check and the event.
    private func endHostInvoke(
        processorType: String,
        invokeID: String,
        token: UInt64,
        failed: Bool,
        data: String,
        origin: EventOrigin?
    ) -> Bool {
        let key = HostInvokeKey(processorType: processorType, invokeID: invokeID)
        guard hostInvokes.started[key] == token else {
            return false
        }
        hostInvokes.finish(key)
        dropHostInvokeDeadline(token: token)
        // The id is the DOCUMENT's, because `done.invoke.<id>` and `error.invoke.<id>`
        // are the names the author wrote a transition for.
        let name = failed ? errorInvokePrefix + invokeID : createDoneInvokeEventName(invokeID)
        // docs/adr/0090, section 2: the pair the host named, or none; no session sent it.
        var metadata = EventMetadata(eventType: .externalEvent, origin: origin)
        metadata.data = data
        // §scxml-5.10.1: the completion is an event of the invocation, so
        // `_event.invokeid` is the invocation's id.
        metadata.invokeID = invokeID
        metadata.hostInvokeToken = token
        if let arriving = arrivingEvent(name: name, metadata: metadata) {
            raiseExternalWithMeta(arriving)
        }
        return true
    }

    /// Stops a host-run invocation, if it is still running (§scxml-6.4).
    ///
    /// Unconditional at the call site: the engine knows whether this one is still
    /// running and stays silent when it never started or already ended, so the emitted
    /// exit chain needs no bookkeeping of its own. Returns whether the host was told.
    @discardableResult
    public func cancelHostInvoke(processorType: String, invokeID: String) -> Bool {
        let key = HostInvokeKey(processorType: processorType, invokeID: invokeID)
        // One a restore re-armed and has not started again was never started by this engine, so there is nothing
        // to tell the host to stop.
        hostInvokes.restored.removeAll {
            $0.request.processorType == processorType && $0.request.invokeID == invokeID
        }
        guard let token = hostInvokes.started[key] else {
            return false
        }
        hostInvokes.finish(key)
        dropHostInvokeDeadline(token: token)
        return deliverHostInvokeCancel(processorType: processorType, invokeID: invokeID, token: token)
    }

    /// Tells the invoker of `processorType` to stop the start `token` names. Whether
    /// there was an invoker to tell.
    private func deliverHostInvokeCancel(processorType: String, invokeID: String, token: UInt64) -> Bool {
        guard let handler = hostInvokes.handler(for: processorType) else {
            return false
        }
        _ = handler(
            .cancel(HostInvokeCancel(processorType: processorType, invokeID: invokeID, token: token))
        )
        return true
    }

    /// Ends the start `deadline` names, if it is still running: the host is told to stop,
    /// and the document receives `error.invoke.<id>`, or the generic `error.invoke` when
    /// it names no specific one, with `_event.invokeid` set and `_event.data` the string
    /// "deadline" (§scxml-6.4.1). Through the same door a completion takes, so exactly one
    /// of the two happens.
    func expireHostInvoke(_ deadline: HostInvokeDeadline) {
        let key = HostInvokeKey(processorType: deadline.processorType, invokeID: deadline.invokeID)
        guard hostInvokes.started[key] == deadline.token else {
            return
        }
        hostInvokes.finish(key)
        guard
            deliverHostInvokeCancel(
                processorType: deadline.processorType,
                invokeID: deadline.invokeID,
                token: deadline.token
            )
        else {
            return
        }
        raiseHostInvokeFailure(invokeID: deadline.invokeID, reason: "deadline")
    }

    /// Tells the document an invocation did not finish: `error.invoke.<id>`, or the generic `error.invoke` when it
    /// names no specific one, with `_event.invokeid` set and `_event.data` the string `reason`: "deadline" when its
    /// deadline passed, "interrupted" when a restore found a call it must not send again.
    func raiseHostInvokeFailure(invokeID: String, reason: String) {
        // The engine ends it, so no processor delivered it and it carries no origin.
        var metadata = EventMetadata(eventType: .externalEvent)
        metadata.data = "\"\(reason)\""
        metadata.invokeID = invokeID
        if let arriving = arrivingEvent(name: errorInvokePrefix + invokeID, metadata: metadata) {
            raiseExternalWithMeta(arriving)
        }
    }

    /// Starts the invocations a restore re-armed, as the macrostep's start would start ones the document had just
    /// entered (§scxml-6.4). A deadline that came due while the machine was away ends the invocation without a
    /// start: the host is not asked to begin what it would be told to stop at once. A request SCE sends on the
    /// document's behalf (a Mesh request) may already have reached its peer, which would act on it twice if it
    /// were sent again, and the router that carried it is gone with the process that saved it: it is not started,
    /// and the document is told the call was interrupted.
    func startRestoredHostInvokes() {
        guard !hostInvokes.restored.isEmpty else { return }
        let restored = hostInvokes.restored
        hostInvokes.restored = []
        for invocation in restored {
            let request = invocation.request
            switch invocation.deadline {
            case .passed:
                raiseHostInvokeFailure(invokeID: request.invokeID, reason: "deadline")
                continue
            case .none, .at:
                break
            }
            if isReservedProcessorType(request.processorType) {
                raiseHostInvokeFailure(invokeID: request.invokeID, reason: "interrupted")
                continue
            }
            var deadline = HostStartDeadline.none
            if case .at(let atMs) = invocation.deadline {
                deadline = .at(atMs)
            }
            guard let handler = hostInvokes.handler(for: request.processorType) else {
                // An invoker not registered by now is the same error a document's own start gets.
                if let errorEvent = policy.getEventFromName("error.execution") {
                    raise(
                        .platformError(
                            errorEvent, reason: .processorUnregistered,
                            message: "<invoke> names an invoker the host declared but never registered"))
                }
                continue
            }
            _ = startHostInvoke(request, handler: handler, deadline: deadline)
        }
    }

    /// Whether `event` is the `done.invoke` of an invocation a host runs that did not
    /// come through `completeHostInvoke`: one the engine refuses at dequeue (§scxml-6.4),
    /// because it may be a cancelled run's late reply.
    func isRefusedHostInvokeCompletion(_ event: EventWithMetadata<Event>) -> Bool {
        if event.metadata.hostInvokeToken != nil {
            return false
        }
        let ids = policy.hostInvokeIDs
        if ids.isEmpty {
            return false
        }
        let name = policy.getEventName(event.event)
        if name.utf8.starts(with: doneInvokePrefix.utf8) {
            let id = String(decoding: name.utf8.dropFirst(doneInvokePrefix.utf8.count), as: UTF8.self)
            return ids.contains { $0.utf8.elementsEqual(id.utf8) }
        }
        // The generic `done.invoke` a document that names no specific completion
        // receives: its invokeid says whose completion it is.
        return name.utf8.elementsEqual(doneInvokeEvent.utf8)
            && ids.contains { $0.utf8.elementsEqual(event.metadata.invokeID.utf8) }
    }

    /// How many `done.invoke` events of host-run invocations the engine refused because
    /// they did not arrive through `completeHostInvoke`. A refusal is correct, and saying
    /// it happened is not optional: a host that raised its completion by another door and
    /// saw the document never move would otherwise have nothing to find.
    public var refusedHostInvokeCompletions: UInt64 {
        hostInvokes.refusedCompletions
    }
}
