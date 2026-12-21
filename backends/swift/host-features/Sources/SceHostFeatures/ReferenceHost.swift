// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The reference host of the standard host features (docs/SCE_HOST_FEATURES.md): clock,
// key-value store and notifications, as the operations a generated machine's host-run
// invokes ask for.
//
// A `ReferenceHost` is the whole of a feature's semantics as one object. It is told the
// start of an operation (its type and the request's text parameters) and answers with an
// outcome: a completion, a refusal, or nothing yet. It knows no engine, so the same object
// serves a generated machine through `serve`, a test, or another embedding. Time comes
// from a `ClockSource`, the embedding's to supply.

import SceRuntime

/// The request of an operation as the engine hands it to a host: each `<param>` by name,
/// as text. A 64-bit integer is its decimal digits.
public typealias HostParams = [String: String]

/// What a host answers a start with.
public enum HostOutcome: Equatable, Sendable {
    /// A completion: the result record, as the JSON a completion carries. A failure is
    /// such a record whose `error` is a code of the operation's closed set.
    case done(String)

    /// A host that would not start the operation: the reason, as the JSON
    /// `error.execution` carries.
    case refuse(String)

    /// A host that has started the operation and answers later, or never.
    case hold
}

/// The identity of a host-run invocation (docs/SCE_HOST_FEATURES.md, section 1,
/// "Identity"): the session that started it, the incarnation of that session's root, the
/// `<invoke>`'s id, and which start of that `<invoke>` in that session it is. A restore
/// starts a running invocation again under the identity it had, so two starts with one
/// identity are one operation asked twice. Compared and hashed by the UTF-8 bytes of its
/// texts, as the store's keys are.
public struct Invocation: Hashable, Sendable {
    public var sessionID: String
    public var id: String
    public var start: UInt64

    /// The incarnation of the session's root (docs/adr/0150, D6): drawn when the root was
    /// created, kept by a restore and drawn anew for a session made again under the same
    /// id. Nil for a session restored from a saved state that held none, which keeps the
    /// identity it was started under.
    public var incarnation: Incarnation?

    public init(sessionID: String, id: String, start: UInt64, incarnation: Incarnation? = nil) {
        self.sessionID = sessionID
        self.id = id
        self.start = start
        self.incarnation = incarnation
    }

    public static func == (lhs: Invocation, rhs: Invocation) -> Bool {
        lhs.start == rhs.start && lhs.incarnation == rhs.incarnation
            && lhs.sessionID.utf8.elementsEqual(rhs.sessionID.utf8) && lhs.id.utf8.elementsEqual(rhs.id.utf8)
    }

    public func hash(into hasher: inout Hasher) {
        // Each text's length first, so the bytes of one cannot run on into the next.
        for text in [sessionID, id] {
            hasher.combine(text.utf8.count)
            for byte in text.utf8 {
                hasher.combine(byte)
            }
        }
        hasher.combine(start)
        hasher.combine(incarnation)
    }
}

/// A start the host was given: the operation, the invocation's id and the request's
/// parameters, with the rest of the invocation's identity: the session that started it
/// and which start of its `<invoke>` it is.
public struct HostStart: Equatable, Sendable {
    public var operation: String
    public var id: String
    public var params: HostParams
    public var sessionID: String
    public var number: UInt64

    public init(operation: String, id: String, params: HostParams, sessionID: String = "", number: UInt64 = 0) {
        self.operation = operation
        self.id = id
        self.params = params
        self.sessionID = sessionID
        self.number = number
    }
}

/// The refusal the specification gives an argument the operation does not accept.
private let invalidArgument = #"{"reason":"invalid_argument"}"#

/// A key of the store: compared and ordered by its UTF-8 bytes, which is the order the
/// specification gives. A `String` compares by canonical equivalence, which would make two
/// spellings of one character one key.
private struct StoreKey: Hashable, Comparable {
    let text: String

