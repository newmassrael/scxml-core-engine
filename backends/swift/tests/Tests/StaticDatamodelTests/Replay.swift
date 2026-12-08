// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import SceRuntime
import Testing

// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) under generated Swift:
// a variable is a property of the policy, every expression was lowered to Swift at
// build time, and no script engine is built.
//
// The scenarios replayed here are the ones Kotlin, Rust, C++, Go and the Interpreter
// replay — `sce-build/tests/fixtures/static_datamodel/scenarios/<machine>.json`,
// whose expected values are derived from the document, not observed from a backend —
// so the engines are held to one answer. A scenario is a list of steps, each an
// external event with its payload and what the machine must hold after it runs to
// quiescence: its current state and any of its variables.
//
// A member of a step this driver does not replay yet is a failure of the step, never
// a pass: a step that judged nothing would be one.

/// A machine as a scenario sees it: what it is sent and what it is asked.
struct Machine {
    /// Sends the event `name` with its JSON `data` (empty when it has none) and runs
    /// what that made due to quiescence.
    var send: (String, String) -> Void

    /// Whether an event arriving under `name` reaches the machine at all, as the
    /// engine decides it (§scxml-3.12.1) — false is a name it drops.
    var resolves: (String) -> Bool

    /// Moves the machine's time on by `us` microseconds and runs what that made due: the
    /// machine runs on a manual clock, so a wait is the one a step names, in whichever
    /// unit it states it (`stepWait`).
    var advance: (Int64) -> Void

    /// The id the document gives the current state.
    var state: () -> String

    /// Every active state, a compound or a parallel one with the atomic ones below
    /// it, by the id the document gives it.
    var configuration: () -> [String]

    /// Whether the machine ended in a top-level `<final>`.
    var ended: () -> Bool

    /// The data the top-level `<final>`'s `<donedata>` handed its done event, as the text
    /// the engine stashed (§scxml-5.5): JSON for a pair or a value, empty when the final
    /// carries none.
    var donedata: () -> String

    /// The variables a scenario may state, each as the JSON a scenario writes it.
    var variables: [String: () -> JSONValue]

    /// What the machine asked of its host since it was last asked, oldest first, each as
    /// a scenario's `host_calls` writes it: the name the document gives the action and its
    /// arguments in the order the document gives them, an absent one as `null`. Asking
    /// forgets what was asked. Nil for a machine whose host is not one that records.
    var hostCalls: (() -> [JSONValue])? = nil

    /// The child hosts the machine's host was asked for since it was last asked, oldest asked
    /// first, and what each child asked of the host it was given, each as a scenario's
    /// `child_hosts` writes it (`ChildHostBook.take`). Asking forgets what was asked. Nil for a
    /// machine whose host gives no child one.
    var childHosts: (() -> [JSONValue])? = nil

    /// What the machine sent its Mesh peers since it was last asked, oldest first, each as a
    /// scenario's `sent` writes it (`RecordedSends.take`). Asking forgets what was asked. Nil
    /// for a machine given no Mesh router, which is what a scenario of `"router": false` is.
    var sent: (() -> [JSONValue])? = nil

    /// Hands the event `name`, with its JSON data (the third), to the running child session of
    /// the invoke path (the first), through the router it was given, as a peer's event; false
    /// when no child of that path is running. Nil for a machine whose children are given none.
    var deliverToChild: ((String, String, String) -> Bool)? = nil

    /// Runs what was handed to the machine to quiescence.
    var settle: () -> Void = {}

    /// The machine saved, discarded and made again from the text (docs/adr/0045): what a step marked `restore`
    /// carries on with. Nil for a machine this driver cannot save.
    var restored: (() throws -> Machine)? = nil

    /// Writes what the machine's host holds for the input of a name (docs/adr/0172, D4): the host's own word,
    /// which it writes with no call into the machine, and which the machine reads from the next turn it opens on.
    /// Nil for a machine whose host the driver gives no inputs.
    var input: ((String, JSONValue) -> Void)? = nil

    /// Starts the machine, for one the replay starts once it has given the host the scenario's `inputs`, so the
    /// start's turn reads them. Nil for a machine started before the replay.
    var start: (() -> Void)? = nil
}

