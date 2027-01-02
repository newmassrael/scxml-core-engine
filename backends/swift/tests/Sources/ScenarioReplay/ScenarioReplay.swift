// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Written by hand: the replay of a scenario by the Swift lane (docs/adr/0115, D15 and the converse of
// D8), a module of its own because the tests of the turnstile's scenarios and of the placard's, which
// read a scenario, give a machine its inputs and hold the run to the recorded one with it, are of two
// test targets: the one machine runs a script engine and the other none.
//
// The harness gives an input once the machine has taken every step it can, which is after the step
// the input names unless the model's environment put it on the queue in the middle of a macrostep. A
// macrostep that also sends to its own external queue after that point would take the two in another
// order here; the judge then finds the runs part, which is a defect of this harness to settle, and
// not a verdict about the document. A delayed send comes due by the clock moving to the next
// deadline, which is the earliest: a scenario in which the model's time makes a later one due first
// is one no clock replays, and the judge finds that too.
// That move makes every send of the deadline due at once, where the model may make them due one at
// a time with steps between: a `due` input that finds no send pending was given by the move before
// it, and gives nothing. Sends of one deadline the model makes due around another event are a run
// no clock replays either.
//
// An input that names a child came to that child from outside the machine's tree (docs/adr/0261, D5),
// and reaches it through the router the machine's host gave it.

import Foundation
import SceRuntime

/// What a scenario's file is named by after its name (`sce_build::formal::replay::SCENARIO_SUFFIX`).
private let scenarioSuffix = ".scenario.json"

/// How many rounds a machine is given after an event, before its run is read: a child session takes
/// what its parent sent it in one round and what it answers may reach the parent in the next. Five is
/// what the scenario replays of every backend give a machine, and a round that finds nothing to do
/// takes no step.
private let settleRounds = 5