    static func == (lhs: StoreKey, rhs: StoreKey) -> Bool {
        lhs.text.utf8.elementsEqual(rhs.text.utf8)
    }

    func hash(into hasher: inout Hasher) {
        for byte in text.utf8 {
            hasher.combine(byte)
        }
    }

    static func < (lhs: StoreKey, rhs: StoreKey) -> Bool {
        lhs.text.utf8.lexicographicallyPrecedes(rhs.text.utf8)
    }
}

/// A stored value and the version its write gave the key.
private struct StoredValue {
    let value: String
    let version: UInt64
}

/// One notification the host holds. What was posted is held as it was given: the host
/// shows text as written.
private struct PostedNotification {
    let id: String
    let title: String
    let body: String
}

/// The standard host features' semantics, over a clock.
public final class ReferenceHost {
    /// Every operation type this host serves, in the order the specification lists them.
    public static let types = [
        "sce-host-clock-now",
        "sce-host-clock-zone",
        "sce-host-kv-get",
        "sce-host-kv-put",
        "sce-host-kv-put-if",
        "sce-host-kv-delete",
        "sce-host-kv-next-key",
        "sce-host-notify-permission",
        "sce-host-notify-request-permission",
        "sce-host-notify-post",
        "sce-host-notify-cancel",
        "sce-host-http-fetch",
        modelGenerate,
    ]

    private let clock: any ClockSource

    /// Where a generation's text comes from: a scripted provider until the embedding gives
    /// another.
    private var provider: any ModelProvider = ScriptedProvider()

    /// The machine's table of answer schemas, which a generation's `answer_schema` is
    /// resolved through.
    private var answerSchemas: [AnswerSchema] = []

    /// What carries an HTTP exchange; nil for a host with none, whose every fetch fails
    /// `network`.
    private let transport: (any HostTransport)?

    /// The invocations started and not yet answered, by id.
    private var held: [String] = []

    /// The numbers of the named bounds an exchange is judged by: the library's until the
    /// embedding gives its build's.
    private var bounds = HostNamedBounds()

    /// Failures to inject: the operation type to the code it fails with.
    private var faults: [String: String] = [:]

    /// The invocations the host was told to stop, in the order told.
    public private(set) var cancelled: [String] = []

    /// The highest monotonic reading answered, which no answer goes below.
    private var monotonicFloor: Int64?

    private var starts: [HostStart] = []

    /// The first result of each put-if, by the identity of its invocation: what a repeat
    /// of that identity is answered with (docs/adr/0107, D4).
    private var firstResults: [Invocation: HostOutcome] = [:]

    // The key-value store, in memory, with the quota the embedding set.
    private var store: [StoreKey: StoredValue] = [:]
    private var quota: Int?
    /// The last number a write or a removal took: versions are numbered from this one
    /// counter of the store (docs/SCE_HOST_FEATURES.md, section 8), so a key is never given
    /// a version it had, even after it was removed.
    private var lastVersion: UInt64 = 0

    // The platform's tray, as two lists, and what it says about permission.
    private var permission = "undetermined"
    private var userDecision = "none"
    /// Kept to be shown at their instant, in the order posted.
    private var waitingList: [PostedNotification] = []
    /// Handed to the platform, in the order posted.
    private var shownList: [PostedNotification] = []

    /// A host reading `clock` and carrying HTTP over `transport`, with an empty store,
    /// nothing posted, and the notification permission undetermined.
    public init(clock: any ClockSource, transport: (any HostTransport)? = nil) {
        self.clock = clock
        self.transport = transport
    }

    /// Generates texts with `provider` from here on.
    public func setModelProvider(_ provider: any ModelProvider) {
        self.provider = provider
    }

    /// Resolves a generation's `answer_schema` through `schemas`, the table of the machine
    /// this host serves (its generated `<Machine>AnswerSchemas.all`). A request that names
    /// an id the table does not hold is refused.
    public func setAnswerSchemas(_ schemas: [AnswerSchema]) {
        answerSchemas = schemas
    }