/// The child hosts a machine's host was asked for, in the order asked, and what each child
/// asked of its host. A child owns the host it was given, so each host is made by the test
/// and opened here, and what it was asked to do is read through `calls`, which answers the
/// calls made since it was last asked and forgets them.
final class ChildHostBook {
    private final class Booked {
        let invoke: String
        let start: Int
        let candidate: String
        let calls: () -> [JSONValue]
        var announced = false

        init(invoke: String, start: Int, candidate: String, calls: @escaping () -> [JSONValue]) {
            self.invoke = invoke
            self.start = start
            self.candidate = candidate
            self.calls = calls
        }
    }

    private var children: [Booked] = []

    /// The machine's host being asked for the host of a child its `invoke` started:
    /// `candidate` is the stem of the document when the invoke names one of several, and
    /// empty for a child written inline.
    func open(_ invoke: String, candidate: String = "", calls: @escaping () -> [JSONValue]) {
        let start = children.filter { $0.invoke == invoke }.count + 1
        children.append(Booked(invoke: invoke, start: start, candidate: candidate, calls: calls))
    }

    /// The children asked for or called since it was last called, oldest asked first, each as
    /// a scenario's `child_hosts` writes it: the invoke, the start of that invoke, the
    /// candidate's document stem where the invoke names one, and the calls made in this step
    /// alone. A child asked for earlier that called nothing since has no entry.
    func take() -> [JSONValue] {
        var fresh: [JSONValue] = []
        for child in children {
            let calls = child.calls()
            if child.announced && calls.isEmpty {
                continue
            }
            child.announced = true
            var members: [(key: String, value: JSONValue)] = [
                (key: "invoke", value: .text(child.invoke)),
                (key: "start", value: .number(String(child.start))),
            ]
            if !child.candidate.isEmpty {
                members.append((key: "candidate", value: .text(child.candidate)))
            }
            members.append((key: "host_calls", value: .array(calls)))
            fresh.append(.object(members))
        }
        return fresh
    }
}

/// One call of a host as a scenario's `host_calls` writes it.
func hostCall(_ action: String, _ args: [JSONValue] = []) -> JSONValue {
    .object([(key: "action", value: .text(action)), (key: "args", value: .array(args))])
}

/// How many rounds a host gives a machine that runs child sessions after an event
/// before it reads the machine back. A child takes an event its parent forwarded in
/// one round and its end reaches the parent in the next, which is two for each level
/// of child; a round that finds nothing to do changes nothing. The count the other
/// backends' suites give a machine.
private let settleTicks = 5

/// Starts `engine`, and records a start that was refused as an issue of the test that drives it. A
/// machine of these scenarios runs no script engine, so its start has no script session to fail
/// (docs/adr/0096) and the issue is never recorded; the replay goes on over the machine that was
/// not started, whose every step then reads as the scenario's failure too.
func startRecordingARefusal<Policy: StatePolicy>(_ engine: Engine<Policy>) {
    do {
        try engine.initialize()
    } catch {
        Issue.record("the start of a machine that runs no script engine was refused: \(error)")
    }
}

