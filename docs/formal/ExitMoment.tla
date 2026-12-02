---------------------------- MODULE ExitMoment ----------------------------
(***************************************************************************)
(* A document whose <onexit> handlers read the moment they run in, written *)
(* by hand as the tables of AppendixD.tla (docs/adr/0156, D17), since the  *)
(* generator translates neither In() nor _event.data yet:                  *)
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
(* go exits c and then p. exitStates removes c from the configuration      *)
(* right after c's own <onexit> (§scxml-D-exitStates), so In('c') is false *)
(* in p's; the block of p runs with go as _event, whose data it reads, and *)
(* after c's block, whose write it sees. Taken out, ExitOneByOne leaves c  *)
(* in the configuration until every <onexit> has run, and ExitOrder runs   *)
(* p's block first: each makes p read a moment that is not its own.        *)
(***************************************************************************)
EXTENDS DocumentTables, Effects

(*
  @typeAlias: data = {wrote: Int, cAtExit: Bool, n: Int};
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_done_2estate_2ec(UNIT)
        | Ev_done_2estate_2ep(UNIT)
        | Ev_done_2estate_2eq(UNIT)
        | Ev_go({n: Int});
  @typeAlias: call =
          Str;
*)
DocTypes == TRUE

CONSTANTS
    \* the <scxml> element, which is no state
    \* @type: Str;
    Root,
    \* the events that may come from outside
    \* @type: Set($event);
    Outside,
    \* the most of them that come
    \* @type: Int;
    MaxOutside,
    \* each comes only when the machine is settled
    \* @type: Bool;
    ArriveSettled,
    \* the tables, each given by the configuration as the definition
    \* of this module that writes it (States <- DocStates)
    \* @type: Set(Str);
    States,
    \* @type: Str -> Str;
    Kind,
    \* @type: Str -> Str;
    Parent,
    \* @type: Seq(Str);
    DocumentOrder,
    \* @type: Str -> Str;
    HistoryType,
    \* @type: Seq($row);
    Transitions,
    \* @type: Str -> Seq(Str);
    OnEntry,
    \* @type: Str -> Seq(Str);
    OnExit,
    \* @type: $data;
    Data0,
    \* @type: Str;
    BindData,
    \* @type: Str -> Seq(Str);
    EventName,
    \* @type: $event;
    NoEvent,
    \* @type: Str -> $event;
    Done,
    \* @type: $structure;
    Structure,
    \* @type: Bool;
    ExitOrder,
    \* @type: Bool;
    EntryOrder,
    \* @type: Bool;
    RemoveConflicts,
    \* @type: Bool;
    EnterAncestors,
    \* @type: Bool;
    FillParallel,
    \* @type: Bool;
    RecordHistory,
    \* @type: Bool;
    DeepHistory,
    \* @type: Bool;
    DoneCompound,
    \* @type: Bool;
    DoneParallel,
    \* @type: Bool;
    RunToCompletion,
    \* @type: Bool;
    ExitOneByOne

VARIABLES
    \* @type: Set(Str);
    configuration,
    \* @type: Str -> Set(Str);
    historyValue,
    \* @type: $data;
    datamodel,
    \* @type: Seq($event);
    internalQueue,
    \* @type: Seq($event);
    externalQueue,
    \* @type: Seq($event);
    delayed,
    \* @type: $event;
    currentEvent,
    \* @type: Str;
    phase,
    \* @type: {exited: Seq(Str), fired: Seq(Int), entered: Seq(Str), called: Seq($call)};
    told,
    \* @type: Int;
    arrived,
    \* @type: Str;
    outcome

\* @type: Set(Str);
DocStates == {"p", "c", "q"}

\* @type: Seq(Str);
DocOrder == <<"p", "c", "q">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |-> "state"]

\* @type: Str -> Str;
DocParent ==
    [s \in DocStates |->
    CASE s = "c" -> "p"
      [] OTHER -> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("p", {<<"go">>}, NoCond, <<"q">>, NoContent),
    Initial("p", <<"c">>, NoContent),
    Initial(Root, <<"p">>, NoContent)
>>

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* @type: Str -> Seq(Str);
DocOnEntry ==
    [s \in DocStates |->
    CASE s = "p" -> <<"onentry p">>
      [] OTHER -> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit ==
    [s \in DocStates |->
    CASE s = "p" -> <<"onexit p">>
      [] s = "c" -> <<"onexit c">>
      [] OTHER -> <<>>]

\* @type: $data;
DocData0 == [wrote |-> 0, cAtExit |-> FALSE, n |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2estate_2ec", "Ev_done_2estate_2ep", "Ev_done_2estate_2eq",
                 "Ev_go"}

\* @type: Str -> Seq(Str);
DocEventName ==
    [t \in DocEventTags |->
    CASE t = "Ev_done_2estate_2ec" -> <<"done", "state", "c">>
      [] t = "Ev_done_2estate_2ep" -> <<"done", "state", "p">>
      [] t = "Ev_done_2estate_2eq" -> <<"done", "state", "q">>
      [] t = "Ev_go" -> <<"go">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone ==
    [s \in DocStates |->
    CASE s = "c" -> Variant("Ev_done_2estate_2ec", UNIT)
      [] s = "p" -> Variant("Ev_done_2estate_2ep", UNIT)
      [] OTHER -> Variant("Ev_done_2estate_2eq", UNIT)]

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
    Guard <- DocGuard,
    Execute <- DocExecute,
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure

ASSUME TablesHold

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
    Guard <- DocGuard,
    Execute <- DocExecute,
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure,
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