    /// Judges an exchange by `bounds` from here on: the numbers the build of the machine this
    /// host serves gave the records' named bounds, which the machine declares as its
    /// `<Machine>Limits` (docs/adr/0150, D1). A request past one is refused and a response past
    /// one fails `response_too_large`.
    public func setNamedBounds(_ bounds: HostNamedBounds) {
        self.bounds = bounds
    }

    /// Injects failures: each operation type named fails with the code it maps to, once
    /// the request has been accepted. An empty map ends them.
    public func setFaults(_ faults: [String: String]) {
        self.faults = faults
    }

    /// Bounds the store to `keys` keys; a write of a new key past it fails
    /// `quota_exceeded`.
    public func setQuota(_ keys: Int) {
        quota = keys
    }

    /// The notification permission as the platform says it: `granted`, `denied` or
    /// `undetermined`.
    public func setPermission(_ state: String) {
        permission = state
    }

    /// What the user chooses when asked: `granted`, `denied`, or `none` for a host with no
    /// user to ask.
    public func setUserDecision(_ decision: String) {
        userDecision = decision
    }

    /// The store's keys and values, in key order.
    public func storeEntries() -> [(key: String, value: String)] {
        store.keys.sorted().map { (key: $0.text, value: store[$0]?.value ?? "") }
    }

    /// The ids of the waiting notifications, in the order posted.
    public func waiting() -> [String] {
        waitingList.map(\.id)
    }

    /// The ids of the shown notifications, in the order posted.
    public func shown() -> [String] {
        shownList.map(\.id)
    }

    /// The starts the host was given since this was last called, oldest first.
    public func takeStarts() -> [HostStart] {
        let taken = starts
        starts = []
        return taken
    }

    /// Starts the operation of `invocation` with `params`.
    ///
    /// Nil for a type that is not one of the standard host features: the host serves
    /// none of it. Otherwise the arguments are judged first (a refusal starts nothing),
    /// then a failure the embedding injected, then the operation itself.
    ///
    /// A put-if whose invocation was answered before is answered with that first result,
    /// a failure included, and changes nothing: the engine starts a running invocation
    /// again under the same identity when it restores a state saved before the answer was
    /// taken (docs/adr/0107, D4), and the write it asked for was made once.
    public func start(operation: String, invocation: Invocation, params: HostParams) -> HostOutcome? {
        begin(operation: operation, invocation: invocation, params: params, restarted: false)
    }

    /// `start` for the start a restore makes of an invocation that was running when its
    /// session was saved (`restarted`, SCE Accepted Subset §2.15): the same invocation asked
    /// a second time, which the process that saved the session may already have carried out.
    /// An exchange of `sce-host-http-fetch` whose method is `POST` or `PATCH` is not sent
    /// again and completes `outcome_unknown`; every other start is answered as `start`
    /// answers it (docs/adr/0150, D6).
    public func restart(operation: String, invocation: Invocation, params: HostParams) -> HostOutcome? {
        begin(operation: operation, invocation: invocation, params: params, restarted: true)
    }

    /// A start, as `start` and `restart` describe it, restarted by a restore or not.
    private func begin(
        operation: String, invocation: Invocation, params: HostParams, restarted: Bool
    ) -> HostOutcome? {
        guard Self.types.contains(operation) else {
            return nil
        }
        starts.append(
            HostStart(
                operation: operation, id: invocation.id, params: params, sessionID: invocation.sessionID,
                number: invocation.start))
        let keepsFirst = operation == "sce-host-kv-put-if"
        if keepsFirst, let first = firstResults[invocation] {
            return first
        }
        let outcome = perform(operation: operation, id: invocation.id, params: params, restarted: restarted)
        if keepsFirst, case .done = outcome {
            firstResults[invocation] = outcome
        }
        return outcome
    }