/// Starts `policy` on a manual clock and returns it as a machine. `hostCalls` is how a
/// machine whose host records reads what it was asked ([`Machine.hostCalls`]). A machine given
/// `input`, the writer of what its host holds for each input ([`Machine.input`]), is not started
/// here: the replay starts it ([`Machine.start`]) once it has given the host the scenario's inputs,
/// which the start's turn reads (docs/adr/0172, D4).
func drive<Policy: StatePolicy>(
    _ policy: Policy,
    variables: [String: () -> JSONValue],
    hostCalls: (() -> [JSONValue])? = nil,
    childHosts: (() -> [JSONValue])? = nil,
    peers: PeerRecorder? = nil,
    input: ((String, JSONValue) -> Void)? = nil,
    start: @escaping (Engine<Policy>) -> Void = { startRecordingARefusal($0) }
) -> Machine {
    let engine = Engine(policy: policy)
    engine.setClock(ManualClock())
    // A machine whose host attached a link has a Mesh router and a router for each child it
    // starts, registered before it starts so that what its start sends is recorded too. With
    // none a send to a peer is `error.execution` and reaches nobody (docs/adr/0046, section 4).
    if let peers {
        engine.registerMeshRouter(peers.sends.router)
        engine.registerChildMeshRouters(peers.children.factory)
    }
    // `step` drains the queues and nothing else: a child session is run by the
    // parent's `tick`, so a machine that has one is driven by rounds of it.
    let settle = {
        guard policy.hasChildTick else {
            engine.step()
            return
        }
        for _ in 0..<settleTicks {
            engine.tick()
        }
    }
    let begin = {
        start(engine)
        // A machine that starts a child in its first state has that child running, and
        // maybe ended, before any event arrives.
        if policy.hasChildTick {
            settle()
        }
    }
    if input == nil {
        begin()
    }
    return Machine(
        send: { name, data in
            engine.raiseExternalByName(name, eventData: data)
            settle()
        },
        resolves: { engine.resolveEventByName($0) != nil },
        advance: { engine.advanceTimeUs($0) },
        state: { policy.getStateName(engine.getCurrentState()) },
        configuration: { engine.getActiveStates().map { policy.getStateName($0) } },
        ended: { engine.isInFinalState },
        donedata: { engine.donedataAtFinal },
        variables: variables,
        hostCalls: hostCalls,
        childHosts: childHosts,
        sent: peers.map { recorder in { recorder.sends.take() } },
        deliverToChild: peers.map { recorder in
            { path, event, data in recorder.children.deliver(path: path, event: event, data: data) }
        },
        settle: settle,
        input: input,
        start: input == nil ? nil : begin
    )
}

// MARK: - Values as a scenario writes them

/// An integer variable as a scenario writes it: its digits.
func integer<T: BinaryInteger>(_ value: T) -> JSONValue {
    .number(String(value))
}

/// A list of integers as a scenario writes it: its elements, in order.
func integers<T: BinaryInteger>(_ values: [T]) -> JSONValue {
    .array(values.map { integer($0) })
}

/// An integer variable that may be absent as a scenario writes it: its digits when it is
/// present, `null` when it is not. A zero is a value, not an absence.
func optionalInteger<T: BinaryInteger>(_ value: T?) -> JSONValue {
    guard let value else {
        return .null
    }
    return integer(value)
}

/// A 64-bit integer that may be absent, as a scenario writes one held in a record: the
/// text of its digits, exactly, or `null`.
func optionalDigits(_ value: Int64?) -> JSONValue {
    guard let value else {
        return .null
    }
    return .text(String(value))
}

/// A text that may be absent as a scenario writes it: the text or `null`.
func optionalText(_ value: String?) -> JSONValue {
    guard let value else {
        return .null
    }
    return .text(value)
}

/// A real variable as a scenario writes it. A single widens to the double it is,
/// exactly, wherever it crosses a boundary (SCE_FORGE.md §3.4.1).
func real<T: BinaryFloatingPoint>(_ value: T) -> JSONValue {
    .number("\(Double(value))")
}

/// A list of reals as a scenario writes it: its elements, in order.
func reals<T: BinaryFloatingPoint>(_ values: [T]) -> JSONValue {
    .array(values.map { real($0) })
}

/// Whether two JSON values are one value. An integer is the same digits, which a
/// `Double` would lose past 2^53; a real is the same number however it is spelled
/// (`5.0` and `5`).
func sameValue(_ got: JSONValue, _ want: JSONValue) -> Bool {
    switch (got, want) {
    case (.number(let a), .number(let b)):
        return sameNumber(a, b)
    case (.array(let a), .array(let b)):
        return a.count == b.count && zip(a, b).allSatisfy { sameValue($0, $1) }
    case (.object(let a), .object(let b)):
        return a.count == b.count
            && zip(a, b).allSatisfy {
                $0.key.utf8.elementsEqual($1.key.utf8) && sameValue($0.value, $1.value)
            }
    default:
        return got == want
    }
}