/// A directory of scenarios and of each lane's run of them:
/// `<root>/sce-build/tests/fixtures/formal_properties/<name>`, the turnstile's `scenarios`, a
/// property's, and `paths`, its suite of paths, and the placard's `child_scenarios`, the root found
/// from this file's own path, `<root>/backends/swift/tests/Sources/ScenarioReplay/<this file>`.
public func fixtureDirectory(_ name: String) -> URL {
    var url = URL(fileURLWithPath: #filePath)
    for _ in 0..<6 {
        url.deleteLastPathComponent()
    }
    return url.appendingPathComponent("sce-build/tests/fixtures/formal_properties").appendingPathComponent(name)
}

/// Replays each scenario in `directory` by `replay` and holds its run to the recorded one; `writer`
/// names how the scenarios are written.
public func eachScenarioIsItsRun(
    _ directory: URL, writer: String, replay: (_ name: String, _ inputs: [ScenarioInput]) throws -> RunTrace
) throws {
    let files = (try? FileManager.default.contentsOfDirectory(atPath: directory.path)) ?? []
    let names = files
        .filter { $0.hasSuffix(scenarioSuffix) && $0.count > scenarioSuffix.count }
        .map { String($0.dropLast(scenarioSuffix.count)) }
        .sorted()
    guard !names.isEmpty else {
        throw ScenarioRefusal(description: "\(directory.path) holds no scenario: write them with `\(writer)`")
    }
    for name in names {
        let data = try Data(contentsOf: directory.appendingPathComponent(name + scenarioSuffix))
        let trace = try replay(name, try scenarioInputs(name, data))
        try holdsToTheRecordedRun(directory.appendingPathComponent("\(name).\(traceLane).json"), trace)
    }
}

/// One event the environment put on the external queue during a scenario, `after` the count of
/// steps of the run that were over when it came, from 1, and `data` the JSON its event carries
/// (docs/adr/0156, D17), one value in the saved form, or nil for an event that carries none. `child`
/// is the path of the child session it came to, the ids of the invokes that started it joined by
/// `/`, or nil for an input that came to the machine.
public struct ScenarioInput: Equatable {
    public enum Kind: Equatable {
        /// It came from outside.
        case arrive
        /// A delayed send the machine made came due.
        case due
    }

    public let kind: Kind
    public let after: Int
    public let event: String
    public let data: String?
    public let child: String?

    public init(kind: Kind, after: Int, event: String, data: String?, child: String? = nil) {
        self.kind = kind
        self.after = after
        self.event = event
        self.data = data
        self.child = child
    }
}

/// Why a scenario is not replayed, or its run is not the recorded one.
public struct ScenarioRefusal: Error, CustomStringConvertible {
    public let description: String
}

/// The inputs of the scenario `data` holds, which `sce_build::run_trace` reads of reference: every
/// other member of the document is read there and stepped over here. An input with a member the form
/// does not have, or without one it has, is refused rather than replayed in part. The document is
/// read keeping each number in the spelling it was written in (`parseJSON`), so the data an input
/// gives its event are delivered as the scenario writes them.
public func scenarioInputs(_ name: String, _ data: Data) throws -> [ScenarioInput] {
    guard let text = String(data: data, encoding: .utf8), let document = try? parseJSON(text),
        case .object = document
    else {
        throw ScenarioRefusal(description: "\(name): the scenario is no JSON object")
    }
    guard let listed = document.member("inputs") else {
        return []
    }
    guard case .array(let elements) = listed else {
        throw ScenarioRefusal(description: "\(name): `inputs` is no array")
    }
    var inputs: [ScenarioInput] = []
    for (at, element) in elements.enumerated() {
        guard case .object(let members) = element,
            Set(members.map { $0.key }).subtracting(["invoke"]) == ["kind", "after", "event", "data"],
            Set(members.map { $0.key }).count == members.count,
            case .text(let kind)? = element.member("kind"),
            case .number(let spelled)? = element.member("after"), let after = Int(spelled), after >= 1,
            case .text(let event)? = element.member("event"), !event.isEmpty,
            let carried = element.member("data")
        else {
            throw ScenarioRefusal(
                description:
                    "\(name): inputs[\(at)] is not an object of a `kind`, an `after`, an `event` and a `data`, and an `invoke` where it came to a child"
            )
        }
        let delivered = carried == .null ? nil : writeJSON(carried)
        let read: ScenarioInput.Kind
        switch kind {
        case "arrive":
            read = .arrive
        case "due":
            read = .due
        default:
            throw ScenarioRefusal(
                description: "\(name): inputs[\(at)] is of the kind '\(kind)', which the form does not have")
        }
        var child: String?
        if let named = element.member("invoke") {
            guard read == .arrive, case .text(let path) = named,
                !path.split(separator: "/", omittingEmptySubsequences: false).contains(where: { $0.isEmpty })
            else {
                throw ScenarioRefusal(
                    description:
                        "\(name): inputs[\(at)] is of the kind '\(kind)' and names the child \(writeJSON(named)), and an event from outside names one by the ids of its invokes"
                )
            }
            child = path
        }
        inputs.append(ScenarioInput(kind: read, after: after, event: event, data: delivered, child: child))
    }
    return inputs
}

/// The router of each running child of a replayed machine, by the path of the ids of the invokes that
/// started it, joined by `/`.
private final class ScenarioChildren {
    private var running: [String: ScenarioChild] = [:]

    /// The router of the child of `path`, which runs from here on.
    func open(_ path: String) -> ScenarioChild {
        let router = ScenarioChild(path: path, children: self)
        running[path] = router
        return router
    }

    /// Hands `event`, with `data` as its `_event.data`, to the running child of `path`; false when
    /// none runs.
    func deliver(path: String, event: String, data: String) -> Bool {
        guard let router = running[path] else {
            return false
        }
        router.waiting.append(.raise(name: event, metadata: EventMetadata(data: data, eventType: .externalEvent)))
        return true
    }

    func ended(_ router: ScenarioChild) {
        if running[router.path] === router {
            running[router.path] = nil
        }
    }
}

/// The router of one child: it hands over what waits for the child, and what the child sends reaches
/// nobody, as the model's sends to a peer leave it.
private final class ScenarioChild: ChildMeshRouter {
    let path: String
    private unowned let children: ScenarioChildren
    var waiting: [MeshCall] = []

    init(path: String, children: ScenarioChildren) {
        self.path = path
        self.children = children
    }

    func send(_ request: HostSendRequest) -> [HostSendResponse] {
        []
    }

    func invoke(_ event: HostInvokeEvent) -> HostInvokeResponse? {
        nil
    }

    func takeCalls() -> [MeshCall] {
        defer { waiting = [] }
        return waiting
    }

    func detach() {
        children.ended(self)
    }

    func childRouter(invokeID: String, document: String) -> (any ChildMeshRouter)? {
        children.open("\(path)/\(invokeID)")
    }
}

/// The run the trace port is told when the machine of `policy` is given `inputs`, each one that names
/// a child by way of the child's router.
public func replay<Policy: StatePolicy>(
    _ name: String, on policy: Policy, _ inputs: [ScenarioInput]
) throws -> RunTrace {
    var trace = RunTrace()
    let children = ScenarioChildren()
    let engine = Engine(policy: policy)
    // Before the start: the entry configuration's `<onentry>` may arm a delayed send.
    engine.setClock(ManualClock())
    engine.setTracePort { trace.push($0) }
    engine.registerChildMeshRouters { invokeID, _ in children.open(invokeID) }
    try engine.initialize()
    for input in inputs {
        let told = trace.steps.count
        guard told >= input.after else {
            throw ScenarioRefusal(
                description:
                    "\(name): the machine took \(told) steps, and the model \(input.after) before `\(input.event)` came"
            )
        }
        switch input.kind {
        case .arrive:
            // docs/adr/0156, D17: the event carries the data the scenario gives it, the JSON its
            // delivery reads; one that carries none is given none.
            let data = input.data ?? ""
            if let child = input.child {
                guard children.deliver(path: child, event: input.event, data: data) else {
                    throw ScenarioRefusal(
                        description: "\(name): no child of `\(child)` is running to be sent `\(input.event)`")
                }
            } else {
                engine.raiseExternalByName(input.event, eventData: data)
            }
            for _ in 0..<settleRounds {
                engine.tick()
            }
        case .due:
            // None pending: the send came due with an earlier one of its
            // deadline, and the steps compared say whether it did.
            guard let wait = engine.timeUntilNextScheduled() else { continue }
            let (seconds, attoseconds) = wait.components
            engine.advanceTimeUs(seconds * 1_000_000 + (attoseconds + 999_999_999_999) / 1_000_000_000_000)
        }
    }
    return trace
}

/// Holds `trace` to the recorded run at `url`, or records it again when `UPDATE_EXPECT` is set.
private func holdsToTheRecordedRun(_ url: URL, _ trace: RunTrace) throws {
    let text = trace.toJSON()
    if ProcessInfo.processInfo.environment["UPDATE_EXPECT"] != nil {
        try Data(text.utf8).write(to: url)
        return
    }
    guard let recorded = try? Data(contentsOf: url) else {
        throw ScenarioRefusal(
            description:
                "\(url.path) cannot be read: record it with `UPDATE_EXPECT=1 swift test --filter AScenario` in backends/swift/tests"
        )
    }
    guard Array(text.utf8) == Array(recorded) else {
        throw ScenarioRefusal(
            description:
                "the run of \(url.path) is not the recorded one the replay judge reads. The run:\n\(text)")
    }
}
