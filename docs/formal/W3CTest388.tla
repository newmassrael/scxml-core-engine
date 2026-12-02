---- MODULE W3CTest388 ----
\* The document resources/388/test388.scxml as the tables of AppendixD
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
        | Ev_done_2estate_2epass(UNIT)
        | Ev_done_2estate_2es0(UNIT)
        | Ev_done_2estate_2es01(UNIT)
        | Ev_done_2estate_2es011(UNIT)
        | Ev_done_2estate_2es012(UNIT)
        | Ev_done_2estate_2es02(UNIT)
        | Ev_done_2estate_2es021(UNIT)
        | Ev_done_2estate_2es022(UNIT)
        | Ev_done_2estate_2es1(UNIT)
        | Ev_done_2estate_2es2(UNIT)
        | Ev_entering(UNIT)
        | Ev_entering_2es011(UNIT)
        | Ev_entering_2es012(UNIT)
        | Ev_entering_2es021(UNIT)
        | Ev_entering_2es022(UNIT)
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
DocStates == {"s0", "s0HistShallow", "s0HistDeep", "s01", "s011", "s012",
              "s02", "s021", "s022", "s1", "s2", "pass", "fail"}

\* @type: Seq(Str);
DocOrder == <<"s0", "s0HistShallow", "s0HistDeep", "s01", "s011", "s012",
              "s02", "s021", "s022", "s1", "s2", "pass", "fail">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s \in {"s0HistShallow", "s0HistDeep"} -> "history"
      [] s \in {"pass", "fail"} -> "final"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |->
    CASE s \in {"s0HistShallow", "s0HistDeep", "s01", "s02"} -> "s0"
      [] s \in {"s011", "s012"} -> "s01"
      [] s \in {"s021", "s022"} -> "s02"
      [] OTHER -> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {"s0HistDeep", "s0HistShallow"} |->
    CASE h = "s0HistDeep" -> "deep"
      [] OTHER -> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("s0", {<<"entering", "s012">>}, "Var1 == 1", <<"s1">>, "states.s0.transitions[0]"),
    Transition("s0", {<<"entering", "s012">>}, "Var1 == 2", <<"s2">>, NoContent),
    Transition("s0", {<<"entering">>}, "Var1 == 2", <<"fail">>, NoContent),
    Transition("s0", {<<"entering", "s011">>}, "Var1 == 3", <<"pass">>, NoContent),
    Transition("s0", {<<"entering">>}, "Var1 == 3", <<"fail">>, NoContent),
    Transition("s0", {<<"timeout">>}, NoCond, <<"fail">>, NoContent),
    Transition("s1", {}, NoCond, <<"s0HistDeep">>, NoContent),
    Transition("s2", {}, NoCond, <<"s0HistShallow">>, NoContent),
    Initial("s0", <<"s01">>, NoContent),
    Initial("s01", <<"s011">>, NoContent),
    Initial("s02", <<"s021">>, NoContent),
    HistoryDefault("s0HistDeep", <<"s022">>, NoContent),
    HistoryDefault("s0HistShallow", <<"s02">>, NoContent),
    Initial(Root, <<"s012">>, NoContent)
>>

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |->
    CASE s = "s0" -> <<"onentry s0">>
      [] s = "s011" -> <<"onentry s011">>
      [] s = "s012" -> <<"onentry s012">>
      [] s = "s021" -> <<"onentry s021">>
      [] s = "s022" -> <<"onentry s022">>
      [] OTHER -> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [Var1 |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2estate_2efail", "Ev_done_2estate_2epass",
                 "Ev_done_2estate_2es0", "Ev_done_2estate_2es01",
                 "Ev_done_2estate_2es011", "Ev_done_2estate_2es012",
                 "Ev_done_2estate_2es02", "Ev_done_2estate_2es021",
                 "Ev_done_2estate_2es022", "Ev_done_2estate_2es1",
                 "Ev_done_2estate_2es2", "Ev_entering", "Ev_entering_2es011",
                 "Ev_entering_2es012", "Ev_entering_2es021",
                 "Ev_entering_2es022", "Ev_timeout"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_done_2estate_2efail" -> <<"done", "state", "fail">>
      [] t = "Ev_done_2estate_2epass" -> <<"done", "state", "pass">>
      [] t = "Ev_done_2estate_2es0" -> <<"done", "state", "s0">>
      [] t = "Ev_done_2estate_2es01" -> <<"done", "state", "s01">>
      [] t = "Ev_done_2estate_2es011" -> <<"done", "state", "s011">>
      [] t = "Ev_done_2estate_2es012" -> <<"done", "state", "s012">>
      [] t = "Ev_done_2estate_2es02" -> <<"done", "state", "s02">>
      [] t = "Ev_done_2estate_2es021" -> <<"done", "state", "s021">>
      [] t = "Ev_done_2estate_2es022" -> <<"done", "state", "s022">>
      [] t = "Ev_done_2estate_2es1" -> <<"done", "state", "s1">>
      [] t = "Ev_done_2estate_2es2" -> <<"done", "state", "s2">>
      [] t = "Ev_entering" -> <<"entering">>
      [] t = "Ev_entering_2es011" -> <<"entering", "s011">>
      [] t = "Ev_entering_2es012" -> <<"entering", "s012">>
      [] t = "Ev_entering_2es021" -> <<"entering", "s021">>
      [] t = "Ev_entering_2es022" -> <<"entering", "s022">>
      [] t = "Ev_timeout" -> <<"timeout">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "s0" -> Variant("Ev_done_2estate_2es0", UNIT)
      [] s = "s01" -> Variant("Ev_done_2estate_2es01", UNIT)
      [] s = "s011" -> Variant("Ev_done_2estate_2es011", UNIT)
      [] s = "s012" -> Variant("Ev_done_2estate_2es012", UNIT)
      [] s = "s02" -> Variant("Ev_done_2estate_2es02", UNIT)
      [] s = "s021" -> Variant("Ev_done_2estate_2es021", UNIT)
      [] s = "s022" -> Variant("Ev_done_2estate_2es022", UNIT)
      [] s = "s1" -> Variant("Ev_done_2estate_2es1", UNIT)
      [] s = "s2" -> Variant("Ev_done_2estate_2es2", UNIT)
      [] s = "pass" -> Variant("Ev_done_2estate_2epass", UNIT)
      [] s = "fail" -> Variant("Ev_done_2estate_2efail", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 1" -> Holds(data.Var1 = 1)
      [] cond = "Var1 == 2" -> Holds(data.Var1 = 2)
      [] cond = "Var1 == 3" -> Holds(data.Var1 = 3)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "states.s0.transitions[0]" -> Effect(data, <<>>, <<>>, <<Variant("Ev_timeout", UNIT)>>, <<>>)
      [] block = "onentry s0" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry s011" -> Effect(data, <<Variant("Ev_entering_2es011", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s012" -> Effect(data, <<Variant("Ev_entering_2es012", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s021" -> Effect(data, <<Variant("Ev_entering_2es021", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s022" -> Effect(data, <<Variant("Ev_entering_2es022", UNIT)>>, <<>>, <<>>, <<>>)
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
