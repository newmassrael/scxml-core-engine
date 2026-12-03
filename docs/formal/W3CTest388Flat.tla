---- MODULE W3CTest388Flat ----
\* The document resources/388/test388.scxml as the tables of AppendixD.tla and Appendix D
\* evaluated over them ahead of the checker (docs/adr/0156, D17), written by
\* `sce-codegen model --flat`: regenerate it, never edit it. Row r of
\* DocTransitions is the transition the generated code numbers r - 1
\* (sce-build/src/document_tables.rs): the written transitions by state in
\* document order, then the initial transition of each compound state, the
\* default transition of each <history>, and the document's own. A block of
\* executable content is named by where it is written, and a condition by
\* its expression. An event is a variant whose tag is its name written as an
\* identifier. Each operator after the tables is AppendixD.tla's of the same
\* name with what the tables fix computed (a partial evaluation, Jones,
\* Gomard and Sestoft 1993): the configuration is the characteristic
\* function active, each history's value is one too (recorded), and a
\* selection picks a row or 0 for each atomic state in document order. The
\* module W3CTest388 instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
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

(*
  @typeAlias: fmachine = {conf: Str -> Bool, hist: Str -> (Str -> Bool), data: $data,
                          intq: Seq($event), extq: Seq($event), delayed: Seq($event),
                          event: $event, phase: Str, calls: Seq($call), cut: Bool};
  @typeAlias: ftold = {exited: Seq(Str), fired: Seq(Int), entered: Seq(Str), called: Seq($call)};
  @typeAlias: fresult = {m: $fmachine, told: $ftold};
  @typeAlias: fselection = {pick: Seq(Int), raise: Seq($event), cut: Bool};
*)
FlatTypes == TRUE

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
    \* the active states, as the characteristic function of FlatStates
    \* @type: Str -> Bool;
    active,
    \* [the histories -> the characteristic function of what each holds]
    \* @type: Str -> (Str -> Bool);
    recorded,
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
    \* @type: $ftold;
    told,
    \* @type: Int;
    arrived,
    \* @type: Str;
    outcome

vars == <<active, recorded, datamodel, internalQueue, externalQueue, delayed,
          currentEvent, phase, told, arrived, outcome>>

\* The states a configuration may hold, and the histories.
\* @type: Set(Str);
FlatStates == {"s0", "s01", "s011", "s012", "s02", "s021", "s022", "s1", "s2", "pass", "fail"}

\* @type: Set(Str);
FlatHistories == {"s0HistShallow", "s0HistDeep"}

\* The refinement mapping to AppendixD.tla's variables: the configuration
\* and the history values as the sets their characteristic functions are.
\* @type: Set(Str);
configuration == {s \in FlatStates : active[s]}

\* @type: Str -> Set(Str);
historyValue == [h \in FlatHistories |-> {s \in FlatStates : recorded[h][s]}]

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

\* @type: (Str, $data, $event, Str -> Bool) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 1" -> Holds(data.Var1 = 1)
      [] cond = "Var1 == 2" -> Holds(data.Var1 = 2)
      [] cond = "Var1 == 3" -> Holds(data.Var1 = 3)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, Str -> Bool) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "states.s0.transitions[0]" -> Effect(data, <<>>, <<>>, <<Variant("Ev_timeout", UNIT)>>, <<>>)
      [] block = "onentry s0" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry s011" -> Effect(data, <<Variant("Ev_entering_2es011", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s012" -> Effect(data, <<Variant("Ev_entering_2es012", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s021" -> Effect(data, <<Variant("Ev_entering_2es021", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s022" -> Effect(data, <<Variant("Ev_entering_2es022", UNIT)>>, <<>>, <<>>, <<>>)
      [] OTHER -> Unchanged(data)

\* The rows written in each state, in document order (AppendixD.tla's
\* TransitionsOf), which a trace names a row by.
\* @type: Str => Seq(Int);
TransitionsOf(s) ==
    CASE s = "s0" -> <<1, 2, 3, 4, 5, 6>>
      [] s = "s1" -> <<7>>
      [] s = "s2" -> <<8>>
      [] OTHER -> <<>>

\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).
\* @type: Set(<<Str, Str>>);
DescendantPairs == {<<"s01", "s0">>,
                    <<"s011", "s0">>,
                    <<"s011", "s01">>,
                    <<"s012", "s0">>,
                    <<"s012", "s01">>,
                    <<"s02", "s0">>,
                    <<"s021", "s0">>,
                    <<"s021", "s02">>,
                    <<"s022", "s0">>,
                    <<"s022", "s02">>}

\* AppendixD.tla's Machine.
\* @type: $fmachine;
Machine == [conf |-> active, hist |-> recorded, data |-> datamodel,
            intq |-> internalQueue, extq |-> externalQueue, delayed |-> delayed,
            event |-> currentEvent, phase |-> phase, calls |-> <<>>, cut |-> FALSE]

\* @type: $ftold;
NoTold == [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>, called |-> <<>>]

\* AppendixD.tla's Unstarted.
\* @type: $fmachine;
Unstarted == [conf |-> [s \in FlatStates |-> FALSE],
              hist |-> [h \in FlatHistories |-> [s \in FlatStates |-> FALSE]],
              data |-> DocData0, intq |-> <<>>, extq |-> <<>>, delayed |-> <<>>,
              event |-> DocNoEvent, phase |-> "start", calls |-> <<>>, cut |-> FALSE]

\* @type: $fmachine => $fmachine;
Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE]

\* AppendixD.tla's RunBlock, of a block the document writes.
\* @type: (Str, $fmachine) => $fmachine;
RunBlock(b, m) ==
    LET blockEffect == DocExecute(b, m.data, m.event, m.conf)
    IN  [m EXCEPT !.data = blockEffect.data, !.intq = @ \o blockEffect.raise,
                  !.extq = @ \o blockEffect.send, !.delayed = @ \o blockEffect.delay,
                  !.calls = @ \o blockEffect.call, !.cut = @ \/ blockEffect.cut]

