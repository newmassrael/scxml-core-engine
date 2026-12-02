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

\* Appendix D's Guard and Execute, which read the configuration as a set,
\* over the document's, which read it as the flat module holds it.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, [s \in FlatStates |-> s \in conf])

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf) ==
    DocExecute(block, data, event, [s \in FlatStates |-> s \in conf])

\* No transition of the document has a condition.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) == Holds(FALSE)

\* The <onexit> of p reads In('c') in the configuration it is handed and
\* _event.data.n in the event it is handed, as they are when it runs.
\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "onentry p" -> Raised(data, Variant("Ev_go", [n |-> 7]))
      [] block = "onexit c" -> Unchanged([data EXCEPT !.wrote = 1])
      [] block = "onexit p" ->
             Unchanged([data EXCEPT !.cAtExit = "c" \in conf,
                                    !.n = VariantGetOrElse("Ev_go", event, [n |-> 0]).n])
      [] OTHER -> Unchanged(data)

\* Appendix D over the tables (docs/adr/0156, D17).
INSTANCE AppendixD WITH
    Guard <- DocGuard,
    Execute <- DocExecute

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
    Guard <- RefGuard,
    Execute <- RefExecute

ASSUME Ref!TablesHold

\* Appendix D with every part in, over the same tables: what each part taken
\* out must break, beside the invariant it names.
Promise == INSTANCE AppendixD WITH
    Guard <- DocGuard,
    Execute <- DocExecute,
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
    BoundInBytes <- TRUE,
    AdditionChecked <- TRUE,
    TruncatedQuotient <- TRUE,
    PutInPlace <- TRUE,
    WalkInPutOrder <- TRUE,
    FailureEndsBlock <- TRUE
Refines == Promise!Spec

\* Once go has been taken, p's <onexit> read the moment it ran in: c already
\* gone from the configuration, c's write done, and go's data.
\* @type: Bool;
MomentRead ==
    "q" \in configuration =>
        /\ ~datamodel.cAtExit
        /\ datamodel.n = 7
        /\ datamodel.wrote = 1
=============================================================================
