// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import SceRuntime
import Testing

@testable import StaticDatamodelMachines

// What the trace port of a `sce-static` machine says of the data at each step (docs/adr/0156, D17),
// on the Swift lane. The twin of the Rust lane's
// `the_trace_port_says_the_datamodel_and_the_calls_of_each_step`, the C11 lane's
// `c11_integration_traced_static_run` and the Go lane's `TestATracedStaticRunSaysItsData`, on the
// same document and the same events, so the lanes are held to one text of each step.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_host_call.scxml

@Suite struct ATracedStaticRunSaysItsData {
    /// Each step of a traced run of `static_host_call` says the variables it left, in the form a
    /// saved state writes them, an absent optional as `null`, and the calls of the host it made, each
    /// act by its name with its arguments in that form, told once and of the step that made it; every
    /// call still reaches the host, and a cleared port gives the machine its host back. Turns red if
    /// a step says no datamodel or another form of it, a call is told twice, of another step or not
    /// at all, an argument is told in another form, or the host the machine calls in place of its own
    /// does not hand a call on.
    @Test func eachStepSaysTheVariablesItLeftAndTheCallsItMade() throws {
        let host = RecordingStaticHostCallActions()
        let engine = Engine(policy: StaticHostCallPolicy(actions: host))
        engine.setClock(ManualClock())
        var trace = RunTrace()
        engine.setTracePort { trace.push($0) }
        try engine.initialize()
        for event in ["plan", "retry"] {
            engine.raiseExternalByName(event)
            engine.step()
        }

        let want = [
            #"{"kind": "start", "entered": ["idle"], "configuration": ["idle"], "datamodel": {"attempts":0,"due":null,"urgent":null}, "called": [{"name": "showAttempts", "arguments": {"count":0,"exhausted":false}}]}"#,
            #"{"kind": "external", "event": "plan", "data": null, "fired": [{"source": "idle", "index": 1}], "exited": [], "entered": [], "configuration": ["idle"], "datamodel": {"attempts":0,"due":7,"urgent":null}, "called": [{"name": "showDue", "arguments": {"day":7,"urgent":null}}]}"#,
            #"{"kind": "external", "event": "retry", "data": null, "fired": [{"source": "idle", "index": 0}], "exited": ["idle"], "entered": ["idle"], "configuration": ["idle"], "datamodel": {"attempts":1,"due":7,"urgent":null}, "called": [{"name": "showAttempts", "arguments": {"count":1,"exhausted":false}}]}"#,
        ]
        #expect(trace.steps.map { $0.toJSON() } == want, "the steps the trace port was told")
        let handed: [RecordingStaticHostCallActions.Call] = [
            .showAttempts(0, false),
            .showDue(7, nil),
            .showAttempts(1, false),
        ]
        #expect(host.calls == handed, "the host is handed every call the machine made")

        // A cleared port gives the machine its host back: the host is still handed each call,
        // and no step is told.
        engine.clearTracePort()
        engine.raiseExternalByName("escalate")
        engine.step()
        #expect(trace.steps.count == want.count, "a cleared port is told no step")
        #expect(host.calls == handed + [.showDue(7, true)], "with the port cleared the host is handed each call")
    }
}
