---- MODULE StaticWrappingCounter ----
\* The document sce-build/tests/fixtures/static_datamodel/static_wrapping_counter.scxml checked against AppendixD (docs/adr/0115,
\* D7), written by `sce-codegen model`: regenerate it, never edit it. The
\* module StaticWrappingCounterFlat holds the document's tables and AppendixD
\* evaluated over them (docs/adr/0156, D17); this one derives what the
\* semantics reads beside the tables, instantiates it over them as the
\* reference and as the promise, and checks that each step of the flat
\* module is the reference's (Refines).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS StaticWrappingCounterFlat

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* Appendix D's Guard, Execute and Invoke, which read the configuration as a set,
\* over the document's, which read it as the record the flat module holds, and
\* its Sample, the document's, which reads none.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, ConfRecord(conf))

\* @type: (Str, $data, $event, Set(Str), Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf, pending) ==
    DocExecute(block, data, event, ConfRecord(conf), pending)

\* @type: (Str, $data, $event, Set(Str), $services) => Set({intq: Seq($event), extq: Seq($event), wait: Seq({state: Str, events: Seq($event)}), services: $services, kept: Bool, cut: Bool});
RefInvoke(state, data, event, conf, sv) ==
    DocInvoke(state, data, event, ConfRecord(conf), sv)

\* @type: (Bool, $data) => Set($data);
RefSample(start, data) ==
    DocSample(start, data)

\* Appendix D over the tables (docs/adr/0156, D17): the reference each step
\* of the flat module is checked against.
Ref == INSTANCE AppendixD WITH
    States <- DocStates,
    Kind <- DocKind,
    Parent <- DocParent,
    DocumentOrder <- DocOrder,
    HistoryType <- DocHistoryType,
    Transitions <- DocTransitions,
    OnEntry <- DocOnEntry,
    OnExit <- DocOnExit,
    Data0 <- DocData0,
    BindData <- DocBindData,
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure,
    Invokers <- DocInvokers,
    ServicesStart <- DocServicesStart,
    Takers <- DocTakers,
    Guard <- RefGuard,
    Execute <- RefExecute,
    Invoke <- RefInvoke,
    Sample <- RefSample,
    internalQueue <- QueueSeq(internalQueue),
    externalQueue <- QueueSeq(externalQueue),
    delayed <- DelayedSeq(delayed)

ASSUME Ref!TablesHold

\* Appendix D with every part in, over the same tables: what each part taken
\* out must break, beside the invariant it names. The parts of the value
\* modules are the run's, as in the reference: Appendix D reads none of
\* them, and the document's operators it is given read them.
Promise == INSTANCE AppendixD WITH
    States <- DocStates,
    Kind <- DocKind,
    Parent <- DocParent,
    DocumentOrder <- DocOrder,
    HistoryType <- DocHistoryType,
    Transitions <- DocTransitions,
    OnEntry <- DocOnEntry,
    OnExit <- DocOnExit,
    Data0 <- DocData0,
    BindData <- DocBindData,
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure,
    Invokers <- DocInvokers,
    ServicesStart <- DocServicesStart,
    Takers <- DocTakers,
    Guard <- RefGuard,
    Execute <- RefExecute,
    Invoke <- RefInvoke,
    Sample <- RefSample,
    internalQueue <- QueueSeq(internalQueue),
    externalQueue <- QueueSeq(externalQueue),
    delayed <- DelayedSeq(delayed),
    ExitOrder <- TRUE,
    EntryOrder <- TRUE,
    RemoveConflicts <- TRUE,
    EnterAncestors <- TRUE,
    FillParallel <- TRUE,
    RecordHistory <- TRUE,
    DeepHistory <- TRUE,
    DoneCompound <- TRUE,
    DoneParallel <- TRUE,
    RunToCompletion <- TRUE,
    ExitOneByOne <- TRUE,
    EntryUpToActive <- TRUE,
    HistoryEntryInactive <- TRUE,
    CallsComplete <- TRUE

\* A machine and a step's result of the flat module as AppendixD.tla holds
\* them: the configuration and the history values as the sets their records
\* stand for, and each queue as the sequence its slots hold.
LiftMachine(m) ==
    [m EXCEPT !.conf = ConfSet(m.conf),
              !.hist = HistSets(m.hist),
              !.intq = QueueSeq(m.intq),
              !.extq = QueueSeq(m.extq),
              !.delayed = DelayedSeq(m.delayed),
              !.armed = DelayedSeq(m.armed)]

LiftResult(r) == [r EXCEPT !.m = LiftMachine(r.m)]

\* Each step of the flat module is the reference's: the same guards, the same
\* results where a guard holds, the same cut, and the same predicates of the
\* state (translation validation: Pnueli, Siegel and Singerman, TACAS 1998).
Agrees ==
    /\ CanStart = Ref!CanStart
    /\ CanEventless = Ref!CanEventless
    /\ CanInternal = Ref!CanInternal
    /\ CanExternal = Ref!CanExternal
    /\ CanStop = Ref!CanStop
    /\ CutHere = Ref!CutHere
    /\ CanStart => LiftResult(StartResult) = Ref!StartResult
    /\ CanEventless => LiftResult(EventlessResult) = Ref!EventlessResult
    /\ CanInternal => LiftResult(InternalResult) = Ref!InternalResult
    /\ CanExternal => LiftResult(ExternalResult) = Ref!ExternalResult
    /\ CanStop => LiftResult(StopResult) = Ref!StopResult
    /\ CanStop => StopOutcome = Ref!StopOutcome
    /\ CanInvoke = Ref!CanInvoke
    /\ CanInvoke => InvokeAnswers = Ref!InvokeAnswers
    /\ CallsKeepPreconditions = Ref!CallsKeepPreconditions
    /\ CanComplete = Ref!CanComplete
    /\ \A e \in Outside : Handed(e) = Ref!Handed(e)
    /\ Settled = Ref!Settled
    /\ MacrostepDone(Machine) = Ref!MacrostepDone(Ref!Machine)
    /\ StepEnabled = Ref!StepEnabled
    /\ LegalConfiguration = Ref!LegalConfiguration
    /\ ChildrenExitFirst = Ref!ChildrenExitFirst
    /\ ParentsEnterFirst = Ref!ParentsEnterFirst

\* The flat module's behaviours are Appendix D's with every part in, and it
\* agrees with the reference at every state. Agrees is a predicate of the
\* state alone, so []Agrees is Agrees /\ [][Agrees']_vars: a step that leaves
\* vars as they are keeps it, and every other step reaches a state where it
\* holds. It is written as the predicate of every state because TLC
\* evaluates a primed expression without the cache its unprimed evaluation
\* fills, so Agrees' would run the reference's folds again at every step:
\* the reason AppendixD.tla's LiveSpec reads StepEnabled and not ENABLED.
Refines == Promise!Spec /\ []Agrees
====