    /// The operation itself, as `start` describes it, for a start that is not a repeat.
    private func perform(operation: String, id: String, params: HostParams, restarted: Bool) -> HostOutcome {
        let refused: Bool
        switch operation {
        case "sce-host-kv-get", "sce-host-kv-delete", "sce-host-kv-put":
            refused = !validKey(params["key"] ?? "")
        case "sce-host-kv-put-if":
            refused = !validKey(params["key"] ?? "") || !validVersion(params["expected_version"] ?? "")
        case "sce-host-notify-post", "sce-host-notify-cancel":
            refused = (params["id"] ?? "").isEmpty
        case "sce-host-http-fetch":
            refused = !acceptableExchange(
                method: params["method"] ?? "",
                url: params["url"] ?? "",
                headers: params["headers"] ?? "",
                body: params["body"] ?? "",
                bounds: bounds
            )
        case modelGenerate:
            switch judgeGeneration(params) {
            case .success:
                refused = false
            case let .failure(why):
                sceLog("\(operation) \(id): refused, \(why.reason)")
                refused = true
            }
        default:
            refused = false
        }
        if refused {
            return .refuse(invalidArgument)
        }
        if let code = faults[operation] {
            sceLog("\(operation) \(id): fails \(code), injected")
            return failure(operation, code: code)
        }
        switch operation {
        case "sce-host-clock-now":
            return clockNow()
        case "sce-host-clock-zone":
            return clockZone()
        case "sce-host-kv-get":
            return kvGet(params["key"] ?? "")
        case "sce-host-kv-put":
            return kvPut(params["key"] ?? "", params["value"] ?? "")
        case "sce-host-kv-put-if":
            return kvPutIf(params["key"] ?? "", params["value"] ?? "", expected: params["expected_version"] ?? "")
        case "sce-host-kv-delete":
            return kvDelete(params["key"] ?? "")
        case "sce-host-kv-next-key":
            return kvNextKey(after: params["after"] ?? "", prefix: params["prefix"] ?? "")
        case "sce-host-notify-permission":
            return notifyPermission()
        case "sce-host-notify-request-permission":
            return notifyRequestPermission()
        case "sce-host-notify-post":
            return notifyPost(
                id: params["id"] ?? "",
                title: params["title"] ?? "",
                body: params["body"] ?? "",
                atMs: params["at_ms"] ?? ""
            )
        case "sce-host-notify-cancel":
            return notifyCancel(params["id"] ?? "")
        case modelGenerate:
            return generateText(id: id, params: params)
        default:
            return httpFetch(
                id: id,
                method: params["method"] ?? "",
                url: params["url"] ?? "",
                headers: params["headers"] ?? "",
                body: params["body"] ?? "",
                restarted: restarted
            )
        }
    }

    /// Tells the host to stop invocation `id`, because its state exited or its deadline
    /// passed. What it held for it is dropped.
    public func cancel(_ id: String) {
        held.removeAll { $0.utf8.elementsEqual(id.utf8) }
        cancelled.append(id)
    }

    // MARK: - Records

    /// A result record as the JSON a completion carries, its `error` empty.
    private func record(_ fields: PayloadPair...) -> HostOutcome {
        .done(payloadJSON(fields + [.text("error", "")]))
    }