\* AppendixD.tla's SelectEventlessTransitions.
\* @type: $fmachine => $fselection;
SelectEventlessTransitions(m) ==
    LET nl_f5 == IF m.conf["s1"] THEN 7 ELSE 0
        nl_f6 == IF m.conf["s2"] THEN 8 ELSE 0
        nl_d5_r == ((nl_f5 = 7) /\ (((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s01"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s011"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s012"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s02"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s021"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s022"]) \/ ~(m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"])))
        nl_d6_r == ((nl_f6 = 8) /\ (((m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"]) /\ m.hist["s0HistShallow"]["s01"]) \/ ((m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"]) /\ m.hist["s0HistShallow"]["s02"]) \/ ~(m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"])))
        nl_br == (m.conf["s0"] \/ m.conf["s01"] \/ m.conf["s011"] \/ m.conf["s012"] \/ m.conf["s02"] \/ m.conf["s021"] \/ m.conf["s022"] \/ m.conf["s1"] \/ m.conf["s2"] \/ m.conf["pass"] \/ m.conf["fail"])
        nl_x6_5 == (nl_d6_r /\ nl_d5_r /\ nl_br)
        nl_k6_6 == ((nl_f6 = 8) /\ ~(RemoveConflicts /\ (nl_f5 = 7) /\ nl_x6_5 /\ (nl_f6 = 8)))
        nl_k6_5 == ((nl_f5 = 7) /\ ~(RemoveConflicts /\ nl_k6_6 /\ nl_x6_5))
    IN  [pick |-> <<0, 0, 0, 0, (IF nl_k6_5 THEN nl_f5 ELSE 0), (IF nl_k6_6 THEN nl_f6 ELSE 0), 0, 0>>, raise |-> <<>>, cut |-> FALSE]

\* AppendixD.tla's SelectTransitions.
\* @type: ($event, $fmachine) => $fselection;
SelectTransitions(e, m) ==
    LET ev_c1 == DocGuard("Var1 == 1", m.data, m.event, m.conf)
        ev_c2 == DocGuard("Var1 == 2", m.data, m.event, m.conf)
        ev_c3 == DocGuard("Var1 == 2", m.data, m.event, m.conf)
        ev_c4 == DocGuard("Var1 == 3", m.data, m.event, m.conf)
        ev_c5 == DocGuard("Var1 == 3", m.data, m.event, m.conf)
        ev_f1 == IF m.conf["s011"] THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f2 == IF m.conf["s012"] THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f3 == IF m.conf["s021"] THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f4 == IF m.conf["s022"] THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_d1_r == ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))
        ev_d2_r == ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6))
        ev_d3_r == ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6))
        ev_d4_r == ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6))
        ev_k1_1 == ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))
        ev_br == (m.conf["s0"] \/ m.conf["s01"] \/ m.conf["s011"] \/ m.conf["s012"] \/ m.conf["s02"] \/ m.conf["s021"] \/ m.conf["s022"] \/ m.conf["s1"] \/ m.conf["s2"] \/ m.conf["pass"] \/ m.conf["fail"])
        ev_x2_1 == (ev_d2_r /\ ev_d1_r /\ ev_br)
        ev_k2_2 == (((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6)) /\ ~(((ev_f1 = 1) /\ (ev_f2 = 1)) \/ ((ev_f1 = 2) /\ (ev_f2 = 2)) \/ ((ev_f1 = 3) /\ (ev_f2 = 3)) \/ ((ev_f1 = 4) /\ (ev_f2 = 4)) \/ ((ev_f1 = 5) /\ (ev_f2 = 5)) \/ ((ev_f1 = 6) /\ (ev_f2 = 6))) /\ ~(RemoveConflicts /\ ev_k1_1 /\ ev_x2_1 /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))))
        ev_k2_1 == (ev_k1_1 /\ ~(RemoveConflicts /\ ev_k2_2 /\ ev_x2_1))
        ev_x3_1 == (ev_d3_r /\ ev_d1_r /\ ev_br)
        ev_x3_2 == (ev_d3_r /\ ev_d2_r /\ ev_br)
        ev_k3_3 == (((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6)) /\ ~(((ev_f1 = 1) /\ (ev_f3 = 1)) \/ ((ev_f1 = 2) /\ (ev_f3 = 2)) \/ ((ev_f1 = 3) /\ (ev_f3 = 3)) \/ ((ev_f1 = 4) /\ (ev_f3 = 4)) \/ ((ev_f1 = 5) /\ (ev_f3 = 5)) \/ ((ev_f1 = 6) /\ (ev_f3 = 6))) /\ ~(((ev_f2 = 1) /\ (ev_f3 = 1)) \/ ((ev_f2 = 2) /\ (ev_f3 = 2)) \/ ((ev_f2 = 3) /\ (ev_f3 = 3)) \/ ((ev_f2 = 4) /\ (ev_f3 = 4)) \/ ((ev_f2 = 5) /\ (ev_f3 = 5)) \/ ((ev_f2 = 6) /\ (ev_f3 = 6))) /\ ~(RemoveConflicts /\ ((ev_k2_1 /\ ev_x3_1 /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))) \/ (ev_k2_2 /\ ev_x3_2 /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6)) /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6))))))
        ev_k3_1 == (ev_k2_1 /\ ~(RemoveConflicts /\ ev_k3_3 /\ ev_x3_1))
        ev_k3_2 == (ev_k2_2 /\ ~(RemoveConflicts /\ ev_k3_3 /\ ev_x3_2))
        ev_x4_1 == (ev_d4_r /\ ev_d1_r /\ ev_br)
        ev_x4_2 == (ev_d4_r /\ ev_d2_r /\ ev_br)
        ev_x4_3 == (ev_d4_r /\ ev_d3_r /\ ev_br)
        ev_k4_4 == (((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6)) /\ ~(((ev_f1 = 1) /\ (ev_f4 = 1)) \/ ((ev_f1 = 2) /\ (ev_f4 = 2)) \/ ((ev_f1 = 3) /\ (ev_f4 = 3)) \/ ((ev_f1 = 4) /\ (ev_f4 = 4)) \/ ((ev_f1 = 5) /\ (ev_f4 = 5)) \/ ((ev_f1 = 6) /\ (ev_f4 = 6))) /\ ~(((ev_f2 = 1) /\ (ev_f4 = 1)) \/ ((ev_f2 = 2) /\ (ev_f4 = 2)) \/ ((ev_f2 = 3) /\ (ev_f4 = 3)) \/ ((ev_f2 = 4) /\ (ev_f4 = 4)) \/ ((ev_f2 = 5) /\ (ev_f4 = 5)) \/ ((ev_f2 = 6) /\ (ev_f4 = 6))) /\ ~(((ev_f3 = 1) /\ (ev_f4 = 1)) \/ ((ev_f3 = 2) /\ (ev_f4 = 2)) \/ ((ev_f3 = 3) /\ (ev_f4 = 3)) \/ ((ev_f3 = 4) /\ (ev_f4 = 4)) \/ ((ev_f3 = 5) /\ (ev_f4 = 5)) \/ ((ev_f3 = 6) /\ (ev_f4 = 6))) /\ ~(RemoveConflicts /\ ((ev_k3_1 /\ ev_x4_1 /\ ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))) \/ (ev_k3_2 /\ ev_x4_2 /\ ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6)) /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6))) \/ (ev_k3_3 /\ ev_x4_3 /\ ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6)) /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6))))))
        ev_k4_1 == (ev_k3_1 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_1))
        ev_k4_2 == (ev_k3_2 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_2))
        ev_k4_3 == (ev_k3_3 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_3))
    IN  [pick |-> <<(IF ev_k4_1 THEN ev_f1 ELSE 0), (IF ev_k4_2 THEN ev_f2 ELSE 0), (IF ev_k4_3 THEN ev_f3 ELSE 0), (IF ev_k4_4 THEN ev_f4 ELSE 0), 0, 0, 0, 0>>, raise |-> (IF (m.conf["s011"] /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf["s012"] /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf["s021"] /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf["s022"] /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>), cut |-> ((m.conf["s011"] /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf["s011"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf["s012"] /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf["s012"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf["s021"] /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf["s021"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf["s022"] /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf["s022"] /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut))]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0 \/ sel.pick[3] # 0 \/ sel.pick[4] # 0 \/ sel.pick[5] # 0 \/ sel.pick[6] # 0 \/ sel.pick[7] # 0 \/ sel.pick[8] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>) \o (IF sel.pick[3] # 0 THEN <<sel.pick[3]>> ELSE <<>>) \o (IF sel.pick[4] # 0 THEN <<sel.pick[4]>> ELSE <<>>) \o (IF sel.pick[5] # 0 THEN <<sel.pick[5]>> ELSE <<>>) \o (IF sel.pick[6] # 0 THEN <<sel.pick[6]>> ELSE <<>>) \o (IF sel.pick[7] # 0 THEN <<sel.pick[7]>> ELSE <<>>) \o (IF sel.pick[8] # 0 THEN <<sel.pick[8]>> ELSE <<>>)

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_d1_r == ((sel.pick[1] = 1) \/ (sel.pick[1] = 2) \/ (sel.pick[1] = 3) \/ (sel.pick[1] = 4) \/ (sel.pick[1] = 5) \/ (sel.pick[1] = 6))
        ms_d2_r == ((sel.pick[2] = 1) \/ (sel.pick[2] = 2) \/ (sel.pick[2] = 3) \/ (sel.pick[2] = 4) \/ (sel.pick[2] = 5) \/ (sel.pick[2] = 6))
        ms_d3_r == ((sel.pick[3] = 1) \/ (sel.pick[3] = 2) \/ (sel.pick[3] = 3) \/ (sel.pick[3] = 4) \/ (sel.pick[3] = 5) \/ (sel.pick[3] = 6))
        ms_d4_r == ((sel.pick[4] = 1) \/ (sel.pick[4] = 2) \/ (sel.pick[4] = 3) \/ (sel.pick[4] = 4) \/ (sel.pick[4] = 5) \/ (sel.pick[4] = 6))
        ms_d5_r == ((sel.pick[5] = 7) /\ (((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s01"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s011"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s012"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s02"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s021"]) \/ ((m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"]) /\ m.hist["s0HistDeep"]["s022"]) \/ ~(m.hist["s0HistDeep"]["s01"] \/ m.hist["s0HistDeep"]["s011"] \/ m.hist["s0HistDeep"]["s012"] \/ m.hist["s0HistDeep"]["s02"] \/ m.hist["s0HistDeep"]["s021"] \/ m.hist["s0HistDeep"]["s022"])))
        ms_d6_r == ((sel.pick[6] = 8) /\ (((m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"]) /\ m.hist["s0HistShallow"]["s01"]) \/ ((m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"]) /\ m.hist["s0HistShallow"]["s02"]) \/ ~(m.hist["s0HistShallow"]["s01"] \/ m.hist["s0HistShallow"]["s02"])))
        ms_ex0 == (m.conf["s0"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex3 == (m.conf["s01"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex4 == (m.conf["s011"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex5 == (m.conf["s012"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex6 == (m.conf["s02"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex7 == (m.conf["s021"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex8 == (m.conf["s022"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex9 == (m.conf["s1"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex10 == (m.conf["s2"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex11 == (m.conf["pass"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex12 == (m.conf["fail"] /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_hist == [m.hist EXCEPT !["s0HistShallow"] = IF (RecordHistory /\ ms_ex0) THEN [s \in FlatStates |-> m.conf[s] /\ s \in {"s01", "s02"}] ELSE @, !["s0HistDeep"] = IF (RecordHistory /\ ms_ex0) THEN [s \in FlatStates |-> m.conf[s] /\ s \in (IF DeepHistory THEN {"s011", "s012", "s021", "s022"} ELSE {"s01", "s02"})] ELSE @]
        ms_e0 == [m EXCEPT !.hist = ms_hist]
        ms_xr1 == IF ms_ex12 THEN [ms_e0 EXCEPT !.conf["fail"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0
        ms_xr2 == IF ms_ex11 THEN [ms_xr1 EXCEPT !.conf["pass"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1
        ms_xr3 == IF ms_ex10 THEN [ms_xr2 EXCEPT !.conf["s2"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2
        ms_xr4 == IF ms_ex9 THEN [ms_xr3 EXCEPT !.conf["s1"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr3
        ms_xr5 == IF ms_ex8 THEN [ms_xr4 EXCEPT !.conf["s022"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr4
        ms_xr6 == IF ms_ex7 THEN [ms_xr5 EXCEPT !.conf["s021"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr5
        ms_xr7 == IF ms_ex6 THEN [ms_xr6 EXCEPT !.conf["s02"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr6
        ms_xr8 == IF ms_ex5 THEN [ms_xr7 EXCEPT !.conf["s012"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr7
        ms_xr9 == IF ms_ex4 THEN [ms_xr8 EXCEPT !.conf["s011"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr8
        ms_xr10 == IF ms_ex3 THEN [ms_xr9 EXCEPT !.conf["s01"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr9
        ms_xr11 == IF ms_ex0 THEN [ms_xr10 EXCEPT !.conf["s0"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr10
        ms_xo1 == IF ms_ex0 THEN [ms_e0 EXCEPT !.conf["s0"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0
        ms_xo2 == IF ms_ex3 THEN [ms_xo1 EXCEPT !.conf["s01"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1
        ms_xo3 == IF ms_ex4 THEN [ms_xo2 EXCEPT !.conf["s011"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2
        ms_xo4 == IF ms_ex5 THEN [ms_xo3 EXCEPT !.conf["s012"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo3
        ms_xo5 == IF ms_ex6 THEN [ms_xo4 EXCEPT !.conf["s02"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo4
        ms_xo6 == IF ms_ex7 THEN [ms_xo5 EXCEPT !.conf["s021"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo5
        ms_xo7 == IF ms_ex8 THEN [ms_xo6 EXCEPT !.conf["s022"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo6
        ms_xo8 == IF ms_ex9 THEN [ms_xo7 EXCEPT !.conf["s1"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo7
        ms_xo9 == IF ms_ex10 THEN [ms_xo8 EXCEPT !.conf["s2"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo8
        ms_xo10 == IF ms_ex11 THEN [ms_xo9 EXCEPT !.conf["pass"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo9
        ms_xo11 == IF ms_ex12 THEN [ms_xo10 EXCEPT !.conf["fail"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo10
        ms_exited == IF ExitOrder THEN ms_xr11 ELSE ms_xo11
        ms_left == [ms_exited EXCEPT !.conf["s0"] = @ /\ ~ms_ex0, !.conf["s01"] = @ /\ ~ms_ex3, !.conf["s011"] = @ /\ ~ms_ex4, !.conf["s012"] = @ /\ ~ms_ex5, !.conf["s02"] = @ /\ ~ms_ex6, !.conf["s021"] = @ /\ ~ms_ex7, !.conf["s022"] = @ /\ ~ms_ex8, !.conf["s1"] = @ /\ ~ms_ex9, !.conf["s2"] = @ /\ ~ms_ex10, !.conf["pass"] = @ /\ ~ms_ex11, !.conf["fail"] = @ /\ ~ms_ex12]
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex12 THEN <<"fail">> ELSE <<>>) \o (IF ms_ex11 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex10 THEN <<"s2">> ELSE <<>>) \o (IF ms_ex9 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex8 THEN <<"s022">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s021">> ELSE <<>>) \o (IF ms_ex6 THEN <<"s02">> ELSE <<>>) \o (IF ms_ex5 THEN <<"s012">> ELSE <<>>) \o (IF ms_ex4 THEN <<"s011">> ELSE <<>>) \o (IF ms_ex3 THEN <<"s01">> ELSE <<>>) \o (IF ms_ex0 THEN <<"s0">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"s0">> ELSE <<>>) \o (IF ms_ex3 THEN <<"s01">> ELSE <<>>) \o (IF ms_ex4 THEN <<"s011">> ELSE <<>>) \o (IF ms_ex5 THEN <<"s012">> ELSE <<>>) \o (IF ms_ex6 THEN <<"s02">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s021">> ELSE <<>>) \o (IF ms_ex8 THEN <<"s022">> ELSE <<>>) \o (IF ms_ex9 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex10 THEN <<"s2">> ELSE <<>>) \o (IF ms_ex11 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex12 THEN <<"fail">> ELSE <<>>)
        ms_c1 == IF sel.pick[1] = 1 THEN RunBlock("states.s0.transitions[0]", ms_left) ELSE ms_left
        ms_c2 == IF sel.pick[2] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c1) ELSE ms_c1
        ms_c3 == IF sel.pick[3] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c2) ELSE ms_c2
        ms_c4 == IF sel.pick[4] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c3) ELSE ms_c3
        ms_fired == ms_c4
        ms_fp0 == (((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"])) /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ (ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s01"] /\ (((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s01"]) \/ ((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s02"]) \/ ~(ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]))) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ (((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s02"]) \/ ~(ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"])) /\ (((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s01"]) \/ ((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s02"]) \/ ~(ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]))))
        ms_fr3 == (((sel.pick[5] = 7) /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((sel.pick[6] = 8) /\ (ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s01"]))
        ms_fp3 == (((sel.pick[5] = 7) /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))))
        ms_fr4 == ((sel.pick[5] = 7) /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"])
        ms_fr5 == ((sel.pick[5] = 7) /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"])
        ms_fr6 == (((sel.pick[5] = 7) /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((sel.pick[6] = 8) /\ (((ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]) /\ ms_hist["s0HistShallow"]["s02"]) \/ ~(ms_hist["s0HistShallow"]["s01"] \/ ms_hist["s0HistShallow"]["s02"]))))
        ms_fp6 == (((sel.pick[5] = 7) /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"] /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"])) /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s01"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s011"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s012"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s02"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"]) \/ ((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]))))
        ms_fr7 == ((sel.pick[5] = 7) /\ (ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s021"])
        ms_fr8 == ((sel.pick[5] = 7) /\ (((ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"]) /\ ms_hist["s0HistDeep"]["s022"]) \/ ~(ms_hist["s0HistDeep"]["s01"] \/ ms_hist["s0HistDeep"]["s011"] \/ ms_hist["s0HistDeep"]["s012"] \/ ms_hist["s0HistDeep"]["s02"] \/ ms_hist["s0HistDeep"]["s021"] \/ ms_hist["s0HistDeep"]["s022"])))
        ms_fr9 == ((sel.pick[1] = 1) \/ (sel.pick[2] = 1) \/ (sel.pick[3] = 1) \/ (sel.pick[4] = 1))
        ms_fr10 == ((sel.pick[1] = 2) \/ (sel.pick[2] = 2) \/ (sel.pick[3] = 2) \/ (sel.pick[4] = 2))
        ms_fr11 == ((sel.pick[1] = 4) \/ (sel.pick[2] = 4) \/ (sel.pick[3] = 4) \/ (sel.pick[4] = 4))
        ms_fr12 == ((sel.pick[1] = 3) \/ (sel.pick[1] = 5) \/ (sel.pick[1] = 6) \/ (sel.pick[2] = 3) \/ (sel.pick[2] = 5) \/ (sel.pick[2] = 6) \/ (sel.pick[3] = 3) \/ (sel.pick[3] = 5) \/ (sel.pick[3] = 6) \/ (sel.pick[4] = 3) \/ (sel.pick[4] = 5) \/ (sel.pick[4] = 6))
        ms_in3 == (ms_fr3 \/ ms_fp3)
        ms_in4 == (ms_fr4 \/ ms_fr3)
        ms_in6 == (ms_fr6 \/ ms_fp6)
        ms_in7 == (ms_fr7 \/ ms_fr6)
        ms_nd1a == [ms_fired EXCEPT !.conf["s0"] = TRUE]
        ms_nd1b == RunBlock("onentry s0", ms_nd1a)
        ms_nd1 == IF ms_fp0 THEN ms_nd1b ELSE ms_fired
        ms_nd2a == [ms_nd1 EXCEPT !.conf["s01"] = TRUE]
        ms_nd2 == IF ms_in3 THEN ms_nd2a ELSE ms_nd1
        ms_nd3a == [ms_nd2 EXCEPT !.conf["s011"] = TRUE]
        ms_nd3b == RunBlock("onentry s011", ms_nd3a)
        ms_nd3 == IF ms_in4 THEN ms_nd3b ELSE ms_nd2
        ms_nd4a == [ms_nd3 EXCEPT !.conf["s012"] = TRUE]
        ms_nd4b == RunBlock("onentry s012", ms_nd4a)
        ms_nd4 == IF ms_fr5 THEN ms_nd4b ELSE ms_nd3
        ms_nd5a == [ms_nd4 EXCEPT !.conf["s02"] = TRUE]
        ms_nd5 == IF ms_in6 THEN ms_nd5a ELSE ms_nd4
        ms_nd6a == [ms_nd5 EXCEPT !.conf["s021"] = TRUE]
        ms_nd6b == RunBlock("onentry s021", ms_nd6a)
        ms_nd6 == IF ms_in7 THEN ms_nd6b ELSE ms_nd5
        ms_nd7a == [ms_nd6 EXCEPT !.conf["s022"] = TRUE]
        ms_nd7b == RunBlock("onentry s022", ms_nd7a)
        ms_nd7 == IF ms_fr8 THEN ms_nd7b ELSE ms_nd6
        ms_nd8a == [ms_nd7 EXCEPT !.conf["s1"] = TRUE]
        ms_nd8 == IF ms_fr9 THEN ms_nd8a ELSE ms_nd7
        ms_nd9a == [ms_nd8 EXCEPT !.conf["s2"] = TRUE]
        ms_nd9 == IF ms_fr10 THEN ms_nd9a ELSE ms_nd8
        ms_nd10a == [ms_nd9 EXCEPT !.conf["pass"] = TRUE]
        ms_nd10e == [ms_nd10a EXCEPT !.phase = "exit"]
        ms_nd10 == IF ms_fr11 THEN ms_nd10e ELSE ms_nd9
        ms_nd11a == [ms_nd10 EXCEPT !.conf["fail"] = TRUE]
        ms_nd11e == [ms_nd11a EXCEPT !.phase = "exit"]
        ms_nd11 == IF ms_fr12 THEN ms_nd11e ELSE ms_nd10
        ms_nr1a == [ms_fired EXCEPT !.conf["fail"] = TRUE]
        ms_nr1e == [ms_nr1a EXCEPT !.phase = "exit"]
        ms_nr1 == IF ms_fr12 THEN ms_nr1e ELSE ms_fired
        ms_nr2a == [ms_nr1 EXCEPT !.conf["pass"] = TRUE]
        ms_nr2e == [ms_nr2a EXCEPT !.phase = "exit"]
        ms_nr2 == IF ms_fr11 THEN ms_nr2e ELSE ms_nr1
        ms_nr3a == [ms_nr2 EXCEPT !.conf["s2"] = TRUE]
        ms_nr3 == IF ms_fr10 THEN ms_nr3a ELSE ms_nr2
        ms_nr4a == [ms_nr3 EXCEPT !.conf["s1"] = TRUE]
        ms_nr4 == IF ms_fr9 THEN ms_nr4a ELSE ms_nr3
        ms_nr5a == [ms_nr4 EXCEPT !.conf["s022"] = TRUE]
        ms_nr5b == RunBlock("onentry s022", ms_nr5a)
        ms_nr5 == IF ms_fr8 THEN ms_nr5b ELSE ms_nr4
        ms_nr6a == [ms_nr5 EXCEPT !.conf["s021"] = TRUE]
        ms_nr6b == RunBlock("onentry s021", ms_nr6a)
        ms_nr6 == IF ms_in7 THEN ms_nr6b ELSE ms_nr5
        ms_nr7a == [ms_nr6 EXCEPT !.conf["s02"] = TRUE]
        ms_nr7 == IF ms_in6 THEN ms_nr7a ELSE ms_nr6
        ms_nr8a == [ms_nr7 EXCEPT !.conf["s012"] = TRUE]
        ms_nr8b == RunBlock("onentry s012", ms_nr8a)
        ms_nr8 == IF ms_fr5 THEN ms_nr8b ELSE ms_nr7
        ms_nr9a == [ms_nr8 EXCEPT !.conf["s011"] = TRUE]
        ms_nr9b == RunBlock("onentry s011", ms_nr9a)
        ms_nr9 == IF ms_in4 THEN ms_nr9b ELSE ms_nr8
        ms_nr10a == [ms_nr9 EXCEPT !.conf["s01"] = TRUE]
        ms_nr10 == IF ms_in3 THEN ms_nr10a ELSE ms_nr9
        ms_nr11a == [ms_nr10 EXCEPT !.conf["s0"] = TRUE]
        ms_nr11b == RunBlock("onentry s0", ms_nr11a)
        ms_nr11 == IF ms_fp0 THEN ms_nr11b ELSE ms_nr10
        ms_entered == IF EntryOrder THEN ms_nd11 ELSE ms_nr11
        ms_entrySeq == IF EntryOrder THEN (IF ms_fp0 THEN <<"s0">> ELSE <<>>) \o (IF ms_in3 THEN <<"s01">> ELSE <<>>) \o (IF ms_in4 THEN <<"s011">> ELSE <<>>) \o (IF ms_fr5 THEN <<"s012">> ELSE <<>>) \o (IF ms_in6 THEN <<"s02">> ELSE <<>>) \o (IF ms_in7 THEN <<"s021">> ELSE <<>>) \o (IF ms_fr8 THEN <<"s022">> ELSE <<>>) \o (IF ms_fr9 THEN <<"s1">> ELSE <<>>) \o (IF ms_fr10 THEN <<"s2">> ELSE <<>>) \o (IF ms_fr11 THEN <<"pass">> ELSE <<>>) \o (IF ms_fr12 THEN <<"fail">> ELSE <<>>) ELSE (IF ms_fr12 THEN <<"fail">> ELSE <<>>) \o (IF ms_fr11 THEN <<"pass">> ELSE <<>>) \o (IF ms_fr10 THEN <<"s2">> ELSE <<>>) \o (IF ms_fr9 THEN <<"s1">> ELSE <<>>) \o (IF ms_fr8 THEN <<"s022">> ELSE <<>>) \o (IF ms_in7 THEN <<"s021">> ELSE <<>>) \o (IF ms_in6 THEN <<"s02">> ELSE <<>>) \o (IF ms_fr5 THEN <<"s012">> ELSE <<>>) \o (IF ms_in4 THEN <<"s011">> ELSE <<>>) \o (IF ms_in3 THEN <<"s01">> ELSE <<>>) \o (IF ms_fp0 THEN <<"s0">> ELSE <<>>)
    IN  [m |-> ms_entered,
        told |-> [exited |-> ms_exitSeq, fired |-> Fired(sel), entered |-> ms_entrySeq,
                  called |-> ms_entered.calls]]

\* AppendixD.tla's TakeEvent.
\* @type: $fmachine => $fresult;
TakeEvent(m) ==
    LET tk_sel == SelectTransitions(m.event, m)
        tk_raised == [m EXCEPT !.intq = @ \o tk_sel.raise, !.cut = @ \/ tk_sel.cut]
    IN  IF Fires(tk_sel) THEN Microstep(tk_sel, tk_raised)
        ELSE [m |-> tk_raised, told |-> NoTold]

\* AppendixD.tla's NextInMacrostep. Its two branches, a microstep on the
\* eventless selection and TakeEvent of the event taken off the internal
\* queue, each end in a microstep; the selection that fires and the machine
\* it runs on are chosen first, so the microstep is written once and a
\* symbolic run expands it once (docs/adr/0156, D17, decision 7).
\* @type: $fmachine => $fresult;
NextInMacrostep(m) ==
    LET nm_sel == SelectEventlessTransitions(m)
        nm_raised == [m EXCEPT !.intq = @ \o nm_sel.raise, !.cut = @ \/ nm_sel.cut]
        nm_eventless == Fires(nm_sel)
        nm_taken == [nm_raised EXCEPT !.intq = Tail(@), !.event = Head(nm_raised.intq)]
        nm_evsel == SelectTransitions(nm_taken.event, nm_taken)
        nm_in == IF nm_eventless THEN nm_raised
                 ELSE [nm_taken EXCEPT !.intq = @ \o nm_evsel.raise, !.cut = @ \/ nm_evsel.cut]
        nm_fsel == IF nm_eventless THEN nm_sel ELSE nm_evsel
    IN  IF ~nm_eventless /\ nm_raised.intq = <<>> THEN [m |-> nm_raised, told |-> NoTold]
        ELSE IF Fires(nm_fsel) THEN Microstep(nm_fsel, nm_in)
        ELSE [m |-> nm_in, told |-> NoTold]

\* AppendixD.tla's MacrostepDone.
\* @type: $fmachine => Bool;
MacrostepDone(m) ==
    LET md_sel == SelectEventlessTransitions(m)
    IN  ~Fires(md_sel) /\ m.intq \o md_sel.raise = <<>>

\* AppendixD.tla's Settled.
\* @type: Bool;
Settled == phase = "loop" /\ MacrostepDone(Machine) /\ externalQueue = <<>>

\* @type: $fresult => Bool;
Becomes(r) ==
    /\ active' = r.m.conf
    /\ recorded' = r.m.hist
    /\ datamodel' = r.m.data
    /\ internalQueue' = r.m.intq
    /\ externalQueue' = r.m.extq
    /\ delayed' = r.m.delayed
    /\ currentEvent' = r.m.event
    /\ phase' = r.m.phase
    /\ told' = r.told

\* AppendixD.tla's Init.
\* @type: Bool;
Init ==
    /\ active = Unstarted.conf
    /\ recorded = Unstarted.hist
    /\ datamodel = Unstarted.data
    /\ internalQueue = Unstarted.intq
    /\ externalQueue = Unstarted.extq
    /\ delayed = Unstarted.delayed
    /\ currentEvent = Unstarted.event
    /\ phase = Unstarted.phase
    /\ told = NoTold
    /\ arrived = 0
    /\ outcome = None

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_nd1a == [st_b EXCEPT !.conf["s0"] = TRUE]
        st_nd1b == RunBlock("onentry s0", st_nd1a)
        st_nd1 == IF EnterAncestors THEN st_nd1b ELSE st_b
        st_nd2a == [st_nd1 EXCEPT !.conf["s01"] = TRUE]
        st_nd2 == IF EnterAncestors THEN st_nd2a ELSE st_nd1
        st_nd4a == [st_nd2 EXCEPT !.conf["s012"] = TRUE]
        st_nd4b == RunBlock("onentry s012", st_nd4a)
        st_nd4 == st_nd4b
        st_nr8a == [st_b EXCEPT !.conf["s012"] = TRUE]
        st_nr8b == RunBlock("onentry s012", st_nr8a)
        st_nr8 == st_nr8b
        st_nr10a == [st_nr8 EXCEPT !.conf["s01"] = TRUE]
        st_nr10 == IF EnterAncestors THEN st_nr10a ELSE st_nr8
        st_nr11a == [st_nr10 EXCEPT !.conf["s0"] = TRUE]
        st_nr11b == RunBlock("onentry s0", st_nr11a)
        st_nr11 == IF EnterAncestors THEN st_nr11b ELSE st_nr10
        st_entered == IF EntryOrder THEN st_nd4 ELSE st_nr11
        st_entrySeq == IF EntryOrder THEN (IF EnterAncestors THEN <<"s0">> ELSE <<>>) \o (IF EnterAncestors THEN <<"s01">> ELSE <<>>) \o <<"s012">> ELSE <<"s012">> \o (IF EnterAncestors THEN <<"s01">> ELSE <<>>) \o (IF EnterAncestors THEN <<"s0">> ELSE <<>>)
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<14>>, !.entered = st_entrySeq,
                                !.called = st_entered.calls]]

\* @type: Bool;
CanStart == phase = "start"
\* @type: $fresult;
StartResult == StartFrom(Machine)

\* @type: $fselection;
EventlessSelection == SelectEventlessTransitions(Machine)

\* @type: Bool;
CanEventless == phase = "loop" /\ Fires(EventlessSelection)
\* @type: $fresult;
EventlessResult == NextInMacrostep(Machine)

\* @type: Bool;
CanInternal ==
    /\ phase = "loop"
    /\ ~Fires(EventlessSelection)
    /\ internalQueue \o EventlessSelection.raise # <<>>
\* @type: $fresult;
InternalResult == NextInMacrostep(Machine)

\* @type: Bool;
CanExternal ==
    /\ phase = "loop"
    /\ externalQueue # <<>>
    /\ RunToCompletion => MacrostepDone(Machine)
\* @type: $fresult;
ExternalResult == TakeEvent([Machine EXCEPT !.extq = Tail(@), !.event = Head(externalQueue)])

\* @type: Bool;
CanStop == phase = "exit"

\* AppendixD.tla's StopResult.
\* @type: $fresult;
StopResult ==
    LET sp_xr1 == IF active["fail"] THEN [Machine EXCEPT !.conf["fail"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine
        sp_xr2 == IF active["pass"] THEN [sp_xr1 EXCEPT !.conf["pass"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr1
        sp_xr3 == IF active["s2"] THEN [sp_xr2 EXCEPT !.conf["s2"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2
        sp_xr4 == IF active["s1"] THEN [sp_xr3 EXCEPT !.conf["s1"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr3
        sp_xr5 == IF active["s022"] THEN [sp_xr4 EXCEPT !.conf["s022"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr4
        sp_xr6 == IF active["s021"] THEN [sp_xr5 EXCEPT !.conf["s021"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr5
        sp_xr7 == IF active["s02"] THEN [sp_xr6 EXCEPT !.conf["s02"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr6
        sp_xr8 == IF active["s012"] THEN [sp_xr7 EXCEPT !.conf["s012"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr7
        sp_xr9 == IF active["s011"] THEN [sp_xr8 EXCEPT !.conf["s011"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr8
        sp_xr10 == IF active["s01"] THEN [sp_xr9 EXCEPT !.conf["s01"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr9
        sp_xr11 == IF active["s0"] THEN [sp_xr10 EXCEPT !.conf["s0"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr10
        sp_xo1 == IF active["s0"] THEN [Machine EXCEPT !.conf["s0"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine
        sp_xo2 == IF active["s01"] THEN [sp_xo1 EXCEPT !.conf["s01"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1
        sp_xo3 == IF active["s011"] THEN [sp_xo2 EXCEPT !.conf["s011"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2
        sp_xo4 == IF active["s012"] THEN [sp_xo3 EXCEPT !.conf["s012"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo3
        sp_xo5 == IF active["s02"] THEN [sp_xo4 EXCEPT !.conf["s02"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo4
        sp_xo6 == IF active["s021"] THEN [sp_xo5 EXCEPT !.conf["s021"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo5
        sp_xo7 == IF active["s022"] THEN [sp_xo6 EXCEPT !.conf["s022"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo6
        sp_xo8 == IF active["s1"] THEN [sp_xo7 EXCEPT !.conf["s1"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo7
        sp_xo9 == IF active["s2"] THEN [sp_xo8 EXCEPT !.conf["s2"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo8
        sp_xo10 == IF active["pass"] THEN [sp_xo9 EXCEPT !.conf["pass"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo9
        sp_xo11 == IF active["fail"] THEN [sp_xo10 EXCEPT !.conf["fail"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo10
        sp_stopped == IF ExitOrder THEN sp_xr11 ELSE sp_xo11
        sp_seq == IF ExitOrder THEN (IF active["fail"] THEN <<"fail">> ELSE <<>>) \o (IF active["pass"] THEN <<"pass">> ELSE <<>>) \o (IF active["s2"] THEN <<"s2">> ELSE <<>>) \o (IF active["s1"] THEN <<"s1">> ELSE <<>>) \o (IF active["s022"] THEN <<"s022">> ELSE <<>>) \o (IF active["s021"] THEN <<"s021">> ELSE <<>>) \o (IF active["s02"] THEN <<"s02">> ELSE <<>>) \o (IF active["s012"] THEN <<"s012">> ELSE <<>>) \o (IF active["s011"] THEN <<"s011">> ELSE <<>>) \o (IF active["s01"] THEN <<"s01">> ELSE <<>>) \o (IF active["s0"] THEN <<"s0">> ELSE <<>>) ELSE (IF active["s0"] THEN <<"s0">> ELSE <<>>) \o (IF active["s01"] THEN <<"s01">> ELSE <<>>) \o (IF active["s011"] THEN <<"s011">> ELSE <<>>) \o (IF active["s012"] THEN <<"s012">> ELSE <<>>) \o (IF active["s02"] THEN <<"s02">> ELSE <<>>) \o (IF active["s021"] THEN <<"s021">> ELSE <<>>) \o (IF active["s022"] THEN <<"s022">> ELSE <<>>) \o (IF active["s1"] THEN <<"s1">> ELSE <<>>) \o (IF active["s2"] THEN <<"s2">> ELSE <<>>) \o (IF active["pass"] THEN <<"pass">> ELSE <<>>) \o (IF active["fail"] THEN <<"fail">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = [s \in FlatStates |-> FALSE], !.phase = "end"],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == IF active["pass"] THEN "pass" ELSE IF active["fail"] THEN "fail" ELSE None

\* AppendixD.tla's CutHere.
\* @type: Bool;
CutHere ==
    \/ CanStart /\ StartResult.m.cut
    \/ phase = "loop" /\ EventlessSelection.cut
    \/ CanEventless /\ EventlessResult.m.cut
    \/ CanInternal /\ InternalResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut
    \/ CanStop /\ StopResult.m.cut

\* The cut a step of the loop can reach. The start, the loop and the exit
\* are distinct phases, so CutHere under a step's guard is its own phase's
\* part; the loop's steps share all of the loop's, since an eventless step
\* and an external one are both enabled where RunToCompletion is taken out.
\* Each step carries only its phase's cut, so a symbolic run does not
\* expand the other phases' results in it (docs/adr/0156, D17, decision 7).
\* @type: Bool;
CutInLoop ==
    \/ EventlessSelection.cut
    \/ (CanEventless \/ CanInternal) /\ EventlessResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut

\* @type: Bool;
Start == CanStart /\ ~StartResult.m.cut /\ Becomes(StartResult) /\ UNCHANGED <<arrived, outcome>>

\* AppendixD.tla's Eventless and Internal, which the trace and properties
\* modules name; Step takes them as Macrostep.
\* @type: Bool;
Eventless == CanEventless /\ ~CutInLoop /\ Becomes(EventlessResult) /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
Internal == CanInternal /\ ~CutInLoop /\ Becomes(InternalResult) /\ UNCHANGED <<arrived, outcome>>

\* Eventless \/ Internal: both results are NextInMacrostep(Machine), so the
\* step is written with it once.
\* @type: Bool;
Macrostep ==
    /\ CanEventless \/ CanInternal
    /\ ~CutInLoop
    /\ Becomes(EventlessResult)
    /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
External == CanExternal /\ ~CutInLoop /\ Becomes(ExternalResult) /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
Stop ==
    CanStop /\ ~StopResult.m.cut /\ Becomes(StopResult) /\ outcome' = StopOutcome /\ UNCHANGED arrived

\* AppendixD.tla's Due.
\* @type: Int => Bool;
Due(i) ==
    /\ phase = "loop"
    /\ ArriveSettled => Settled
    /\ externalQueue' = Append(externalQueue, delayed[i])
    /\ delayed' = SubSeq(delayed, 1, i - 1) \o SubSeq(delayed, i + 1, Len(delayed))
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, datamodel, internalQueue, currentEvent,
                   phase, arrived, outcome>>

\* AppendixD.tla's Arrive.
\* @type: $event => Bool;
Arrive(e) ==
    /\ phase = "loop"
    /\ IF ArriveSettled THEN Settled ELSE arrived < MaxOutside
    /\ externalQueue' = Append(externalQueue, e)
    /\ arrived' = IF ArriveSettled THEN arrived ELSE arrived + 1
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, datamodel, internalQueue, delayed,
                   currentEvent, phase, outcome>>

\* @type: Bool;
Step == Start \/ Macrostep \/ External \/ Stop

\* @type: Bool;
Next ==
    \/ Step
    \/ \E i \in DOMAIN delayed : Due(i)
    \/ \E e \in Outside : Arrive(e)

\* @type: Bool;
Spec == Init /\ [][Next]_vars

\* AppendixD.tla's Moves.
\* @type: $fresult => Bool;
Moves(r) == Kept(r.m) # Machine \/ r.told # told

\* AppendixD.tla's StepEnabled.
\* @type: Bool;
StepEnabled ==
    \/ CanStart /\ Moves(StartResult)
    \/ CanEventless /\ Moves(EventlessResult)
    \/ CanInternal /\ Moves(InternalResult)
    \/ CanExternal /\ Moves(ExternalResult)
    \/ CanStop /\ (Moves(StopResult) \/ StopOutcome # outcome)

\* AppendixD.tla's LiveSpec.
\* @type: Bool;
LiveSpec == Spec /\ ([]<>(~StepEnabled) \/ []<><<Step>>_vars)

\* AppendixD.tla's LegalConfiguration, of the configuration active holds.
\* @type: Bool;
OneChildOfScxml ==
    (active["s0"] \/ active["s01"] \/ active["s011"] \/ active["s012"] \/ active["s02"] \/ active["s021"] \/ active["s022"] \/ active["s1"] \/ active["s2"] \/ active["pass"] \/ active["fail"]) => (IF active["s0"] THEN 1 ELSE 0) + (IF active["s1"] THEN 1 ELSE 0) + (IF active["s2"] THEN 1 ELSE 0) + (IF active["pass"] THEN 1 ELSE 0) + (IF active["fail"] THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound ==
    /\ active["s0"] => (IF active["s01"] THEN 1 ELSE 0) + (IF active["s02"] THEN 1 ELSE 0) = 1
    /\ active["s01"] => (IF active["s011"] THEN 1 ELSE 0) + (IF active["s012"] THEN 1 ELSE 0) = 1
    /\ active["s02"] => (IF active["s021"] THEN 1 ELSE 0) + (IF active["s022"] THEN 1 ELSE 0) = 1
\* @type: Bool;
EveryChildOfParallel == TRUE
\* @type: Bool;
AncestorsClosed ==
    /\ active["s01"] => active["s0"]
    /\ active["s011"] => active["s01"]
    /\ active["s012"] => active["s01"]
    /\ active["s02"] => active["s0"]
    /\ active["s021"] => active["s02"]
    /\ active["s022"] => active["s02"]
\* No history is a state active holds.
\* @type: Bool;
NoPseudoState == TRUE

\* @type: Bool;
LegalConfiguration ==
    /\ OneChildOfScxml
    /\ OneChildOfCompound
    /\ EveryChildOfParallel
    /\ AncestorsClosed
    /\ NoPseudoState

\* AppendixD.tla's ChildrenExitFirst.
\* @type: Bool;
ChildrenExitFirst ==
    \A i, j \in DOMAIN told.exited :
        i < j => <<told.exited[j], told.exited[i]>> \notin DescendantPairs

\* AppendixD.tla's ParentsEnterFirst.
\* @type: Bool;
ParentsEnterFirst ==
    \A i, j \in DOMAIN told.entered :
        i < j => <<told.entered[i], told.entered[j]>> \notin DescendantPairs

\* The test's verdict: the session never ends in fail, and it ends in pass.
NeverFails == outcome # "fail"
Passes == <>(outcome = "pass")
====