private func sameNumber(_ a: String, _ b: String) -> Bool {
    let isInteger = { (text: String) in !text.contains { ".eE".contains($0) } }
    if isInteger(a) && isInteger(b) {
        return a.utf8.elementsEqual(b.utf8)
    }
    guard let x = Double(a), let y = Double(b) else {
        return false
    }
    return x == y
}

// MARK: - Replay

/// Where the shared scenarios are, from the repository root this file lies under.
private let scenarioDirectory: String = {
    // <root>/backends/swift/tests/Tests/StaticDatamodelTests/Replay.swift
    var url = URL(fileURLWithPath: #filePath)
    for _ in 0..<6 {
        url.deleteLastPathComponent()
    }
    return url.appendingPathComponent("sce-build/tests/fixtures/static_datamodel/scenarios").path
}()

/// The members of a step that a driver replays only by doing something this one does
/// not: each fails the step that carries it. This driver replays every member a scenario writes.
private let unreplayedStepMembers: [String] = []

/// `value` with the members of every object in the order of their keys' bytes: an object a
/// scenario writes has no order, and what a machine or a host records of what it holds has no
/// reason to write one in the author's.
func byKey(_ value: JSONValue) -> JSONValue {
    switch value {
    case .object(let members):
        return .object(
            members.map { (key: $0.key, value: byKey($0.value)) }
                .sorted { $0.key.utf8.lexicographicallyPrecedes($1.key.utf8) }
        )
    case .array(let items):
        return .array(items.map(byKey))
    default:
        return value
    }
}

/// Hands the machine's host the value of each input `given` names, through the driver's writer
/// ([`Machine.input`]); what failed, or nil. A driver that gives its host no inputs fails: a
/// scenario that sets one describes a machine the driver would not run.
private func giveInputs(_ given: JSONValue, _ machine: Machine) -> String? {
    guard let input = machine.input else {
        return "this driver gives its machine's host no inputs, so it cannot hold the machine to the ones stated"
    }
    guard case .object(let members) = given else {
        return "`inputs` is an object of each input's value, not \(writeJSON(given))"
    }
    for (id, value) in members {
        input(id, value)
    }
    return nil
}

/// The time a step moves its machine's clock on by (docs/adr/0134).
enum StepWait: Equatable {
    /// The step moves no time.
    case unmoved
    /// Its `advance_us`, or its `advance_ms` a thousand to one, held at the largest count.
    case microseconds(Int64)
    /// The step states both members: a wait is stated once.
    case statedTwice
}

/// The wait `step` states, read from whichever member states it.
func stepWait(_ step: JSONValue) -> StepWait {
    func whole(_ member: String) -> Int64? {
        if case .number(let text)? = step.member(member) {
            return Int64(text)
        }
        return nil
    }
    switch (whole("advance_ms"), whole("advance_us")) {
    case (nil, nil):
        return .unmoved
    case (.some, .some):
        return .statedTwice
    case (nil, .some(let us)):
        return .microseconds(us)
    case (.some(let ms), nil):
        let (us, overflow) = ms.multipliedReportingOverflow(by: 1000)
        return .microseconds(overflow ? Int64.max : us)
    }
}

/// Fails the test that is replaying, at the line of the test that asked for it.
private func record(_ message: String, _ at: SourceLocation) {
    _ = Issue.record(Comment(rawValue: message), sourceLocation: at)
}

/// Replays scenario `name` against `machine`. Every step names an event (or none,
/// for the machine as started) and what it must hold afterwards. A name no event of
/// the machine matches is a misspelt step unless the step says it expects the drop
/// (`"dropped": true`), which is then what is held.
///
/// A member of a step this driver does not replay (`unreplayedStepMembers`) fails the step that
/// carries it, unless the caller names it in `skipping`. A scenario states what it holds with the
/// member and without it only when its author says so, so what a replay leaves out is written where
/// the replay is asked for, and is taken off when the driver replays it.
func replay(
    _ name: String, _ machine: Machine, skipping: [String] = [],
    sourceLocation: SourceLocation = #_sourceLocation
) {
    // A step marked `restore` carries on with another machine, so what is replayed is held by this function.
    var machine = machine
    let path = "\(scenarioDirectory)/\(name).json"
    let scenario: JSONValue
    do {
        scenario = try readScenario(path)
    } catch {
        record("scenario \(name) is not readable: \(error)", sourceLocation)
        return
    }
    guard case .array(let steps)? = scenario.member("steps"), !steps.isEmpty else {
        record("scenario \(name) has no steps, which judges nothing", sourceLocation)
        return
    }
    // A scenario of a machine given no router is replayed by a driver that registered none:
    // one that records sends registered a router, and would replay another machine.
    if case .bool(false)? = scenario.member("router"), machine.sent != nil {
        record(
            "scenario \(name) gives the machine no Mesh router, and this driver gave it one",
            sourceLocation
        )
        return
    }
    // docs/adr/0172, D4: what the host holds for each input as the machine starts, which
    // the start's turn reads. A machine started before the replay read none of it.
    if let start = machine.start {
        if let given = scenario.member("inputs"), let failure = giveInputs(given, machine) {
            record("scenario \(name), as the machine starts: \(failure)", sourceLocation)
            return
        }
        start()
    } else if scenario.member("inputs") != nil {
        record(
            "scenario \(name) states what the host holds as the machine starts, and this driver "
                + "started its machine before the replay",
            sourceLocation
        )
        return
    }
    for (n, step) in steps.enumerated() {
        var note = ""
        if case .text(let text)? = step.member("note") {
            note = text
        }
        let where_ = "\(name) step \(n): \(note)"
        let fail = { (message: String) in
            record("\(where_): \(message)", sourceLocation)
        }
        for member in unreplayedStepMembers where step.member(member) != nil && !skipping.contains(member) {
            fail("this driver does not replay `\(member)` yet")
        }
        // The machine is saved, discarded and restored from the text before the step's event (docs/adr/0045).
        if case .bool(true)? = step.member("restore"), !skipping.contains("restore") {
            // A restored machine is built with a host of its own, which holds none of what the
            // scenario gave the first one's.
            if machine.input != nil {
                fail("a machine whose host this driver gives inputs is not restored by it")
                return
            }
            if let restored = machine.restored {
                do {
                    machine = try restored()
                } catch {
                    fail("the machine could not be restored: \(error)")
                    return
                }
            } else {
                fail("this driver cannot save this machine, so it cannot restore it")
            }
        }
        // docs/adr/0172, D4: what the host holds for an input from this step on, given before
        // the step's time or event, so the turns the step opens read it.
        if let given = step.member("inputs"), let failure = giveInputs(given, machine) {
            fail(failure)
        }
        switch stepWait(step) {
        case .unmoved:
            break
        case .microseconds(let us):
            machine.advance(us)
        case .statedTwice:
            fail("the step states its wait twice, as `advance_ms` and as `advance_us`")
        }
        if case .text(let event)? = step.member("event") {
            var data = ""
            if let payload = step.member("data") {
                data = writeJSON(payload)
            }
            let dropped: Bool
            if case .bool(true)? = step.member("dropped") {
                dropped = true
            } else {
                dropped = false
            }
            if case .text(let path)? = step.member("invoke") {
                // A peer's event for a running child session, handed to it through the router
                // its parent gave it; the machine applies it when it next drives the child.
                if let deliver = machine.deliverToChild {
                    if !deliver(path, event, data) {
                        fail("no child of `\(path)` is running to be sent `\(event)`")
                    }
                    machine.settle()
                } else {
                    fail("this driver gives children no routers, so it cannot send `\(event)` to `\(path)`")
                }
            } else {
                if machine.resolves(event) == dropped {
                    fail("the machine's events \(dropped ? "match" : "do not match") `\(event)`")
                }
                machine.send(event, data)
            }
        }
        // What the machine asked of its host in this step. Read on every step, so that
        // a step which states nothing does not hand its calls to the next, and a step
        // that states some needs a driver that records them.
        let asked = machine.hostCalls?()
        // The child hosts asked for in this step, and what each child asked of its host,
        // read and held for the same reason.
        let children = machine.childHosts?()
        // What the machine sent its Mesh peers in this step, read and held the same way.
        let sentToPeers = machine.sent?()
        guard let expect = step.member("expect") else {
            continue
        }
        if let want = expect.member("host_calls") {
            if let asked {
                if !sameValue(.array(asked), want) {
                    fail("the machine asked its host \(writeJSON(.array(asked))), not \(writeJSON(want))")
                }
            } else {
                fail("this driver records no host calls, so it cannot hold a step to them")
            }
        }
        if let want = expect.member("child_hosts") {
            if let children {
                if !sameValue(.array(children), want) {
                    fail("the child hosts were \(writeJSON(.array(children))), not \(writeJSON(want))")
                }
            } else {
                fail("this driver records no child hosts, so it cannot hold a step to them")
            }
        }
        if let want = expect.member("sent") {
            if let sentToPeers {
                if !sameValue(byKey(.array(sentToPeers)), byKey(want)) {
                    fail("the machine sent its Mesh peers \(writeJSON(.array(sentToPeers))), not \(writeJSON(want))")
                }
            } else {
                fail("this driver records no sends to Mesh peers, so it cannot hold a step to them")
            }
        }
        if case .bool(true)? = expect.member("ended") {
            if !machine.ended() {
                fail("the machine ended in a top-level <final>")
            }
            // The done event's data is JSON for a pair or a value, which a scenario
            // writes as the value it is; text that is not JSON is the data as written,
            // and the empty text is a final that hands none.
            if let want = expect.member("donedata") {
                let text = machine.donedata()
                let got = (try? parseJSON(text)) ?? .text(text)
                if !sameValue(got, want) {
                    fail("the done event's data is \(text), not \(writeJSON(want))")
                }
            }
            continue
        }
        if case .text(let want)? = expect.member("state") {
            let got = machine.state()
            if !got.utf8.elementsEqual(want.utf8) {
                fail("the current state is \(got), not \(want)")
            }
        }
        // The configuration is a set: the order the machine lists its active states
        // in is not part of the answer.
        if case .array(let wanted)? = expect.member("configuration") {
            let want = wanted.compactMap { value -> String? in
                if case .text(let id) = value { return id }
                return nil
            }
            if machine.configuration().sorted() != want.sorted() {
                fail("the active states are \(machine.configuration().sorted()), not \(want.sorted())")
            }
        }
        if case .object(let wanted)? = expect.member("variables") {
            for (variable, want) in wanted {
                guard let read = machine.variables[variable] else {
                    fail("the driver publishes no variable \(variable)")
                    continue
                }
                let got = read()
                if !sameValue(byKey(got), byKey(want)) {
                    fail("variable \(variable) is \(writeJSON(got)), not \(writeJSON(want))")
                }
            }
        }
    }
}

// MARK: - A machine a step can save and restore

/// The wall-clock moment a replayed machine is saved at and restored at: one reading for both, so what a send had
/// left of its wait is what the restored machine keeps, whatever the build machine's own clock does between them.
private let scenarioWallMs: Int64 = 1_700_000_000_000

/// Starts a machine `make` makes, or restores `saved` into it, and returns it as a machine a step marked `restore`
/// can save, discard and make again from the text. `variables` names what a scenario may state of the policy a
/// machine runs, which each machine reads from its own.
func driveSaved<Policy: SavedPolicy>(
    _ make: @escaping () -> Policy,
    restoring saved: SavedState? = nil,
    variables: @escaping (Policy) -> [String: () -> JSONValue]
) -> Machine {
    let policy = make()
    var held: Engine<Policy>?
    var machine = drive(
        policy, variables: variables(policy),
        start: { engine in
            held = engine
            guard let saved else {
                startRecordingARefusal(engine)
                return
            }
            do {
                try engine.restore(saved, wallNowMs: scenarioWallMs)
            } catch {
                preconditionFailure("the saved machine was refused by the restore: \(error)")
            }
        })
    machine.restored = {
        guard let held else {
            preconditionFailure("a machine that has not started has no state to save")
        }
        return driveSaved(make, restoring: try held.save(wallNowMs: scenarioWallMs), variables: variables)
    }
    return machine
}