    /// The failure of `operation`: its result record with the fields at their zero and
    /// `error` the code, so a machine reads the failure as a typed field.
    private func failure(_ operation: String, code: String) -> HostOutcome {
        let zero: [PayloadPair]
        switch operation {
        case "sce-host-clock-now":
            zero = [.signed64("utc_ms", 0), .signed64("monotonic_ms", 0)]
        case "sce-host-clock-zone":
            zero = [.text("zone_id", ""), .integer("utc_offset_s", Int32(0))]
        case "sce-host-kv-get":
            zero = [.truth("found", false), .text("value", ""), .text("version", "0")]
        case "sce-host-kv-put":
            zero = [.truth("replaced", false)]
        case "sce-host-kv-put-if":
            zero = [.truth("written", false), .text("version", "0")]
        case "sce-host-kv-delete", "sce-host-notify-cancel":
            zero = [.truth("existed", false)]
        case "sce-host-kv-next-key":
            zero = [.truth("found", false), .text("key", "")]
        case "sce-host-notify-permission", "sce-host-notify-request-permission":
            zero = [.text("state", "")]
        case "sce-host-http-fetch":
            zero = [.integer("status", UInt16(0)), .text("headers", ""), .text("body", "")]
        case modelGenerate:
            zero = [
                .text("text", ""), .truth("constrained", false), .text("model", ""),
                .integer("prompt_tokens", UInt32(0)), .integer("answer_tokens", UInt32(0)), .text("finish", ""),
            ]
        default:
            zero = [.text("status", "")]
        }
        return .done(payloadJSON(zero + [.text("error", code)]))
    }

    // MARK: - Generated text

    /// Why the host refuses a generation.
    struct GenerationRefusal: Error {
        let reason: String
    }

    /// The request the host accepts, or why it refuses it: an empty prompt, `max_tokens`
    /// zero, a temperature past `temperatureMaxMilli`, or an answer schema the table does
    /// not hold.
    func judgeGeneration(_ params: HostParams) -> Result<GenerateRequest, GenerationRefusal> {
        let prompt = params["prompt"] ?? ""
        guard !prompt.isEmpty else {
            return .failure(GenerationRefusal(reason: "the prompt is empty"))
        }
        guard let maxTokens = UInt32(params["max_tokens"] ?? ""), maxTokens > 0 else {
            return .failure(GenerationRefusal(reason: "max_tokens is not a count above zero"))
        }
        guard let temperature = UInt32(params["temperature_milli"] ?? ""), temperature <= temperatureMaxMilli else {
            return .failure(GenerationRefusal(reason: "the temperature is past 2000 thousandths"))
        }
        let named = params["answer_schema"] ?? ""
        var schema: AnswerSchema?
        if !named.isEmpty {
            schema = answerSchemas.first { $0.id.utf8.elementsEqual(named.utf8) }
            if schema == nil {
                return .failure(GenerationRefusal(reason: "the answer schema is not one of the machine's"))
            }
        }
        return .success(
            GenerateRequest(prompt: prompt, answerSchema: schema, maxTokens: maxTokens, temperatureMilli: temperature)
        )
    }

    /// Generates a text for invocation `id`, whose request the host accepted.
    private func generateText(id: String, params: HostParams) -> HostOutcome {
        guard case let .success(request) = judgeGeneration(params) else {
            preconditionFailure("the request was judged before the generation")
        }
        switch provider.generate(request) {
        case let .answer(text, finish, constrained, model, promptTokens, answerTokens):
            if text.utf8.count > answerMaxBytes {
                sceLog("\(modelGenerate) \(id): an answer of \(text.utf8.count) bytes is past \(answerMaxBytes)")
                return failure(modelGenerate, code: "answer_too_large")
            }
            sceLog("\(modelGenerate) \(id): answered by \(model), finish \(finish)")
            return record(
                .text("text", text), .truth("constrained", constrained), .text("model", model),
                .integer("prompt_tokens", promptTokens), .integer("answer_tokens", answerTokens),
                .text("finish", finish)
            )
        case let .failure(code):
            sceLog("\(modelGenerate) \(id): fails \(code)")
            return failure(modelGenerate, code: code)
        case .refusal:
            sceLog("\(modelGenerate) \(id): refused by the provider")
            return .refuse(invalidArgument)
        case .hold:
            sceLog("\(modelGenerate) \(id): held")
            held.append(id)
            return .hold
        }
    }

    // MARK: - Clock

