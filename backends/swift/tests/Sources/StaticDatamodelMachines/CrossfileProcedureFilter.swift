// SCE-GENERATED — DO NOT EDIT
// source-hash: c22e69430d8310a5ad3c32e2db53ee8982a2347061d6b9318fce229a6a6acdda
// source: crossfile_procedure_filter.scxml
// SCE-MAP: crossfile_procedure_filter.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="procedure")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// An event-driven procedure: a class that states the policy of a state machine (its states and
// events, the entry action of each state, the transition each takes on each event) and adopts the
// runtime's `ProcedureStateMachine`, whose `runToCompletion` runs it. It supports <onentry>/<send>,
// event-driven <transition>, <assign> and <donedata>. A pure decision tree, with no events and no
// sends, runs by the transitions that name no event.
//
// A service address is sent as text: an integer in decimal, a string as written.
//
// The states and the events are enumerations nested in the class. A file-level enumeration of one
// name would be declared again by every procedure of the module, which is one SwiftPM target.

import SceForgeRuntime

public final class CrossfileProcedureFilter: ProcedureStateMachine {
    public enum State {
        case sample
        case done
    }

    public enum Event {
        case noEvent
        case errorExecution
        case fail
        case ok
    }

    public var serviceHandler: ProcedureServiceHandler?
    public var doneData: [String: String] = [:]
    public var pendingEventData = ""

    private var vRawSample: Double = 0.0
    private var vSmoothed: Double = 0.0
    private let vSmoother = FilterLowPass()

    public init() {}

    public func setRawSample(_ value: Double) {
        self.vRawSample = value
    }

    public func initialState() -> State { .sample }

    public func isFinal(_ state: State) -> Bool {
        if state == .done { return true }
        return false
    }

    public func finalStateName(_ state: State) -> String {
        if state == .done { return "done" }
        return ""
    }

    public func executeEntryActions(_ state: State) -> (event: Event, data: String) {
        if state == .done {
            doneData["result"] = String(describing: "success")
        }
        return (.noEvent, "")
    }

    public func processTransition(_ state: State, _ event: Event) -> ProcedureTransition<State>? {
        if state == .sample {
            if event == .noEvent {
                return ProcedureTransition(target: .done, index: 0, hasAssigns: true)
            }
        }
        return nil
    }

    // Answers nil for the normal flow. An event it answers was raised by an assign-time check (a
    // bytes value past the cap of its variable), and the run loop handles it in the source state.
    public func executeTransitionActions(_ source: State, _ index: Int) -> Event? {
        if source == .sample {
            if index == 0 {
                vSmoothed = self.vSmoother.update(vRawSample)
            }
        }
        return nil
    }

    /// Runs a procedure over `serviceHandler` with the helpers and the inputs it names.
    public static func execute(
        _ serviceHandler: @escaping ProcedureServiceHandler,
        _ vRawSample: Double
    ) -> ProcedureRunResult {
        let sceMachine = CrossfileProcedureFilter()
        sceMachine.serviceHandler = serviceHandler
        sceMachine.setRawSample(vRawSample)
        return sceMachine.runToCompletion()
    }
}
