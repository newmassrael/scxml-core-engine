---- MODULE W3CTest403c ----
\* The document resources/403/test403c.scxml as the tables of AppendixD
\* (docs/adr/0115, D7), written by `sce-codegen model`: regenerate it, never
\* edit it. Row r of DocTransitions is the transition the generated code
\* numbers r - 1 (sce-build/src/document_tables.rs): the written
\* transitions by state in document order, then the initial transition of
\* each compound state, the default transition of each <history>, and the
\* document's own. A block of executable content is named by where it is
\* written, and a condition by its expression. An event is a variant whose
\* tag is its name written as an identifier (docs/adr/0156, D17).
EXTENDS DocumentTables, Effects

(*
  @typeAlias: data = {Var1: Int};
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_done_2estate_2efail(UNIT)
        | Ev_done_2estate_2ep0(UNIT)
        | Ev_done_2estate_2ep0s1(UNIT)
        | Ev_done_2estate_2ep0s2(UNIT)
        | Ev_done_2estate_2ep0s3(UNIT)
        | Ev_done_2estate_2ep0s4(UNIT)
        | Ev_done_2estate_2epass(UNIT)
        | Ev_done_2estate_2es0(UNIT)
        | Ev_done_2estate_2es1(UNIT)
        | Ev_event1(UNIT)
        | Ev_event2(UNIT)
        | Ev_timeout(UNIT);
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
DocStates == {"s0", "p0", "p0s1", "p0s2", "p0s3", "p0s4", "s1", "pass", "fail"}

\* @type: Seq(Str);
DocOrder == <<"s0", "p0", "p0s1", "p0s2", "p0s3", "p0s4", "s1", "pass",
              "fail">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s = "p0" -> "parallel"
      [] s \in {"pass", "fail"} -> "final"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |->
    CASE s = "p0" -> "s0"
      [] s \in {"p0s1", "p0s2", "p0s3", "p0s4"} -> "p0"
      [] OTHER -> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("s0", {<<"event2">>}, NoCond, <<"fail">>, NoContent),
    Transition("s0", {<<"timeout">>}, NoCond, <<"fail">>, NoContent),
    Transition("p0s1", {<<"event1">>}, NoCond, <<>>, NoContent),
    Transition("p0s1", {<<"event2">>}, NoCond, <<>>, NoContent),
    Transition("p0s2", {<<"event1">>}, NoCond, <<"p0s1">>, "states.p0s2.transitions[0]"),
    Transition("p0s3", {<<"event1">>}, NoCond, <<"fail">>, NoContent),
    Transition("p0s3", {<<"event2">>}, NoCond, <<"s1">>, NoContent),
    Transition("p0s4", {<<"*">>}, NoCond, <<>>, "states.p0s4.transitions[0]"),
    Transition("s1", {}, "Var1 == 2", <<"pass">>, NoContent),
    Transition("s1", {}, NoCond, <<"fail">>, NoContent),
    Initial("s0", <<"p0">>, NoContent),
    Initial(Root, <<"s0">>, NoContent)
>>

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |->
    CASE s = "s0" -> <<"onentry s0">>
      [] OTHER -> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [Var1 |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2estate_2efail", "Ev_done_2estate_2ep0",
                 "Ev_done_2estate_2ep0s1", "Ev_done_2estate_2ep0s2",
                 "Ev_done_2estate_2ep0s3", "Ev_done_2estate_2ep0s4",
                 "Ev_done_2estate_2epass", "Ev_done_2estate_2es0",
                 "Ev_done_2estate_2es1", "Ev_event1", "Ev_event2",
                 "Ev_timeout"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_done_2estate_2efail" -> <<"done", "state", "fail">>
      [] t = "Ev_done_2estate_2ep0" -> <<"done", "state", "p0">>
      [] t = "Ev_done_2estate_2ep0s1" -> <<"done", "state", "p0s1">>
      [] t = "Ev_done_2estate_2ep0s2" -> <<"done", "state", "p0s2">>
      [] t = "Ev_done_2estate_2ep0s3" -> <<"done", "state", "p0s3">>
      [] t = "Ev_done_2estate_2ep0s4" -> <<"done", "state", "p0s4">>
      [] t = "Ev_done_2estate_2epass" -> <<"done", "state", "pass">>
      [] t = "Ev_done_2estate_2es0" -> <<"done", "state", "s0">>
      [] t = "Ev_done_2estate_2es1" -> <<"done", "state", "s1">>
      [] t = "Ev_event1" -> <<"event1">>
      [] t = "Ev_event2" -> <<"event2">>
      [] t = "Ev_timeout" -> <<"timeout">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "s0" -> Variant("Ev_done_2estate_2es0", UNIT)
      [] s = "p0" -> Variant("Ev_done_2estate_2ep0", UNIT)
      [] s = "p0s1" -> Variant("Ev_done_2estate_2ep0s1", UNIT)
      [] s = "p0s2" -> Variant("Ev_done_2estate_2ep0s2", UNIT)
      [] s = "p0s3" -> Variant("Ev_done_2estate_2ep0s3", UNIT)
      [] s = "p0s4" -> Variant("Ev_done_2estate_2ep0s4", UNIT)
      [] s = "s1" -> Variant("Ev_done_2estate_2es1", UNIT)
      [] s = "pass" -> Variant("Ev_done_2estate_2epass", UNIT)
      [] s = "fail" -> Variant("Ev_done_2estate_2efail", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 2" -> Holds(data.Var1 = 2)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "states.p0s2.transitions[0]" -> Effect(data, <<Variant("Ev_event2", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "states.p0s4.transitions[0]" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry s0" -> Effect(data, <<Variant("Ev_event1", UNIT)>>, <<>>, <<Variant("Ev_timeout", UNIT)>>, <<>>)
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

\* The test's verdict: the session never ends in fail, and it ends in pass.
NeverFails == outcome # "fail"
Passes == <>(outcome = "pass")
====