    private func clockNow() -> HostOutcome {
        guard let reading = clock.read() else {
            return failure("sce-host-clock-now", code: "unavailable")
        }
        // No answer goes below one already given.
        if let floor = monotonicFloor {
            monotonicFloor = max(floor, reading.monotonicMs)
        } else {
            monotonicFloor = reading.monotonicMs
        }
        return record(
            .signed64("utc_ms", reading.utcMs),
            .signed64("monotonic_ms", monotonicFloor ?? reading.monotonicMs)
        )
    }

    private func clockZone() -> HostOutcome {
        guard let zone = clock.zone() else {
            return failure("sce-host-clock-zone", code: "unavailable")
        }
        return record(.text("zone_id", zone.id), .integer("utc_offset_s", zone.utcOffsetS))
    }

    // MARK: - Key-value store

    /// A key holds no U+0000 and is not empty (its 256-byte bound is the record's own).
    private func validKey(_ key: String) -> Bool {
        !key.isEmpty && !key.utf8.contains(0)
    }

    /// An expected version is one or more of the digits 0 to 9, and nothing else: not
    /// `Character.isNumber`, which takes the digits of other scripts too.
    private func validVersion(_ text: String) -> Bool {
        !text.isEmpty && text.utf8.allSatisfy { $0 >= UInt8(ascii: "0") && $0 <= UInt8(ascii: "9") }
    }

    /// Whether writing `slot` would hold one key more than the quota allows.
    private func overQuota(_ slot: StoreKey) -> Bool {
        guard store[slot] == nil, let quota else {
            return false
        }
        return store.count >= quota
    }

    /// Keeps `value` under `slot` at the counter's next number, and answers that number.
    private func write(_ slot: StoreKey, _ value: String) -> UInt64 {
        lastVersion += 1
        store[slot] = StoredValue(value: value, version: lastVersion)
        return lastVersion
    }

    private func kvGet(_ key: String) -> HostOutcome {
        if let stored = store[StoreKey(text: key)] {
            return record(
                .truth("found", true),
                .text("value", stored.value),
                .text("version", String(stored.version))
            )
        }
        return record(.truth("found", false), .text("value", ""), .text("version", "0"))
    }

    private func kvPut(_ key: String, _ value: String) -> HostOutcome {
        let slot = StoreKey(text: key)
        if overQuota(slot) {
            return failure("sce-host-kv-put", code: "quota_exceeded")
        }
        let replaced = store[slot] != nil
        _ = write(slot, value)
        return record(.truth("replaced", replaced))
    }

    /// Writes `value` under `key` only when the key is at `expected`, a text of digits the
    /// refusal already judged. It is compared as a number, so leading zeros do not count,
    /// and one past `UInt64.max` names no version.
    private func kvPutIf(_ key: String, _ value: String, expected: String) -> HostOutcome {
        let slot = StoreKey(text: key)
        let current = store[slot]?.version ?? 0
        guard UInt64(expected) == current else {
            return record(.truth("written", false), .text("version", String(current)))
        }
        if overQuota(slot) {
            return failure("sce-host-kv-put-if", code: "quota_exceeded")
        }
        return record(.truth("written", true), .text("version", String(write(slot, value))))
    }

    private func kvDelete(_ key: String) -> HostOutcome {
        let existed = store.removeValue(forKey: StoreKey(text: key)) != nil
        if existed {
            lastVersion += 1
        }
        return record(.truth("existed", existed))
    }

    /// The first key, in ascending order of UTF-8 bytes, that is greater than `after` and
    /// begins with `prefix`; `after` is excluded, and an empty `after` starts at the least
    /// key.
    private func kvNextKey(after: String, prefix: String) -> HostOutcome {
        let floor = StoreKey(text: after)
        for key in store.keys.sorted() {
            guard after.isEmpty || floor < key else {
                continue
            }
            if key.text.utf8.starts(with: prefix.utf8) {
                return record(.truth("found", true), .text("key", key.text))
            }
        }
        return record(.truth("found", false), .text("key", ""))
    }

    // MARK: - Notifications

