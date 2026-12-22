---------------------------- MODULE ExitMoment ----------------------------
(***************************************************************************)
(* A document whose <onexit> handlers read the moment they run in, written *)
(* by hand (docs/adr/0156, D17), since the generator translates neither    *)
(* In() nor _event.data yet:                                               *)
(*                                                                         *)
(*   <scxml initial="p">                                                   *)
(*     <datamodel> wrote = 0, cAtExit = false, n = 0 </datamodel>          *)
(*     <state id="p" initial="c">                                          *)
(*       <onentry> <raise event="go"> with data n = 7 </onentry>           *)
(*       <onexit> cAtExit = In('c'); n = _event.data.n </onexit>           *)
(*       <transition event="go" target="q"/>                               *)
(*       <state id="c"> <onexit> wrote = 1 </onexit> </state>              *)
(*     </state>                                                            *)
(*     <state id="q"/>                                                     *)
(*   </scxml>                                                              *)
(*                                                                         *)
(* ExitMomentFlat.tla holds the tables and Appendix D evaluated over them, *)
(* as `sce-codegen model --flat` writes a document's flat module. This     *)
(* module instantiates AppendixD.tla over the same tables as the reference *)
(* (Ref) and as the promise, and checks that every step of the flat module *)
(* is the reference's (Refines).                                           *)
(*                                                                         *)
(* go exits c and then p. exitStates removes c from the configuration      *)
(* right after c's own <onexit> (§scxml-D-exitStates), so In('c') is false *)
(* in p's; the block of p runs with go as _event, whose data it reads, and *)
(* after c's block, whose write it sees. Taken out, ExitOneByOne leaves c  *)
(* in the configuration until every <onexit> has run, and ExitOrder runs   *)
(* p's block first: each makes p read a moment that is not its own.        *)
(***************************************************************************)
EXTENDS ExitMomentFlat

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* Appendix D's Guard, Execute and Invoke, which read the configuration as a
\* set, over the document's, which read it as the flat module holds it, and
\* its Sample, the document's, which reads none.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, [s \in FlatStates |-> s \in conf])

\* @type: (Str, $data, $event, Set(Str), Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf, pending) ==
    DocExecute(block, data, event, [s \in FlatStates |-> s \in conf], pending)

\* @type: (Str, $data, $event, Set(Str), $services) => Set({intq: Seq($event), extq: Seq($event), wait: Seq({state: Str, events: Seq($event)}), services: $services, kept: Bool, cut: Bool});
RefInvoke(state, data, event, conf, sv) ==
    DocInvoke(state, data, event, [s \in FlatStates |-> s \in conf], sv)

\* @type: (Bool, $data) => Set($data);
RefSample(start, data) == DocSample(start, data)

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
    Sample <- RefSample

ASSUME Ref!TablesHold

\* Appendix D with every part in, over the same tables: what each part taken
\* out must break, beside the invariant it names.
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
    CallsComplete <- TRUE,
    BoundInBytes <- TRUE,
    AdditionChecked <- TRUE,
    TruncatedQuotient <- TRUE,
    PutInPlace <- TRUE,
    WalkInPutOrder <- TRUE,
    FailureEndsBlock <- TRUE

\* A machine and a step's result of the flat module as AppendixD.tla holds
\* them: the configuration and the history values as the sets their
\* characteristic functions are.
LiftMachine(m) ==
    [m EXCEPT !.conf = {s \in FlatStates : m.conf[s]},
              !.hist = [h \in FlatHistories |-> {s \in FlatStates : m.hist[h][s]}]]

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
=============================================================================
