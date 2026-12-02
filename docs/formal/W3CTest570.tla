---- MODULE W3CTest570 ----
\* The document resources/570/test570.scxml as the tables of AppendixD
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
        | Ev_done_2estate_2ep0s11(UNIT)
        | Ev_done_2estate_2ep0s1final(UNIT)
        | Ev_done_2estate_2ep0s2(UNIT)
        | Ev_done_2estate_2ep0s21(UNIT)
        | Ev_done_2estate_2ep0s2final(UNIT)
        | Ev_done_2estate_2epass(UNIT)
        | Ev_done_2estate_2es1(UNIT)
        | Ev_e1(UNIT)
        | Ev_e2(UNIT)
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
DocStates == {"p0", "p0s1", "p0s11", "p0s1final", "p0s2", "p0s21", "p0s2final",
              "s1", "pass", "fail"}

\* @type: Seq(Str);
DocOrder == <<"p0", "p0s1", "p0s11", "p0s1final", "p0s2", "p0s21", "p0s2final",
              "s1", "pass", "fail">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s = "p0" -> "parallel"
      [] s \in {"p0s1final", "p0s2final", "pass", "fail"} -> "final"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |->
    CASE s \in {"p0s1", "p0s2"} -> "p0"
      [] s \in {"p0s11", "p0s1final"} -> "p0s1"
      [] s \in {"p0s21", "p0s2final"} -> "p0s2"
      [] OTHER -> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("p0", {<<"done", "state", "p0s1">>}, NoCond, <<>>, "states.p0.transitions[0]"),
    Transition("p0", {<<"done", "state", "p0s2">>}, NoCond, <<"s1">>, NoContent),
    Transition("p0", {<<"timeout">>}, NoCond, <<"fail">>, NoContent),
    Transition("p0s11", {<<"e1">>}, NoCond, <<"p0s1final">>, NoContent),
    Transition("p0s21", {<<"e2">>}, NoCond, <<"p0s2final">>, NoContent),
    Transition("s1", {<<"done", "state", "p0">>}, "Var1 == 1", <<"pass">>, NoContent),
    Transition("s1", {<<"*">>}, NoCond, <<"fail">>, NoContent),
    Initial("p0s1", <<"p0s11">>, NoContent),
    Initial("p0s2", <<"p0s21">>, NoContent),
    Initial(Root, <<"p0">>, NoContent)
>>

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |->
    CASE s = "p0" -> <<"onentry p0">>
      [] OTHER -> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [Var1 |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2estate_2efail", "Ev_done_2estate_2ep0",
                 "Ev_done_2estate_2ep0s1", "Ev_done_2estate_2ep0s11",
                 "Ev_done_2estate_2ep0s1final", "Ev_done_2estate_2ep0s2",
                 "Ev_done_2estate_2ep0s21", "Ev_done_2estate_2ep0s2final",
                 "Ev_done_2estate_2epass", "Ev_done_2estate_2es1", "Ev_e1",
                 "Ev_e2", "Ev_timeout"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_done_2estate_2efail" -> <<"done", "state", "fail">>
      [] t = "Ev_done_2estate_2ep0" -> <<"done", "state", "p0">>
      [] t = "Ev_done_2estate_2ep0s1" -> <<"done", "state", "p0s1">>
      [] t = "Ev_done_2estate_2ep0s11" -> <<"done", "state", "p0s11">>
      [] t = "Ev_done_2estate_2ep0s1final" -> <<"done", "state", "p0s1final">>
      [] t = "Ev_done_2estate_2ep0s2" -> <<"done", "state", "p0s2">>
      [] t = "Ev_done_2estate_2ep0s21" -> <<"done", "state", "p0s21">>
      [] t = "Ev_done_2estate_2ep0s2final" -> <<"done", "state", "p0s2final">>
      [] t = "Ev_done_2estate_2epass" -> <<"done", "state", "pass">>
      [] t = "Ev_done_2estate_2es1" -> <<"done", "state", "s1">>
      [] t = "Ev_e1" -> <<"e1">>
      [] t = "Ev_e2" -> <<"e2">>
      [] t = "Ev_timeout" -> <<"timeout">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "p0" -> Variant("Ev_done_2estate_2ep0", UNIT)
      [] s = "p0s1" -> Variant("Ev_done_2estate_2ep0s1", UNIT)
      [] s = "p0s11" -> Variant("Ev_done_2estate_2ep0s11", UNIT)
      [] s = "p0s1final" -> Variant("Ev_done_2estate_2ep0s1final", UNIT)
      [] s = "p0s2" -> Variant("Ev_done_2estate_2ep0s2", UNIT)
      [] s = "p0s21" -> Variant("Ev_done_2estate_2ep0s21", UNIT)
      [] s = "p0s2final" -> Variant("Ev_done_2estate_2ep0s2final", UNIT)
      [] s = "s1" -> Variant("Ev_done_2estate_2es1", UNIT)
      [] s = "pass" -> Variant("Ev_done_2estate_2epass", UNIT)
      [] s = "fail" -> Variant("Ev_done_2estate_2efail", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 1" -> Holds(data.Var1 = 1)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "states.p0.transitions[0]" -> Effect([data EXCEPT !.Var1 = 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry p0" -> Effect(data, <<Variant("Ev_e1", UNIT), Variant("Ev_e2", UNIT)>>, <<>>, <<Variant("Ev_timeout", UNIT)>>, <<>>)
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