    /// Removes what `id` names from both lists; whether it named anything.
    private func withdraw(_ id: String) -> Bool {
        let named = { (item: PostedNotification) in item.id.utf8.elementsEqual(id.utf8) }
        let removed = waitingList.contains(where: named) || shownList.contains(where: named)
        waitingList.removeAll(where: named)
        shownList.removeAll(where: named)
        return removed
    }

    private func notifyPermission() -> HostOutcome {
        record(.text("state", permission))
    }

    private func notifyRequestPermission() -> HostOutcome {
        if permission == "undetermined" {
            // A host with no user to ask answers denied.
            permission = userDecision == "granted" ? "granted" : "denied"
        }
        return notifyPermission()
    }

    private func notifyPost(id: String, title: String, body: String, atMs: String) -> HostOutcome {
        guard permission == "granted" else {
            return record(.text("status", "denied"))
        }
        let at = Int64(atMs) ?? 0
        guard let reading = clock.read() else {
            return failure("sce-host-notify-post", code: "unavailable")
        }
        _ = withdraw(id)
        let item = PostedNotification(id: id, title: title, body: body)
        if at > reading.utcMs {
            waitingList.append(item)
            return record(.text("status", "scheduled"))
        }
        shownList.append(item)
        return record(.text("status", "posted"))
    }

    private func notifyCancel(_ id: String) -> HostOutcome {
        record(.truth("existed", withdraw(id)))
    }

    // MARK: - HTTP

    /// One exchange of `sce-host-http-fetch`, its arguments accepted. A `restarted` `POST` or
    /// `PATCH` may follow one the server already applied, and the host keeps no request to tell
    /// (docs/adr/0150, D6): it is not sent a second time and completes `outcome_unknown`, the
    /// one failure that does not say nothing changed. A request of another method is sent as a
    /// first start sends it.
    private func httpFetch(
        id: String, method: String, url: String, headers: String, body: String, restarted: Bool
    ) -> HostOutcome {
        if restarted, httpMethodIsNotIdempotent(method) {
            sceLog("sce-host-http-fetch \(id): a \(method) started again by a restore is not sent again")
            return failure("sce-host-http-fetch", code: "outcome_unknown")
        }
        let lines = httpHeaderLines(headers) ?? []
        let request = HostHTTPRequest(method: method, url: url, headers: lines, body: body)
        guard let transport else {
            return failure("sce-host-http-fetch", code: "network")
        }
        let response: HostHTTPResponse
        switch transport.exchange(request) {
        case .unreachable:
            return failure("sce-host-http-fetch", code: "network")
        case .pending:
            held.append(id)
            return .hold
        case .response(let answer):
            response = answer
        }
        let joined = response.headers
            .map { "\($0.name.lowercased()): \($0.value.trimmedOfWhitespace)" }
            .joined(separator: "\n")
        // A response to HEAD has no body, whatever the transport carried.
        let payload = method == "HEAD" ? [] : response.body
        // docs/adr/0150, D1: the answer's record holds its fields to the bounds the build of the
        // machine gave them.
        if joined.utf8.count > bounds.httpResponseHeaders || payload.count > bounds.httpResponseBody {
            return failure("sce-host-http-fetch", code: "response_too_large")
        }
        guard let text = String(validating: payload, as: UTF8.self) else {
            return failure("sce-host-http-fetch", code: "invalid_body")
        }
        return record(
            .integer("status", UInt16(clamping: response.status)),
            .text("headers", joined),
            .text("body", text)
        )
    }
}

extension String {
    /// The text without the whitespace around it (Go's `strings.TrimSpace`: Unicode white
    /// space).
    fileprivate var trimmedOfWhitespace: String {
        var scalars = Array(unicodeScalars)
        while let first = scalars.first, first.properties.isWhitespace {
            scalars.removeFirst()
        }
        while let last = scalars.last, last.properties.isWhitespace {
            scalars.removeLast()
        }
        var text = String.UnicodeScalarView()
        text.append(contentsOf: scalars)
        return String(text)
    }
}
