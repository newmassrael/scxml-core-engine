// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceRuntime

// The trace port's steps, their writer and the recorder the engine fills (docs/adr/0115, D4 and D8),
// held to the cases of the Rust runtime's `trace_port` module and of the C11 runtime's
// `c11_unit_trace_port`, so the three lanes write one run in one layout.

private func step(_ kind: TraceStepKind) -> TraceStep {
    TraceStep(
        kind: kind,
        event: "go.on",
        fired: [TraceFired(source: "s0", index: 2)],
        exited: ["s01", "s0"],
        entered: ["s1"],
        configuration: ["s1"],
        outcome: "pass",
        data: #"{"n":1}"#,
        datamodel: #"{"x":1}"#,
        called: [TraceCall(name: "beep", arguments: #"{"n":2}"#), TraceCall(name: "reset")]
    )
}

/// `step` with nothing said of its data.
private func bare(_ kind: TraceStepKind) -> TraceStep {
    var bare = step(kind)
    bare.data = nil
    bare.datamodel = nil
    bare.called = []
    return bare
}

/// What the steps of `step` say of their data, as the format writes it (docs/adr/0156, D17).
private let said =
    #", "datamodel": {"x":1}, "called": [{"name": "beep", "arguments": {"n":2}}, {"name": "reset", "arguments": null}]"#

/// Each kind writes the fields the format asks of it, in its order, the data of each step among them
/// (docs/adr/0156, D17). Turns red if a field is dropped, moved, or written for a kind that has none.
@Test func eachKindWritesTheFieldsTheFormatAsksOfIt() {
    #expect(step(.start).toJSON() == #"{"kind": "start", "entered": ["s1"], "configuration": ["s1"]"# + said + "}")
    #expect(
        step(.eventless).toJSON()
            == #"{"kind": "eventless", "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]"#
            + said + "}"
    )
    #expect(
        step(.internal).toJSON()
            == #"{"kind": "internal", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]"#
            + said + "}"
    )
    #expect(
        step(.external).toJSON()
            == #"{"kind": "external", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]"#
            + said + "}"
    )
    #expect(step(.stop).toJSON() == #"{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass""# + said + "}")
    var unended = bare(.stop)
    unended.outcome = nil
    #expect(
        unended.toJSON()
            == #"{"kind": "stop", "exited": ["s01", "s0"], "outcome": null, "datamodel": null, "called": []}"#
    )
    #expect(
        bare(.external).toJSON()
            == #"{"kind": "external", "event": "go.on", "data": null, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"], "datamodel": null, "called": []}"#
    )
}

@Test func aTraceIsWrittenWithItsVersionAndLaneOneStepToALine() {
    var trace = RunTrace()
    #expect(trace.toJSON() == "{\n  \"version\": 3,\n  \"lane\": \"swift\",\n  \"steps\": []\n}\n")
    trace.push(bare(.start))
    trace.push(bare(.stop))
    #expect(
        trace.toJSON()
            == "{\n  \"version\": 3,\n  \"lane\": \"swift\",\n  \"steps\": [\n    "
            + #"{"kind": "start", "entered": ["s1"], "configuration": ["s1"], "datamodel": null, "called": []}"#
            + ",\n    "
            + #"{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass", "datamodel": null, "called": []}"#
            + "\n  ]\n}\n"
    )
    #expect(trace.steps.count == 2)
}

@Test func aNameIsWrittenAsAJsonString() {
    let quoted = TraceStep(kind: .start, entered: [#"a"b\c"#])
    #expect(
        quoted.toJSON()
            == #"{"kind": "start", "entered": ["a\"b\\c"], "configuration": [], "datamodel": null, "called": []}"#
    )
}

/// What a recorder hands back once a step closes, told to its port as the engine tells it.
private func closeAndTell(
    _ recorder: inout TraceRecorder,
    configuration: [String],
    outcome: String?,
    datamodel: String? = nil
) {
    if let told = recorder.close(configuration: configuration, outcome: outcome, datamodel: datamodel) {
        told.port(told.step)
    }
}

/// A recorder tells its port each step once the step ends, with what was added between, the calls
/// the step made and the variables it left among them, and the configuration only of a step that
/// leaves one.
@Test func aRecorderTellsItsPortEachStepOnceItEnds() {
    var told: [TraceStep] = []
    var recorder = TraceRecorder()
    recorder.set { told.append($0) }

    recorder.begin(.internal, event: "e", data: #"{"n":3}"#)
    #expect(recorder.isOpen)
    recorder.fired(source: "s0", index: 1)
    recorder.exited("s0")
    recorder.entered("s1")
    recorder.called("beep", #"{"n":2}"#)
    recorder.called("reset", nil)
    #expect(told.isEmpty, "told only once it ends")
    closeAndTell(&recorder, configuration: ["s1"], outcome: "ignored", datamodel: #"{"x":1}"#)
    #expect(!recorder.isOpen)

    recorder.begin(.stop, event: nil, data: nil)
    recorder.exited("s1")
    closeAndTell(&recorder, configuration: ["ignored"], outcome: "pass")

    #expect(
        told == [
            TraceStep(
                kind: .internal,
                event: "e",
                fired: [TraceFired(source: "s0", index: 1)],
                exited: ["s0"],
                entered: ["s1"],
                configuration: ["s1"],
                data: #"{"n":3}"#,
                datamodel: #"{"x":1}"#,
                called: [TraceCall(name: "beep", arguments: #"{"n":2}"#), TraceCall(name: "reset")]
            ),
            TraceStep(kind: .stop, exited: ["s1"], outcome: "pass"),
        ]
    )
}

/// With no port set nothing is opened, no name is asked for, and what the engine adds is kept
/// nowhere; a cleared port is told nothing more.
@Test func aRecorderWithNoPortKeepsNothing() {
    var asked = 0
    func named(_ name: String) -> String {
        asked += 1
        return name
    }
    var recorder = TraceRecorder()
    recorder.begin(.start, event: named("e"), data: named("{}"))
    #expect(!recorder.isOpen)
    recorder.entered(named("s0"))
    recorder.fired(source: named("s0"), index: 0)
    recorder.called("beep", nil)
    #expect(recorder.close(configuration: ["s0"], outcome: nil, datamodel: named("{}")).map { $0.step } == nil)
    #expect(asked == 0, "a recorder with no port asked for \(asked) name(s)")

    var told = 0
    recorder.set { _ in told += 1 }
    recorder.begin(.start, event: nil, data: nil)
    recorder.clear()
    #expect(!recorder.isOpen)
    closeAndTell(&recorder, configuration: ["s0"], outcome: nil)
    #expect(told == 0)
}

/// docs/adr/0156, D17: an event step says the data its delivery carried, the JSON written again as
/// one compact value with each number in the spelling it came in, nothing for a delivery that
/// carried nothing, and a text that is no JSON as the string it is. Turns red if the data are
/// dropped, rewritten into another form, or guessed at.
@Test func anEventStepSaysTheDataItsDeliveryCarried() {
    #expect(
        saidData(#"{ "amount" : 200, "who": "a\u0062", "total": "18446744073709551615" }"#)
            == #"{"amount":200,"who":"ab","total":"18446744073709551615"}"#
    )
    #expect(saidData("") == nil)
    #expect(saidData("not json") == #""not json""#)
}
