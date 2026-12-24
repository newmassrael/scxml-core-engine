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
\* Gomard and Sestoft 1993): the configuration is the record active of one
\* flag a state, each history's value is one too (recorded), each queue is a
\* record of as many slots as its capacity, and a selection picks a row or 0
\* for each atomic state in document order. The
\* module W3CTest388 instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS DocumentTables, Effects, W3CTest388Assumptions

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
  @typeAlias: services = Str -> Int;
*)
DocTypes == TRUE

\* Whether every lane writes the document's variables in the saved form
\* after each step, which a run trace of it says (docs/adr/0156, D17).
\* @type: Bool;
DocDataSaved == FALSE

(*
  @typeAlias: fconf = {s_s0: Bool, s_s01: Bool, s_s011: Bool, s_s012: Bool,
                       s_s02: Bool, s_s021: Bool, s_s022: Bool, s_s1: Bool,
                       s_s2: Bool, s_pass: Bool, s_fail: Bool};
  @typeAlias: fhist = {s_s0HistShallow: $fconf, s_s0HistDeep: $fconf};
  @typeAlias: fqueue = {len: Int, over: Bool, s1: $event};
  @typeAlias: fdelayed = {len: Int, over: Bool, s1: $pending};
  @typeAlias: fmachine = {conf: $fconf, hist: $fhist, data: $data,
                          intq: $fqueue, extq: $fqueue, delayed: $fdelayed, armed: $fdelayed,
                          event: $event, phase: Str, calls: Seq($call), cut: Bool,
                          made: Seq($made), inv: Set(Str)};
  @typeAlias: fawaited = {state: Str, events: Seq($event)};
  @typeAlias: fanswer = {intq: Seq($event), extq: Seq($event), wait: Seq($fawaited),
                         services: $services, kept: Bool, cut: Bool};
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
    Outside

VARIABLES
    \* the active states, a flag of each state of FlatStates
    \* @type: $fconf;
    active,
    \* the states each history holds, a record of such flags a history
    \* @type: $fhist;
    recorded,
    \* @type: $data;
    datamodel,
    \* @type: $fqueue;
    internalQueue,
    \* @type: $fqueue;
    externalQueue,
    \* @type: $fdelayed;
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
    outcome,
    \* the states left to invoke once the macrostep is done
    \* @type: Set(Str);
    invoking,
    \* the state of the seams the document calls
    \* @type: $services;
    services,
    \* the completions of the calls that wait, each with the state that made
    \* its call
    \* @type: Seq($fawaited);
    awaited

vars == <<active, recorded, datamodel, internalQueue, externalQueue, delayed,
          currentEvent, phase, told, arrived, outcome, invoking, services, awaited>>

\* The states a configuration may hold, and the histories.
\* @type: Set(Str);
FlatStates == {"s0", "s01", "s011", "s012", "s02", "s021", "s022", "s1", "s2", "pass", "fail"}

\* @type: Set(Str);
FlatHistories == {"s0HistShallow", "s0HistDeep"}

\* The configuration no state of which is active.
\* @type: $fconf;
Inactive == [s_s0 |-> FALSE, s_s01 |-> FALSE, s_s011 |-> FALSE,
             s_s012 |-> FALSE, s_s02 |-> FALSE, s_s021 |-> FALSE,
             s_s022 |-> FALSE, s_s1 |-> FALSE, s_s2 |-> FALSE,
             s_pass |-> FALSE, s_fail |-> FALSE]

\* The history values of no history that has recorded.
\* @type: $fhist;
UnrecordedHistories == [s_s0HistShallow |-> Inactive,
                        s_s0HistDeep |-> Inactive]

\* The set of the states the configuration c holds.
\* @type: $fconf => Set(Str);
ConfSet(c) ==
    (IF c.s_s0 THEN {"s0"} ELSE {})
    \cup (IF c.s_s01 THEN {"s01"} ELSE {})
    \cup (IF c.s_s011 THEN {"s011"} ELSE {})
    \cup (IF c.s_s012 THEN {"s012"} ELSE {})
    \cup (IF c.s_s02 THEN {"s02"} ELSE {})
    \cup (IF c.s_s021 THEN {"s021"} ELSE {})
    \cup (IF c.s_s022 THEN {"s022"} ELSE {})
    \cup (IF c.s_s1 THEN {"s1"} ELSE {})
    \cup (IF c.s_s2 THEN {"s2"} ELSE {})
    \cup (IF c.s_pass THEN {"pass"} ELSE {})
    \cup (IF c.s_fail THEN {"fail"} ELSE {})

\* The configuration that holds the states of the set states, as
\* the document's conditions and blocks read it.
\* @type: Set(Str) => $fconf;
ConfRecord(states) == [s_s0 |-> "s0" \in states, s_s01 |-> "s01" \in states,
                       s_s011 |-> "s011" \in states,
                       s_s012 |-> "s012" \in states,
                       s_s02 |-> "s02" \in states,
                       s_s021 |-> "s021" \in states,
                       s_s022 |-> "s022" \in states, s_s1 |-> "s1" \in states,
                       s_s2 |-> "s2" \in states, s_pass |-> "pass" \in states,
                       s_fail |-> "fail" \in states]

\* The history values h as the function of each history to the set
\* it holds.
\* @type: $fhist => (Str -> Set(Str));
HistSets(h) ==
    [x \in FlatHistories |->
        CASE x = "s0HistShallow" -> ConfSet(h.s_s0HistShallow)
          [] x = "s0HistDeep" -> ConfSet(h.s_s0HistDeep)
          [] OTHER -> {}]

\* The refinement mapping to AppendixD.tla's variables: the
\* configuration and the history values as the sets their records
\* stand for. Each queue is mapped where the document's module
\* instantiates AppendixD.tla, by the sequence its slots hold.
\* @type: Set(Str);
configuration == ConfSet(active)

\* @type: Str -> Set(Str);
historyValue == HistSets(recorded)

\* AppendixD.tla's NoAnswer.
\* @type: $services => $fanswer;
NoAnswer(sv) == [intq |-> <<>>, extq |-> <<>>, wait |-> <<>>, services |-> sv, kept |-> TRUE, cut |-> FALSE]

\* AppendixD.tla's AnswerAfter.
\* @type: ($fanswer, $fanswer) => $fanswer;
AnswerAfter(a, b) ==
    [intq |-> a.intq \o b.intq, extq |-> a.extq \o b.extq, wait |-> a.wait \o b.wait,
     services |-> b.services, kept |-> a.kept /\ b.kept, cut |-> a.cut \/ b.cut]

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

\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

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

\* @type: Str -> Set(Str);
DocTakers == [t \in {} |-> {}]

\* @type: $event => Bool;
DocEventOK(e) == VariantTag(e) \in DocEventTags

\* @type: $data => Bool;
DocDataOK(d) == d.Var1 \in Int

\* The document makes no call of the host.
\* @type: $call => Bool;
DocCallOK(c) == FALSE

\* @type: (Str, $data, $event, $fconf) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 1" -> Holds(data.Var1 = 1)
      [] cond = "Var1 == 2" -> Holds(data.Var1 = 2)
      [] cond = "Var1 == 3" -> Holds(data.Var1 = 3)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, $fconf, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "states.s0.transitions[0]" -> Effect(data, <<>>, <<>>, <<Variant("Delay", [event |-> Variant("Ev_timeout", UNIT), id |-> Absent, delay |-> <<50, 115>>])>>, <<>>)
      [] block = "onentry s0" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry s011" -> Effect(data, <<Variant("Ev_entering_2es011", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s012" -> Effect(data, <<Variant("Ev_entering_2es012", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s021" -> Effect(data, <<Variant("Ev_entering_2es021", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s022" -> Effect(data, <<Variant("Ev_entering_2es022", UNIT)>>, <<>>, <<>>, <<>>)
      [] OTHER -> Unchanged(data)

\* The document calls no seam.
\* @type: Set(Str);
DocInvokers == {}

\* @type: Set($services);
DocServicesStart == {[v \in {} |-> 0]}

\* @type: Set($services);
DocServices == {[v \in {} |-> 0]}

\* @type: (Str, $data, $event, $fconf, $services) => Set($fanswer);
DocInvoke(state, data, event, conf, sv) == {}

\* The queue of no event.
\* @type: $fqueue;
QueueEmpty ==
    [len |-> 0,
     over |-> FALSE,
     s1 |-> DocNoEvent]

\* The events of q, then those of s (AppendixD.tla's \o), with over where
\* they are more than the capacity.
\* @type: ($fqueue, Seq($event)) => $fqueue;
QueueCat(q, s) ==
    [len |-> q.len + Len(s),
     over |-> q.over \/ q.len + Len(s) > QueueCapacity,
     s1 |-> IF 1 <= q.len THEN q.s1 ELSE IF 1 - q.len <= Len(s) THEN s[1 - q.len] ELSE DocNoEvent]

\* The events of q but its first (AppendixD.tla's Tail).
\* @type: $fqueue => $fqueue;
QueueTail(q) ==
    [len |-> q.len - 1,
     over |-> q.over,
     s1 |-> DocNoEvent]

\* The events q holds, as the sequence AppendixD.tla holds.
\* @type: $fqueue => Seq($event);
QueueSeq(q) == SubSeq(<<q.s1>>, 1, IF q.len > QueueCapacity THEN QueueCapacity ELSE q.len)

\* The queue of no event.
\* @type: $fdelayed;
DelayedEmpty ==
    [len |-> 0,
     over |-> FALSE,
     s1 |-> [event |-> DocNoEvent, id |-> Absent, mark |-> 0, internal |-> FALSE, out |-> <<>>]]

\* The sends s in the slots of q, with over where q was or where the most
\* held at once while they were made, peak, are more than the capacity
\* (Effects.tla's Timed and TimedPeak).
\* @type: ($fdelayed, Seq($pending), Int) => $fdelayed;
DelayedOf(q, s, peak) ==
    [len |-> Len(s),
     over |-> q.over \/ peak > DelayedCapacity,
     s1 |-> IF 1 <= Len(s) THEN s[1] ELSE [event |-> DocNoEvent, id |-> Absent, mark |-> 0, internal |-> FALSE, out |-> <<>>]]

\* The event at the place i of q.
\* @type: ($fdelayed, Int) => $pending;
DelayedAt(q, i) ==
    CASE i = 1 -> q.s1
      [] OTHER -> [event |-> DocNoEvent, id |-> Absent, mark |-> 0, internal |-> FALSE, out |-> <<>>]

\* The events of q but the one at the place i.
\* @type: ($fdelayed, Int) => $fdelayed;
DelayedRemove(q, i) ==
    [len |-> q.len - 1,
     over |-> q.over,
     s1 |-> IF 1 < i THEN q.s1 ELSE [event |-> DocNoEvent, id |-> Absent, mark |-> 0, internal |-> FALSE, out |-> <<>>]]

\* The events q holds, as the sequence AppendixD.tla holds.
\* @type: $fdelayed => Seq($pending);
DelayedSeq(q) == SubSeq(<<q.s1>>, 1, IF q.len > DelayedCapacity THEN DelayedCapacity ELSE q.len)

\* No queue was ever given more events than its capacity: past it a queue
\* is no longer AppendixD.tla's, so a run that reaches it is a violation,
\* never an event dropped.
\* @type: Bool;
NoOverflow == ~internalQueue.over /\ ~externalQueue.over /\ ~delayed.over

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
            armed |-> delayed, event |-> currentEvent, phase |-> phase, calls |-> <<>>,
            cut |-> FALSE, made |-> <<>>, inv |-> invoking]

\* @type: $ftold;
NoTold == [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>, called |-> <<>>]

\* AppendixD.tla's Unstarted.
\* @type: $fmachine;
Unstarted == [conf |-> Inactive, hist |-> UnrecordedHistories,
              data |-> DocData0, intq |-> QueueEmpty, extq |-> QueueEmpty,
              delayed |-> DelayedEmpty, armed |-> DelayedEmpty,
              event |-> DocNoEvent, phase |-> "start", calls |-> <<>>, cut |-> FALSE,
              made |-> <<>>, inv |-> {}]

\* @type: $fmachine => $fmachine;
Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]

\* AppendixD.tla's RunBlock, of a block the document writes: the block's
\* timers run on the sends pending as it begins (Effects.tla's Timed), the
\* most held at once while they ran is held to the capacity, and the sends
\* they made are told by mark and delay (Effects.tla's TimedMade).
\* @type: (Str, $fmachine) => $fmachine;
RunBlock(b, m) ==
    LET blockPending == DelayedSeq(m.delayed)
        blockArmed == DelayedSeq(m.armed)
        blockEffect == DocExecute(b, m.data, m.event, m.conf, blockPending)
    IN  [m EXCEPT !.data = blockEffect.data, !.intq = QueueCat(@, blockEffect.raise),
                  !.extq = QueueCat(@, blockEffect.send),
                  !.delayed = DelayedOf(@, Timed(blockPending, blockEffect.timers, blockArmed),
                                        TimedPeak(blockPending, blockEffect.timers, blockArmed)),
                  !.calls = @ \o blockEffect.call, !.cut = @ \/ blockEffect.cut,
                  !.made = @ \o TimedMade(blockPending, blockEffect.timers, blockArmed)]

\* AppendixD.tla's SelectEventlessTransitions.
\* @type: $fmachine => $fselection;
SelectEventlessTransitions(m) ==
    LET nl_f5 == IF m.conf.s_s1 THEN 7 ELSE 0
        nl_f6 == IF m.conf.s_s2 THEN 8 ELSE 0
        nl_d5_r == ((nl_f5 = 7) /\ (((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s01) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s011) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s012) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s02) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s021) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s022) \/ ~(m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022)))
        nl_d6_r == ((nl_f6 = 8) /\ (((m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02) /\ m.hist.s_s0HistShallow.s_s01) \/ ((m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02) /\ m.hist.s_s0HistShallow.s_s02) \/ ~(m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02)))
        nl_br == (m.conf.s_s0 \/ m.conf.s_s01 \/ m.conf.s_s011 \/ m.conf.s_s012 \/ m.conf.s_s02 \/ m.conf.s_s021 \/ m.conf.s_s022 \/ m.conf.s_s1 \/ m.conf.s_s2 \/ m.conf.s_pass \/ m.conf.s_fail)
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
        ev_f1 == IF m.conf.s_s011 THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f2 == IF m.conf.s_s012 THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f3 == IF m.conf.s_s021 THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_f4 == IF m.conf.s_s022 THEN (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) THEN 1 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) THEN 3 ELSE (IF ((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) THEN 4 ELSE (IF ((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.holds) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 6 ELSE 0)))))) ELSE 0
        ev_d1_r == ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))
        ev_d2_r == ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5) \/ (ev_f2 = 6))
        ev_d3_r == ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3) \/ (ev_f3 = 4) \/ (ev_f3 = 5) \/ (ev_f3 = 6))
        ev_d4_r == ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3) \/ (ev_f4 = 4) \/ (ev_f4 = 5) \/ (ev_f4 = 6))
        ev_k1_1 == ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4) \/ (ev_f1 = 5) \/ (ev_f1 = 6))
        ev_br == (m.conf.s_s0 \/ m.conf.s_s01 \/ m.conf.s_s011 \/ m.conf.s_s012 \/ m.conf.s_s02 \/ m.conf.s_s021 \/ m.conf.s_s022 \/ m.conf.s_s1 \/ m.conf.s_s2 \/ m.conf.s_pass \/ m.conf.s_fail)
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
    IN  [pick |-> <<(IF ev_k4_1 THEN ev_f1 ELSE 0), (IF ev_k4_2 THEN ev_f2 ELSE 0), (IF ev_k4_3 THEN ev_f3 ELSE 0), (IF ev_k4_4 THEN ev_f4 ELSE 0), 0, 0, 0, 0>>, raise |-> (IF (m.conf.s_s011 /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf.s_s012 /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf.s_s021 /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>) \o (IF (m.conf.s_s022 /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c1.raise ELSE <<>>) \o (IF (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"})) THEN ev_c2.raise ELSE <<>>) \o (IF (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c3.raise ELSE <<>>) \o (IF (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"})) THEN ev_c4.raise ELSE <<>>) \o (IF (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"})) THEN ev_c5.raise ELSE <<>>), cut |-> ((m.conf.s_s011 /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf.s_s011 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf.s_s012 /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf.s_s012 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf.s_s021 /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf.s_s021 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut) \/ (m.conf.s_s022 /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.cut) \/ (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ (VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.cut) \/ (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.cut) \/ (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ (VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.cut) \/ (m.conf.s_s022 /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c1.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es012"}) /\ ev_c2.holds) /\ ~((VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c3.holds) /\ ~((VariantTag(e) \in {"Ev_entering_2es011"}) /\ ev_c4.holds) /\ (VariantTag(e) \in {"Ev_entering", "Ev_entering_2es011", "Ev_entering_2es012", "Ev_entering_2es021", "Ev_entering_2es022"}) /\ ev_c5.cut))]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0 \/ sel.pick[3] # 0 \/ sel.pick[4] # 0 \/ sel.pick[5] # 0 \/ sel.pick[6] # 0 \/ sel.pick[7] # 0 \/ sel.pick[8] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>) \o (IF sel.pick[3] # 0 THEN <<sel.pick[3]>> ELSE <<>>) \o (IF sel.pick[4] # 0 THEN <<sel.pick[4]>> ELSE <<>>) \o (IF sel.pick[5] # 0 THEN <<sel.pick[5]>> ELSE <<>>) \o (IF sel.pick[6] # 0 THEN <<sel.pick[6]>> ELSE <<>>) \o (IF sel.pick[7] # 0 THEN <<sel.pick[7]>> ELSE <<>>) \o (IF sel.pick[8] # 0 THEN <<sel.pick[8]>> ELSE <<>>)

\* The stage ms_xr1 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr1(ms_ex12, ms_e0) ==
    IF ms_ex12 THEN [ms_e0 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0

\* The stage ms_xr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr2(ms_ex11, ms_xr1) ==
    IF ms_ex11 THEN [ms_xr1 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1

\* The stage ms_xr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr3(ms_ex10, ms_xr2) ==
    IF ms_ex10 THEN [ms_xr2 EXCEPT !.conf.s_s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2

\* The stage ms_xr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr4(ms_ex9, ms_xr3) ==
    IF ms_ex9 THEN [ms_xr3 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr3

\* The stage ms_xr5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr5(ms_ex8, ms_xr4) ==
    IF ms_ex8 THEN [ms_xr4 EXCEPT !.conf.s_s022 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr4

\* The stage ms_xr6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr6(ms_ex7, ms_xr5) ==
    IF ms_ex7 THEN [ms_xr5 EXCEPT !.conf.s_s021 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr5

\* The stage ms_xr7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr7(ms_ex6, ms_xr6) ==
    IF ms_ex6 THEN [ms_xr6 EXCEPT !.conf.s_s02 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr6

\* The stage ms_xr8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr8(ms_ex5, ms_xr7) ==
    IF ms_ex5 THEN [ms_xr7 EXCEPT !.conf.s_s012 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr7

\* The stage ms_xr9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr9(ms_ex4, ms_xr8) ==
    IF ms_ex4 THEN [ms_xr8 EXCEPT !.conf.s_s011 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr8

\* The stage ms_xr10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr10(ms_ex3, ms_xr9) ==
    IF ms_ex3 THEN [ms_xr9 EXCEPT !.conf.s_s01 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr9

\* The stage ms_xr11 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr11(ms_ex0, ms_xr10) ==
    IF ms_ex0 THEN [ms_xr10 EXCEPT !.conf.s_s0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr10

\* The stage ms_xo1 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo1(ms_ex0, ms_e0) ==
    IF ms_ex0 THEN [ms_e0 EXCEPT !.conf.s_s0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0

\* The stage ms_xo2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo2(ms_ex3, ms_xo1) ==
    IF ms_ex3 THEN [ms_xo1 EXCEPT !.conf.s_s01 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1

\* The stage ms_xo3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo3(ms_ex4, ms_xo2) ==
    IF ms_ex4 THEN [ms_xo2 EXCEPT !.conf.s_s011 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2

\* The stage ms_xo4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo4(ms_ex5, ms_xo3) ==
    IF ms_ex5 THEN [ms_xo3 EXCEPT !.conf.s_s012 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo3

\* The stage ms_xo5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo5(ms_ex6, ms_xo4) ==
    IF ms_ex6 THEN [ms_xo4 EXCEPT !.conf.s_s02 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo4

\* The stage ms_xo6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo6(ms_ex7, ms_xo5) ==
    IF ms_ex7 THEN [ms_xo5 EXCEPT !.conf.s_s021 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo5

\* The stage ms_xo7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo7(ms_ex8, ms_xo6) ==
    IF ms_ex8 THEN [ms_xo6 EXCEPT !.conf.s_s022 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo6

\* The stage ms_xo8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo8(ms_ex9, ms_xo7) ==
    IF ms_ex9 THEN [ms_xo7 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo7

\* The stage ms_xo9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo9(ms_ex10, ms_xo8) ==
    IF ms_ex10 THEN [ms_xo8 EXCEPT !.conf.s_s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo8

\* The stage ms_xo10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo10(ms_ex11, ms_xo9) ==
    IF ms_ex11 THEN [ms_xo9 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo9

\* The stage ms_xo11 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo11(ms_ex12, ms_xo10) ==
    IF ms_ex12 THEN [ms_xo10 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo10

\* The stage ms_left of Microstep.
\* @type: (Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, $fmachine) => $fmachine;
Microstep_left(ms_ex0, ms_ex3, ms_ex4, ms_ex5, ms_ex6, ms_ex7, ms_ex8, ms_ex9, ms_ex10, ms_ex11, ms_ex12, ms_exited) ==
    [ms_exited EXCEPT !.conf.s_s0 = @ /\ ~ms_ex0, !.conf.s_s01 = @ /\ ~ms_ex3, !.conf.s_s011 = @ /\ ~ms_ex4, !.conf.s_s012 = @ /\ ~ms_ex5, !.conf.s_s02 = @ /\ ~ms_ex6, !.conf.s_s021 = @ /\ ~ms_ex7, !.conf.s_s022 = @ /\ ~ms_ex8, !.conf.s_s1 = @ /\ ~ms_ex9, !.conf.s_s2 = @ /\ ~ms_ex10, !.conf.s_pass = @ /\ ~ms_ex11, !.conf.s_fail = @ /\ ~ms_ex12]

\* The stage ms_c1 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c1(sel, ms_left) ==
    IF sel.pick[1] = 1 THEN RunBlock("states.s0.transitions[0]", ms_left) ELSE ms_left

\* The stage ms_c2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c2(sel, ms_c1) ==
    IF sel.pick[2] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c1) ELSE ms_c1

\* The stage ms_c3 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c3(sel, ms_c2) ==
    IF sel.pick[3] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c2) ELSE ms_c2

\* The stage ms_c4 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c4(sel, ms_c3) ==
    IF sel.pick[4] = 1 THEN RunBlock("states.s0.transitions[0]", ms_c3) ELSE ms_c3

\* The stage ms_nd1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nd1(ms_fired, ms_fp0) ==
    LET ms_nd1a == [ms_fired EXCEPT !.conf.s_s0 = TRUE]
        ms_nd1b == RunBlock("onentry s0", ms_nd1a)
    IN  IF ms_fp0 THEN ms_nd1b ELSE ms_fired

\* The stage ms_nd2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd2(ms_in3, ms_nd1) ==
    LET ms_nd2a == [ms_nd1 EXCEPT !.conf.s_s01 = TRUE]
    IN  IF ms_in3 THEN ms_nd2a ELSE ms_nd1

\* The stage ms_nd3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd3(ms_in4, ms_nd2) ==
    LET ms_nd3a == [ms_nd2 EXCEPT !.conf.s_s011 = TRUE]
        ms_nd3b == RunBlock("onentry s011", ms_nd3a)
    IN  IF ms_in4 THEN ms_nd3b ELSE ms_nd2

\* The stage ms_nd4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd4(ms_fr5, ms_nd3) ==
    LET ms_nd4a == [ms_nd3 EXCEPT !.conf.s_s012 = TRUE]
        ms_nd4b == RunBlock("onentry s012", ms_nd4a)
    IN  IF ms_fr5 THEN ms_nd4b ELSE ms_nd3

\* The stage ms_nd5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd5(ms_in6, ms_nd4) ==
    LET ms_nd5a == [ms_nd4 EXCEPT !.conf.s_s02 = TRUE]
    IN  IF ms_in6 THEN ms_nd5a ELSE ms_nd4

\* The stage ms_nd6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd6(ms_in7, ms_nd5) ==
    LET ms_nd6a == [ms_nd5 EXCEPT !.conf.s_s021 = TRUE]
        ms_nd6b == RunBlock("onentry s021", ms_nd6a)
    IN  IF ms_in7 THEN ms_nd6b ELSE ms_nd5

\* The stage ms_nd7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd7(ms_fr8, ms_nd6) ==
    LET ms_nd7a == [ms_nd6 EXCEPT !.conf.s_s022 = TRUE]
        ms_nd7b == RunBlock("onentry s022", ms_nd7a)
    IN  IF ms_fr8 THEN ms_nd7b ELSE ms_nd6

\* The stage ms_nd8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd8(ms_fr9, ms_nd7) ==
    LET ms_nd8a == [ms_nd7 EXCEPT !.conf.s_s1 = TRUE]
    IN  IF ms_fr9 THEN ms_nd8a ELSE ms_nd7

\* The stage ms_nd9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd9(ms_fr10, ms_nd8) ==
    LET ms_nd9a == [ms_nd8 EXCEPT !.conf.s_s2 = TRUE]
    IN  IF ms_fr10 THEN ms_nd9a ELSE ms_nd8

\* The stage ms_nd10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd10(ms_fr11, ms_nd9) ==
    LET ms_nd10a == [ms_nd9 EXCEPT !.conf.s_pass = TRUE]
        ms_nd10e == [ms_nd10a EXCEPT !.phase = "exit"]
    IN  IF ms_fr11 THEN ms_nd10e ELSE ms_nd9

\* The stage ms_nd11 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd11(ms_fr12, ms_nd10) ==
    LET ms_nd11a == [ms_nd10 EXCEPT !.conf.s_fail = TRUE]
        ms_nd11e == [ms_nd11a EXCEPT !.phase = "exit"]
    IN  IF ms_fr12 THEN ms_nd11e ELSE ms_nd10

\* The stage ms_nr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nr1(ms_fired, ms_fr12) ==
    LET ms_nr1a == [ms_fired EXCEPT !.conf.s_fail = TRUE]
        ms_nr1e == [ms_nr1a EXCEPT !.phase = "exit"]
    IN  IF ms_fr12 THEN ms_nr1e ELSE ms_fired

\* The stage ms_nr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr2(ms_fr11, ms_nr1) ==
    LET ms_nr2a == [ms_nr1 EXCEPT !.conf.s_pass = TRUE]
        ms_nr2e == [ms_nr2a EXCEPT !.phase = "exit"]
    IN  IF ms_fr11 THEN ms_nr2e ELSE ms_nr1

\* The stage ms_nr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr3(ms_fr10, ms_nr2) ==
    LET ms_nr3a == [ms_nr2 EXCEPT !.conf.s_s2 = TRUE]
    IN  IF ms_fr10 THEN ms_nr3a ELSE ms_nr2

\* The stage ms_nr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr4(ms_fr9, ms_nr3) ==
    LET ms_nr4a == [ms_nr3 EXCEPT !.conf.s_s1 = TRUE]
    IN  IF ms_fr9 THEN ms_nr4a ELSE ms_nr3

\* The stage ms_nr5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr5(ms_fr8, ms_nr4) ==
    LET ms_nr5a == [ms_nr4 EXCEPT !.conf.s_s022 = TRUE]
        ms_nr5b == RunBlock("onentry s022", ms_nr5a)
    IN  IF ms_fr8 THEN ms_nr5b ELSE ms_nr4

\* The stage ms_nr6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr6(ms_in7, ms_nr5) ==
    LET ms_nr6a == [ms_nr5 EXCEPT !.conf.s_s021 = TRUE]
        ms_nr6b == RunBlock("onentry s021", ms_nr6a)
    IN  IF ms_in7 THEN ms_nr6b ELSE ms_nr5

\* The stage ms_nr7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr7(ms_in6, ms_nr6) ==
    LET ms_nr7a == [ms_nr6 EXCEPT !.conf.s_s02 = TRUE]
    IN  IF ms_in6 THEN ms_nr7a ELSE ms_nr6

\* The stage ms_nr8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr8(ms_fr5, ms_nr7) ==
    LET ms_nr8a == [ms_nr7 EXCEPT !.conf.s_s012 = TRUE]
        ms_nr8b == RunBlock("onentry s012", ms_nr8a)
    IN  IF ms_fr5 THEN ms_nr8b ELSE ms_nr7

\* The stage ms_nr9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr9(ms_in4, ms_nr8) ==
    LET ms_nr9a == [ms_nr8 EXCEPT !.conf.s_s011 = TRUE]
        ms_nr9b == RunBlock("onentry s011", ms_nr9a)
    IN  IF ms_in4 THEN ms_nr9b ELSE ms_nr8

\* The stage ms_nr10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr10(ms_in3, ms_nr9) ==
    LET ms_nr10a == [ms_nr9 EXCEPT !.conf.s_s01 = TRUE]
    IN  IF ms_in3 THEN ms_nr10a ELSE ms_nr9

\* The stage ms_nr11 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr11(ms_fp0, ms_nr10) ==
    LET ms_nr11a == [ms_nr10 EXCEPT !.conf.s_s0 = TRUE]
        ms_nr11b == RunBlock("onentry s0", ms_nr11a)
    IN  IF ms_fp0 THEN ms_nr11b ELSE ms_nr10

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_d1_r == ((sel.pick[1] = 1) \/ (sel.pick[1] = 2) \/ (sel.pick[1] = 3) \/ (sel.pick[1] = 4) \/ (sel.pick[1] = 5) \/ (sel.pick[1] = 6))
        ms_d2_r == ((sel.pick[2] = 1) \/ (sel.pick[2] = 2) \/ (sel.pick[2] = 3) \/ (sel.pick[2] = 4) \/ (sel.pick[2] = 5) \/ (sel.pick[2] = 6))
        ms_d3_r == ((sel.pick[3] = 1) \/ (sel.pick[3] = 2) \/ (sel.pick[3] = 3) \/ (sel.pick[3] = 4) \/ (sel.pick[3] = 5) \/ (sel.pick[3] = 6))
        ms_d4_r == ((sel.pick[4] = 1) \/ (sel.pick[4] = 2) \/ (sel.pick[4] = 3) \/ (sel.pick[4] = 4) \/ (sel.pick[4] = 5) \/ (sel.pick[4] = 6))
        ms_d5_r == ((sel.pick[5] = 7) /\ (((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s01) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s011) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s012) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s02) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s021) \/ ((m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022) /\ m.hist.s_s0HistDeep.s_s022) \/ ~(m.hist.s_s0HistDeep.s_s01 \/ m.hist.s_s0HistDeep.s_s011 \/ m.hist.s_s0HistDeep.s_s012 \/ m.hist.s_s0HistDeep.s_s02 \/ m.hist.s_s0HistDeep.s_s021 \/ m.hist.s_s0HistDeep.s_s022)))
        ms_d6_r == ((sel.pick[6] = 8) /\ (((m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02) /\ m.hist.s_s0HistShallow.s_s01) \/ ((m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02) /\ m.hist.s_s0HistShallow.s_s02) \/ ~(m.hist.s_s0HistShallow.s_s01 \/ m.hist.s_s0HistShallow.s_s02)))
        ms_ex0 == (m.conf.s_s0 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex3 == (m.conf.s_s01 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex4 == (m.conf.s_s011 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex5 == (m.conf.s_s012 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex6 == (m.conf.s_s02 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex7 == (m.conf.s_s021 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex8 == (m.conf.s_s022 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex9 == (m.conf.s_s1 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex10 == (m.conf.s_s2 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex11 == (m.conf.s_pass /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_ex12 == (m.conf.s_fail /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r \/ ms_d6_r))
        ms_hist == [m.hist EXCEPT !.s_s0HistShallow = IF (RecordHistory /\ ms_ex0) THEN [s_s0 |-> FALSE, s_s01 |-> m.conf.s_s01, s_s011 |-> FALSE, s_s012 |-> FALSE, s_s02 |-> m.conf.s_s02, s_s021 |-> FALSE, s_s022 |-> FALSE, s_s1 |-> FALSE, s_s2 |-> FALSE, s_pass |-> FALSE, s_fail |-> FALSE] ELSE @, !.s_s0HistDeep = IF (RecordHistory /\ ms_ex0) THEN [s_s0 |-> FALSE, s_s01 |-> (m.conf.s_s01 /\ ~DeepHistory), s_s011 |-> (m.conf.s_s011 /\ DeepHistory), s_s012 |-> (m.conf.s_s012 /\ DeepHistory), s_s02 |-> (m.conf.s_s02 /\ ~DeepHistory), s_s021 |-> (m.conf.s_s021 /\ DeepHistory), s_s022 |-> (m.conf.s_s022 /\ DeepHistory), s_s1 |-> FALSE, s_s2 |-> FALSE, s_pass |-> FALSE, s_fail |-> FALSE] ELSE @]
        ms_e0 == [m EXCEPT !.hist = ms_hist]
        ms_xr1 == Microstep_xr1(ms_ex12, ms_e0)
        ms_xr2 == Microstep_xr2(ms_ex11, ms_xr1)
        ms_xr3 == Microstep_xr3(ms_ex10, ms_xr2)
        ms_xr4 == Microstep_xr4(ms_ex9, ms_xr3)
        ms_xr5 == Microstep_xr5(ms_ex8, ms_xr4)
        ms_xr6 == Microstep_xr6(ms_ex7, ms_xr5)
        ms_xr7 == Microstep_xr7(ms_ex6, ms_xr6)
        ms_xr8 == Microstep_xr8(ms_ex5, ms_xr7)
        ms_xr9 == Microstep_xr9(ms_ex4, ms_xr8)
        ms_xr10 == Microstep_xr10(ms_ex3, ms_xr9)
        ms_xr11 == Microstep_xr11(ms_ex0, ms_xr10)
        ms_xo1 == Microstep_xo1(ms_ex0, ms_e0)
        ms_xo2 == Microstep_xo2(ms_ex3, ms_xo1)
        ms_xo3 == Microstep_xo3(ms_ex4, ms_xo2)
        ms_xo4 == Microstep_xo4(ms_ex5, ms_xo3)
        ms_xo5 == Microstep_xo5(ms_ex6, ms_xo4)
        ms_xo6 == Microstep_xo6(ms_ex7, ms_xo5)
        ms_xo7 == Microstep_xo7(ms_ex8, ms_xo6)
        ms_xo8 == Microstep_xo8(ms_ex9, ms_xo7)
        ms_xo9 == Microstep_xo9(ms_ex10, ms_xo8)
        ms_xo10 == Microstep_xo10(ms_ex11, ms_xo9)
        ms_xo11 == Microstep_xo11(ms_ex12, ms_xo10)
        ms_exited == IF ExitOrder THEN ms_xr11 ELSE ms_xo11
        ms_left == Microstep_left(ms_ex0, ms_ex3, ms_ex4, ms_ex5, ms_ex6, ms_ex7, ms_ex8, ms_ex9, ms_ex10, ms_ex11, ms_ex12, ms_exited)
        \* @type: Seq(Str);
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex12 THEN <<"fail">> ELSE <<>>) \o (IF ms_ex11 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex10 THEN <<"s2">> ELSE <<>>) \o (IF ms_ex9 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex8 THEN <<"s022">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s021">> ELSE <<>>) \o (IF ms_ex6 THEN <<"s02">> ELSE <<>>) \o (IF ms_ex5 THEN <<"s012">> ELSE <<>>) \o (IF ms_ex4 THEN <<"s011">> ELSE <<>>) \o (IF ms_ex3 THEN <<"s01">> ELSE <<>>) \o (IF ms_ex0 THEN <<"s0">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"s0">> ELSE <<>>) \o (IF ms_ex3 THEN <<"s01">> ELSE <<>>) \o (IF ms_ex4 THEN <<"s011">> ELSE <<>>) \o (IF ms_ex5 THEN <<"s012">> ELSE <<>>) \o (IF ms_ex6 THEN <<"s02">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s021">> ELSE <<>>) \o (IF ms_ex8 THEN <<"s022">> ELSE <<>>) \o (IF ms_ex9 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex10 THEN <<"s2">> ELSE <<>>) \o (IF ms_ex11 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex12 THEN <<"fail">> ELSE <<>>)
        ms_c1 == Microstep_c1(sel, ms_left)
        ms_c2 == Microstep_c2(sel, ms_c1)
        ms_c3 == Microstep_c3(sel, ms_c2)
        ms_c4 == Microstep_c4(sel, ms_c3)
        ms_fired == ms_c4
        ms_fp0 == (((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)) /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)) /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s01 /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s01 /\ (((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s01) \/ ((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s02) \/ ~(ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02))) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ EntryUpToActive /\ (((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s02) \/ ~(ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02)) /\ ~ms_fired.conf.s_s0) \/ ((sel.pick[6] = 8) /\ EnterAncestors /\ ~EntryUpToActive /\ (((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s02) \/ ~(ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02)) /\ (((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s01) \/ ((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s02) \/ ~(ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02))))
        ms_fr3 == (((sel.pick[5] = 7) /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((sel.pick[6] = 8) /\ (ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s01))
        ms_fp3 == (((sel.pick[5] = 7) /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012)) /\ ~(HistoryEntryInactive /\ ms_fired.conf.s_s01)) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011 /\ ~ms_fired.conf.s_s01) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012 /\ ~ms_fired.conf.s_s01) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))))
        ms_fr4 == ((sel.pick[5] = 7) /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011)
        ms_fr5 == ((sel.pick[5] = 7) /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012)
        ms_fr6 == (((sel.pick[5] = 7) /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((sel.pick[6] = 8) /\ (((ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02) /\ ms_hist.s_s0HistShallow.s_s02) \/ ~(ms_hist.s_s0HistShallow.s_s01 \/ ms_hist.s_s0HistShallow.s_s02))))
        ms_fp6 == (((sel.pick[5] = 7) /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)) /\ ~(HistoryEntryInactive /\ ms_fired.conf.s_s02)) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021 /\ ~ms_fired.conf.s_s02) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021 /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ EntryUpToActive /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)) /\ ~ms_fired.conf.s_s02) \/ ((sel.pick[5] = 7) /\ EnterAncestors /\ ~EntryUpToActive /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)) /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s01) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s011) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s012) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s02) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021) \/ ((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022))))
        ms_fr7 == ((sel.pick[5] = 7) /\ (ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s021)
        ms_fr8 == ((sel.pick[5] = 7) /\ (((ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022) /\ ms_hist.s_s0HistDeep.s_s022) \/ ~(ms_hist.s_s0HistDeep.s_s01 \/ ms_hist.s_s0HistDeep.s_s011 \/ ms_hist.s_s0HistDeep.s_s012 \/ ms_hist.s_s0HistDeep.s_s02 \/ ms_hist.s_s0HistDeep.s_s021 \/ ms_hist.s_s0HistDeep.s_s022)))
        ms_fr9 == ((sel.pick[1] = 1) \/ (sel.pick[2] = 1) \/ (sel.pick[3] = 1) \/ (sel.pick[4] = 1))
        ms_fr10 == ((sel.pick[1] = 2) \/ (sel.pick[2] = 2) \/ (sel.pick[3] = 2) \/ (sel.pick[4] = 2))
        ms_fr11 == ((sel.pick[1] = 4) \/ (sel.pick[2] = 4) \/ (sel.pick[3] = 4) \/ (sel.pick[4] = 4))
        ms_fr12 == ((sel.pick[1] = 3) \/ (sel.pick[1] = 5) \/ (sel.pick[1] = 6) \/ (sel.pick[2] = 3) \/ (sel.pick[2] = 5) \/ (sel.pick[2] = 6) \/ (sel.pick[3] = 3) \/ (sel.pick[3] = 5) \/ (sel.pick[3] = 6) \/ (sel.pick[4] = 3) \/ (sel.pick[4] = 5) \/ (sel.pick[4] = 6))
        ms_in3 == (ms_fr3 \/ ms_fp3)
        ms_in4 == (ms_fr4 \/ ms_fr3)
        ms_in6 == (ms_fr6 \/ ms_fp6)
        ms_in7 == (ms_fr7 \/ ms_fr6)
        ms_nd1 == Microstep_nd1(ms_fired, ms_fp0)
        ms_nd2 == Microstep_nd2(ms_in3, ms_nd1)
        ms_nd3 == Microstep_nd3(ms_in4, ms_nd2)
        ms_nd4 == Microstep_nd4(ms_fr5, ms_nd3)
        ms_nd5 == Microstep_nd5(ms_in6, ms_nd4)
        ms_nd6 == Microstep_nd6(ms_in7, ms_nd5)
        ms_nd7 == Microstep_nd7(ms_fr8, ms_nd6)
        ms_nd8 == Microstep_nd8(ms_fr9, ms_nd7)
        ms_nd9 == Microstep_nd9(ms_fr10, ms_nd8)
        ms_nd10 == Microstep_nd10(ms_fr11, ms_nd9)
        ms_nd11 == Microstep_nd11(ms_fr12, ms_nd10)
        ms_nr1 == Microstep_nr1(ms_fired, ms_fr12)
        ms_nr2 == Microstep_nr2(ms_fr11, ms_nr1)
        ms_nr3 == Microstep_nr3(ms_fr10, ms_nr2)
        ms_nr4 == Microstep_nr4(ms_fr9, ms_nr3)
        ms_nr5 == Microstep_nr5(ms_fr8, ms_nr4)
        ms_nr6 == Microstep_nr6(ms_in7, ms_nr5)
        ms_nr7 == Microstep_nr7(ms_in6, ms_nr6)
        ms_nr8 == Microstep_nr8(ms_fr5, ms_nr7)
        ms_nr9 == Microstep_nr9(ms_in4, ms_nr8)
        ms_nr10 == Microstep_nr10(ms_in3, ms_nr9)
        ms_nr11 == Microstep_nr11(ms_fp0, ms_nr10)
        ms_entered == IF EntryOrder THEN ms_nd11 ELSE ms_nr11
        \* @type: Seq(Str);
        ms_entrySeq == IF EntryOrder THEN (IF ms_fp0 THEN <<"s0">> ELSE <<>>) \o (IF ms_in3 THEN <<"s01">> ELSE <<>>) \o (IF ms_in4 THEN <<"s011">> ELSE <<>>) \o (IF ms_fr5 THEN <<"s012">> ELSE <<>>) \o (IF ms_in6 THEN <<"s02">> ELSE <<>>) \o (IF ms_in7 THEN <<"s021">> ELSE <<>>) \o (IF ms_fr8 THEN <<"s022">> ELSE <<>>) \o (IF ms_fr9 THEN <<"s1">> ELSE <<>>) \o (IF ms_fr10 THEN <<"s2">> ELSE <<>>) \o (IF ms_fr11 THEN <<"pass">> ELSE <<>>) \o (IF ms_fr12 THEN <<"fail">> ELSE <<>>) ELSE (IF ms_fr12 THEN <<"fail">> ELSE <<>>) \o (IF ms_fr11 THEN <<"pass">> ELSE <<>>) \o (IF ms_fr10 THEN <<"s2">> ELSE <<>>) \o (IF ms_fr9 THEN <<"s1">> ELSE <<>>) \o (IF ms_fr8 THEN <<"s022">> ELSE <<>>) \o (IF ms_in7 THEN <<"s021">> ELSE <<>>) \o (IF ms_in6 THEN <<"s02">> ELSE <<>>) \o (IF ms_fr5 THEN <<"s012">> ELSE <<>>) \o (IF ms_in4 THEN <<"s011">> ELSE <<>>) \o (IF ms_in3 THEN <<"s01">> ELSE <<>>) \o (IF ms_fp0 THEN <<"s0">> ELSE <<>>)
    IN  [m |-> ms_entered,
        told |-> [exited |-> ms_exitSeq, fired |-> Fired(sel), entered |-> ms_entrySeq,
                  called |-> ms_entered.calls]]

\* The calls of the document that wait, the most completions held at once.
\* @type: Int;
WaitingCalls == 0

\* AppendixD.tla's NotCancelled: no call of the document waits, so none is
\* held.
\* @type: (Seq($fawaited), Seq(Str)) => Seq($fawaited);
NotCancelled(nc_aw, nc_exited) == nc_aw

\* AppendixD.tla's TakeEvent.
\* @type: $fmachine => $fresult;
TakeEvent(m) ==
    LET tk_sel == SelectTransitions(m.event, m)
        tk_raised == [m EXCEPT !.intq = QueueCat(@, tk_sel.raise), !.cut = @ \/ tk_sel.cut]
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
        nm_raised == [m EXCEPT !.intq = QueueCat(@, nm_sel.raise), !.cut = @ \/ nm_sel.cut]
        nm_eventless == Fires(nm_sel)
        nm_taken == [nm_raised EXCEPT !.intq = QueueTail(@), !.event = nm_raised.intq.s1]
        nm_evsel == SelectTransitions(nm_taken.event, nm_taken)
        nm_in == IF nm_eventless THEN nm_raised
                 ELSE [nm_taken EXCEPT !.intq = QueueCat(@, nm_evsel.raise),
                                       !.cut = @ \/ nm_evsel.cut]
        nm_fsel == IF nm_eventless THEN nm_sel ELSE nm_evsel
    IN  IF ~nm_eventless /\ nm_raised.intq.len = 0 THEN [m |-> nm_raised, told |-> NoTold]
        ELSE IF Fires(nm_fsel) THEN Microstep(nm_fsel, nm_in)
        ELSE [m |-> nm_in, told |-> NoTold]

\* AppendixD.tla's MacrostepDone.
\* @type: $fmachine => Bool;
MacrostepDone(m) ==
    LET md_sel == SelectEventlessTransitions(m)
    IN  ~Fires(md_sel) /\ m.intq.len + Len(md_sel.raise) = 0

\* AppendixD.tla's Settled.
\* @type: Bool;
Settled == phase = "loop" /\ MacrostepDone(Machine) /\ invoking = {} /\ externalQueue.len = 0

\* AppendixD.tla's TurnOpened.
\* @type: Set($data);
TurnOpened == IF Settled THEN DocSample(FALSE, datamodel) ELSE {datamodel}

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
    /\ invoking' = r.m.inv
    /\ services' = services
    /\ awaited' = NotCancelled(awaited, r.told.exited)

\* AppendixD.tla's Init.
\* @type: Bool;
Init ==
    /\ active = Unstarted.conf
    /\ recorded = Unstarted.hist
    /\ datamodel \in DocSample(TRUE, Unstarted.data)
    /\ internalQueue = Unstarted.intq
    /\ externalQueue = Unstarted.extq
    /\ delayed = Unstarted.delayed
    /\ currentEvent = Unstarted.event
    /\ phase = Unstarted.phase
    /\ told = NoTold
    /\ arrived = 0
    /\ outcome = None
    /\ invoking = Unstarted.inv
    /\ services \in DocServicesStart
    /\ awaited = <<>>

\* The stage st_nd1 of StartFrom.
\* @type: ($fmachine, Bool) => $fmachine;
StartFrom_nd1(st_b, st_fp0) ==
    LET st_nd1a == [st_b EXCEPT !.conf.s_s0 = TRUE]
        st_nd1b == RunBlock("onentry s0", st_nd1a)
    IN  IF st_fp0 THEN st_nd1b ELSE st_b

\* The stage st_nd2 of StartFrom.
\* @type: (Bool, $fmachine) => $fmachine;
StartFrom_nd2(st_fp3, st_nd1) ==
    LET st_nd2a == [st_nd1 EXCEPT !.conf.s_s01 = TRUE]
    IN  IF st_fp3 THEN st_nd2a ELSE st_nd1

\* The stage st_nd4 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd4(st_nd2) ==
    LET st_nd4a == [st_nd2 EXCEPT !.conf.s_s012 = TRUE]
        st_nd4b == RunBlock("onentry s012", st_nd4a)
    IN  st_nd4b

\* The stage st_nr8 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr8(st_b) ==
    LET st_nr8a == [st_b EXCEPT !.conf.s_s012 = TRUE]
        st_nr8b == RunBlock("onentry s012", st_nr8a)
    IN  st_nr8b

\* The stage st_nr10 of StartFrom.
\* @type: (Bool, $fmachine) => $fmachine;
StartFrom_nr10(st_fp3, st_nr8) ==
    LET st_nr10a == [st_nr8 EXCEPT !.conf.s_s01 = TRUE]
    IN  IF st_fp3 THEN st_nr10a ELSE st_nr8

\* The stage st_nr11 of StartFrom.
\* @type: (Bool, $fmachine) => $fmachine;
StartFrom_nr11(st_fp0, st_nr10) ==
    LET st_nr11a == [st_nr10 EXCEPT !.conf.s_s0 = TRUE]
        st_nr11b == RunBlock("onentry s0", st_nr11a)
    IN  IF st_fp0 THEN st_nr11b ELSE st_nr10

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_fp0 == ((EnterAncestors /\ EntryUpToActive /\ ~st_b.conf.s_s0) \/ (EnterAncestors /\ ~EntryUpToActive))
        st_fp3 == ((EnterAncestors /\ EntryUpToActive /\ ~st_b.conf.s_s01) \/ (EnterAncestors /\ ~EntryUpToActive))
        st_nd1 == StartFrom_nd1(st_b, st_fp0)
        st_nd2 == StartFrom_nd2(st_fp3, st_nd1)
        st_nd4 == StartFrom_nd4(st_nd2)
        st_nr8 == StartFrom_nr8(st_b)
        st_nr10 == StartFrom_nr10(st_fp3, st_nr8)
        st_nr11 == StartFrom_nr11(st_fp0, st_nr10)
        st_entered == IF EntryOrder THEN st_nd4 ELSE st_nr11
        \* @type: Seq(Str);
        st_entrySeq == IF EntryOrder THEN (IF st_fp0 THEN <<"s0">> ELSE <<>>) \o (IF st_fp3 THEN <<"s01">> ELSE <<>>) \o <<"s012">> ELSE <<"s012">> \o (IF st_fp3 THEN <<"s01">> ELSE <<>>) \o (IF st_fp0 THEN <<"s0">> ELSE <<>>)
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
    /\ internalQueue.len + Len(EventlessSelection.raise) # 0
\* @type: $fresult;
InternalResult == NextInMacrostep(Machine)

\* @type: Bool;
CanExternal ==
    /\ phase = "loop"
    /\ externalQueue.len # 0
    /\ RunToCompletion => (MacrostepDone(Machine) /\ invoking = {})
\* @type: $fresult;
ExternalResult == TakeEvent([Machine EXCEPT !.extq = QueueTail(@), !.event = externalQueue.s1])

\* @type: Bool;
CanStop == phase = "exit"

\* The stage sp_xr1 of StopResult.
\* @type: $fmachine;
StopResult_xr1 ==
    IF active.s_fail THEN [Machine EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xr2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr2(sp_xr1) ==
    IF active.s_pass THEN [sp_xr1 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr1

\* The stage sp_xr3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr3(sp_xr2) ==
    IF active.s_s2 THEN [sp_xr2 EXCEPT !.conf.s_s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2

\* The stage sp_xr4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr4(sp_xr3) ==
    IF active.s_s1 THEN [sp_xr3 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr3

\* The stage sp_xr5 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr5(sp_xr4) ==
    IF active.s_s022 THEN [sp_xr4 EXCEPT !.conf.s_s022 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr4

\* The stage sp_xr6 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr6(sp_xr5) ==
    IF active.s_s021 THEN [sp_xr5 EXCEPT !.conf.s_s021 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr5

\* The stage sp_xr7 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr7(sp_xr6) ==
    IF active.s_s02 THEN [sp_xr6 EXCEPT !.conf.s_s02 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr6

\* The stage sp_xr8 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr8(sp_xr7) ==
    IF active.s_s012 THEN [sp_xr7 EXCEPT !.conf.s_s012 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr7

\* The stage sp_xr9 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr9(sp_xr8) ==
    IF active.s_s011 THEN [sp_xr8 EXCEPT !.conf.s_s011 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr8

\* The stage sp_xr10 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr10(sp_xr9) ==
    IF active.s_s01 THEN [sp_xr9 EXCEPT !.conf.s_s01 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr9

\* The stage sp_xr11 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr11(sp_xr10) ==
    IF active.s_s0 THEN [sp_xr10 EXCEPT !.conf.s_s0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr10

\* The stage sp_xo1 of StopResult.
\* @type: $fmachine;
StopResult_xo1 ==
    IF active.s_s0 THEN [Machine EXCEPT !.conf.s_s0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xo2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo2(sp_xo1) ==
    IF active.s_s01 THEN [sp_xo1 EXCEPT !.conf.s_s01 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1

\* The stage sp_xo3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo3(sp_xo2) ==
    IF active.s_s011 THEN [sp_xo2 EXCEPT !.conf.s_s011 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2

\* The stage sp_xo4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo4(sp_xo3) ==
    IF active.s_s012 THEN [sp_xo3 EXCEPT !.conf.s_s012 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo3

\* The stage sp_xo5 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo5(sp_xo4) ==
    IF active.s_s02 THEN [sp_xo4 EXCEPT !.conf.s_s02 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo4

\* The stage sp_xo6 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo6(sp_xo5) ==
    IF active.s_s021 THEN [sp_xo5 EXCEPT !.conf.s_s021 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo5

\* The stage sp_xo7 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo7(sp_xo6) ==
    IF active.s_s022 THEN [sp_xo6 EXCEPT !.conf.s_s022 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo6

\* The stage sp_xo8 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo8(sp_xo7) ==
    IF active.s_s1 THEN [sp_xo7 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo7

\* The stage sp_xo9 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo9(sp_xo8) ==
    IF active.s_s2 THEN [sp_xo8 EXCEPT !.conf.s_s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo8

\* The stage sp_xo10 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo10(sp_xo9) ==
    IF active.s_pass THEN [sp_xo9 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo9

\* The stage sp_xo11 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo11(sp_xo10) ==
    IF active.s_fail THEN [sp_xo10 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo10

\* AppendixD.tla's StopResult.
\* @type: $fresult;
StopResult ==
    LET sp_xr1 == StopResult_xr1
        sp_xr2 == StopResult_xr2(sp_xr1)
        sp_xr3 == StopResult_xr3(sp_xr2)
        sp_xr4 == StopResult_xr4(sp_xr3)
        sp_xr5 == StopResult_xr5(sp_xr4)
        sp_xr6 == StopResult_xr6(sp_xr5)
        sp_xr7 == StopResult_xr7(sp_xr6)
        sp_xr8 == StopResult_xr8(sp_xr7)
        sp_xr9 == StopResult_xr9(sp_xr8)
        sp_xr10 == StopResult_xr10(sp_xr9)
        sp_xr11 == StopResult_xr11(sp_xr10)
        sp_xo1 == StopResult_xo1
        sp_xo2 == StopResult_xo2(sp_xo1)
        sp_xo3 == StopResult_xo3(sp_xo2)
        sp_xo4 == StopResult_xo4(sp_xo3)
        sp_xo5 == StopResult_xo5(sp_xo4)
        sp_xo6 == StopResult_xo6(sp_xo5)
        sp_xo7 == StopResult_xo7(sp_xo6)
        sp_xo8 == StopResult_xo8(sp_xo7)
        sp_xo9 == StopResult_xo9(sp_xo8)
        sp_xo10 == StopResult_xo10(sp_xo9)
        sp_xo11 == StopResult_xo11(sp_xo10)
        sp_stopped == IF ExitOrder THEN sp_xr11 ELSE sp_xo11
        \* @type: Seq(Str);
        sp_seq == IF ExitOrder THEN (IF active.s_fail THEN <<"fail">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_s2 THEN <<"s2">> ELSE <<>>) \o (IF active.s_s1 THEN <<"s1">> ELSE <<>>) \o (IF active.s_s022 THEN <<"s022">> ELSE <<>>) \o (IF active.s_s021 THEN <<"s021">> ELSE <<>>) \o (IF active.s_s02 THEN <<"s02">> ELSE <<>>) \o (IF active.s_s012 THEN <<"s012">> ELSE <<>>) \o (IF active.s_s011 THEN <<"s011">> ELSE <<>>) \o (IF active.s_s01 THEN <<"s01">> ELSE <<>>) \o (IF active.s_s0 THEN <<"s0">> ELSE <<>>) ELSE (IF active.s_s0 THEN <<"s0">> ELSE <<>>) \o (IF active.s_s01 THEN <<"s01">> ELSE <<>>) \o (IF active.s_s011 THEN <<"s011">> ELSE <<>>) \o (IF active.s_s012 THEN <<"s012">> ELSE <<>>) \o (IF active.s_s02 THEN <<"s02">> ELSE <<>>) \o (IF active.s_s021 THEN <<"s021">> ELSE <<>>) \o (IF active.s_s022 THEN <<"s022">> ELSE <<>>) \o (IF active.s_s1 THEN <<"s1">> ELSE <<>>) \o (IF active.s_s2 THEN <<"s2">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_fail THEN <<"fail">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = Inactive, !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == IF active.s_pass THEN "pass" ELSE IF active.s_fail THEN "fail" ELSE None

\* AppendixD.tla's CanInvoke.
\* @type: Bool;
CanInvoke == phase = "loop" /\ invoking # {} /\ MacrostepDone(Machine)

\* AppendixD.tla's InvokeAnswers.
\* @type: Set($fanswer);
InvokeAnswers ==
    {NoAnswer(services)}

\* A computation of the calls is Beyond.
\* @type: Bool;
InvokeCut == \E a \in InvokeAnswers : a.cut

\* AppendixD.tla's Handed.
\* @type: $event => Bool;
Handed(e) ==
    VariantTag(e) \in DOMAIN DocTakers => DocTakers[VariantTag(e)] \cap configuration # {}

\* AppendixD.tla's CutHere.
\* @type: Bool;
CutHere ==
    \/ CanStart /\ StartResult.m.cut
    \/ phase = "loop" /\ EventlessSelection.cut
    \/ CanEventless /\ EventlessResult.m.cut
    \/ CanInternal /\ InternalResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut
    \/ CanStop /\ StopResult.m.cut
    \/ CanInvoke /\ InvokeCut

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
    \/ CanInvoke /\ InvokeCut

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

\* AppendixD.tla's Call: the queues are records of slots.
\* @type: Bool;
Call ==
    /\ CanInvoke
    /\ ~CutInLoop
    /\ \E a \in InvokeAnswers :
           /\ internalQueue' = QueueCat(internalQueue, a.intq)
           /\ externalQueue' = QueueCat(externalQueue, a.extq)
           /\ awaited' = awaited \o a.wait
           /\ services' = a.services
    /\ invoking' = {}
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, datamodel, delayed, currentEvent, phase, arrived,
                   outcome>>

\* AppendixD.tla's DueReady, of a place i the delayed sends hold: the
\* machine is running, settled where ArriveSettled holds, and, for a send to
\* the internal queue, between macrosteps, once the calls the macrostep left
\* to make are made.
\* @type: Int => Bool;
DueReady(i) ==
    /\ phase = "loop"
    /\ i <= delayed.len
    /\ ArriveSettled => Settled
    /\ DelayedAt(delayed, i).internal => (MacrostepDone(Machine) /\ invoking = {})

\* AppendixD.tla's Due, of a place i the delayed sends hold: its event onto
\* the internal queue where the send was made to it, onto the external queue
\* where it was made to the session itself, and one made out of the session
\* told as the output it is.
\* @type: Int => Bool;
Due(i) ==
    LET du_send == DelayedAt(delayed, i)
    IN  /\ DueReady(i)
        /\ internalQueue' = IF du_send.internal THEN QueueCat(internalQueue, <<du_send.event>>)
                            ELSE internalQueue
        /\ externalQueue' = IF du_send.internal \/ du_send.out # <<>> THEN externalQueue
                            ELSE QueueCat(externalQueue, <<du_send.event>>)
        /\ delayed' = DelayedRemove(delayed, i)
        /\ datamodel' \in IF du_send.out = <<>> THEN TurnOpened ELSE {datamodel}
        /\ told' = [NoTold EXCEPT !.called = du_send.out]
        /\ UNCHANGED <<active, recorded, currentEvent, phase, arrived, outcome, invoking,
                       services, awaited>>

\* AppendixD.tla's Arrive.
\* @type: $event => Bool;
Arrive(e) ==
    /\ phase = "loop"
    /\ Handed(e)
    /\ IF ArriveSettled THEN Settled ELSE arrived < MaxOutside
    /\ externalQueue' = QueueCat(externalQueue, <<e>>)
    /\ arrived' = IF ArriveSettled THEN arrived ELSE arrived + 1
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, internalQueue, delayed,
                   currentEvent, phase, outcome, invoking, services, awaited>>

\* AppendixD.tla's CompleteReady.
\* @type: Bool;
CompleteReady == phase = "loop" /\ (ArriveSettled => Settled)

\* AppendixD.tla's Complete, of a place i the completions held hold.
\* @type: Int => Bool;
Complete(i) ==
    /\ CallsComplete
    /\ CompleteReady
    /\ i <= Len(awaited)
    /\ externalQueue' = QueueCat(externalQueue, awaited[i].events)
    /\ awaited' = SubSeq(awaited, 1, i - 1) \o SubSeq(awaited, i + 1, Len(awaited))
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, internalQueue, delayed,
                   currentEvent, phase, arrived, outcome, invoking, services>>

\* AppendixD.tla's CanComplete.
\* @type: Bool;
CanComplete == CallsComplete /\ CompleteReady /\ awaited # <<>>

\* AppendixD.tla's Completes.
\* @type: Bool;
Completes == \E i \in 1..WaitingCalls : Complete(i)

\* The machine's own steps, which LiveSpec's fairness is of.
\* @type: Bool;
Step == Start \/ Macrostep \/ External \/ Stop

\* One disjunct a named action, Step's written out beside the environment's,
\* so each action is an obligation of its own: of an inductive invariant,
\* that the action keeps it (docs/adr/0156, D4).
\* @type: Bool;
Next ==
    \/ Start
    \/ Macrostep
    \/ External
    \/ Stop
    \/ Call
    \/ \E i \in 1..DelayedCapacity : Due(i)
    \/ \E e \in Outside : Arrive(e)
    \/ \E i \in 1..WaitingCalls : Complete(i)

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
LiveSpec ==
    /\ Spec
    /\ []<>(~StepEnabled) \/ []<><<Step>>_vars
    /\ []<>(~CanInvoke) \/ []<><<Call>>_vars
    /\ []<>(~CanComplete) \/ []<><<Completes>>_vars

\* AppendixD.tla's CallsKeepPreconditions.
\* @type: Bool;
CallsKeepPreconditions == CanInvoke => \A a \in InvokeAnswers : a.kept

\* AppendixD.tla's Unstarted holds no state, and its StopResult leaves none.
\* @type: Bool;
InactiveBeforeAndAfter == phase \in {"start", "end"} => active = Inactive

\* AppendixD.tla's LegalConfiguration, of the configuration active holds.
\* @type: Bool;
OneChildOfScxml ==
    (active.s_s0 \/ active.s_s01 \/ active.s_s011 \/ active.s_s012 \/ active.s_s02 \/ active.s_s021 \/ active.s_s022 \/ active.s_s1 \/ active.s_s2 \/ active.s_pass \/ active.s_fail) => (IF active.s_s0 THEN 1 ELSE 0) + (IF active.s_s1 THEN 1 ELSE 0) + (IF active.s_s2 THEN 1 ELSE 0) + (IF active.s_pass THEN 1 ELSE 0) + (IF active.s_fail THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound ==
    /\ active.s_s0 => (IF active.s_s01 THEN 1 ELSE 0) + (IF active.s_s02 THEN 1 ELSE 0) = 1
    /\ active.s_s01 => (IF active.s_s011 THEN 1 ELSE 0) + (IF active.s_s012 THEN 1 ELSE 0) = 1
    /\ active.s_s02 => (IF active.s_s021 THEN 1 ELSE 0) + (IF active.s_s022 THEN 1 ELSE 0) = 1
\* @type: Bool;
EveryChildOfParallel == TRUE
\* @type: Bool;
AncestorsClosed ==
    /\ active.s_s01 => active.s_s0
    /\ active.s_s011 => active.s_s01
    /\ active.s_s012 => active.s_s01
    /\ active.s_s02 => active.s_s0
    /\ active.s_s021 => active.s_s02
    /\ active.s_s022 => active.s_s02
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

\* AppendixD.tla's EnterOnlyInactive.
\* @type: Bool;
EnterOnlyInactive ==
    [][\A i \in DOMAIN told'.entered :
           told'.entered[i] \in configuration =>
               \E j \in DOMAIN told'.exited : told'.exited[j] = told'.entered[i]]_vars

\* The type invariant of the flat module (docs/adr/0156, D4): each variable
\* holds a value of its type, as the tables give the values of each, and
\* each bounded structure holds no more than its bound.
\* @type: Set($fconf);
FlatConfigurations == [s_s0: BOOLEAN, s_s01: BOOLEAN, s_s011: BOOLEAN,
                       s_s012: BOOLEAN, s_s02: BOOLEAN, s_s021: BOOLEAN,
                       s_s022: BOOLEAN, s_s1: BOOLEAN, s_s2: BOOLEAN,
                       s_pass: BOOLEAN, s_fail: BOOLEAN]

\* @type: Set($fhist);
FlatHistoryValues == [s_s0HistShallow: FlatConfigurations,
                      s_s0HistDeep: FlatConfigurations]

\* A send pending: an event of the document, the id it was made under or
\* none, its mark, and the output it tells when due, a call of the
\* document's, or none.
\* @type: $pending => Bool;
PendingTyped(p) ==
    /\ DocEventOK(p.event)
    /\ VariantTag(p.id) \in {"Absent", "Present"}
    /\ p.mark \in Nat
    /\ \A k \in DOMAIN p.out : DocCallOK(p.out[k])

\* A queue of events: the count it holds, whether it was ever given more
\* than its capacity, and an event of the document in each slot.
\* @type: $fqueue => Bool;
QueueTyped(q) ==
    /\ q.len \in Nat
    /\ q.over \in BOOLEAN
    /\ DocEventOK(q.s1)

\* The completions held of the calls that wait: each of a state of the
\* document, its events the document's.
\* @type: Seq($fawaited) => Bool;
AwaitedTyped(aw) ==
    \A i \in DOMAIN aw :
        /\ aw[i].state \in FlatStates
        /\ \A k \in DOMAIN aw[i].events : DocEventOK(aw[i].events[k])

\* The delayed sends, held as a queue holds its events.
\* @type: $fdelayed => Bool;
DelayedTyped(q) ==
    /\ q.len \in Nat
    /\ q.over \in BOOLEAN
    /\ PendingTyped(q.s1)

\* Each variable holds a value of its type: a part a variable, and one a
\* sequence of what a step tells, each a candidate invariant Houdini may
\* drop alone (docs/adr/0156, D9).
\* @type: Bool;
TypedActive == active \in FlatConfigurations

\* @type: Bool;
TypedRecorded == recorded \in FlatHistoryValues

\* @type: Bool;
TypedData == DocDataOK(datamodel)

\* @type: Bool;
TypedInternalQueue == QueueTyped(internalQueue)

\* @type: Bool;
TypedExternalQueue == QueueTyped(externalQueue)

\* @type: Bool;
TypedDelayed == DelayedTyped(delayed)

\* @type: Bool;
TypedCurrentEvent == DocEventOK(currentEvent)

\* @type: Bool;
TypedPhase == phase \in {"start", "loop", "exit", "end"}

\* @type: Bool;
TypedExited == \A i \in DOMAIN told.exited : told.exited[i] \in FlatStates

\* @type: Bool;
TypedFired == \A i \in DOMAIN told.fired : told.fired[i] \in 1..Len(DocTransitions)

\* @type: Bool;
TypedEntered == \A i \in DOMAIN told.entered : told.entered[i] \in FlatStates

\* @type: Bool;
TypedCalled == \A i \in DOMAIN told.called : DocCallOK(told.called[i])

\* @type: Bool;
TypedArrived == arrived \in 0..MaxOutside

\* @type: Bool;
TypedOutcome == outcome \in {None, "pass", "fail"}

\* @type: Bool;
TypedInvoking == invoking \subseteq DocInvokers

\* @type: Bool;
TypedServices == services \in DocServices

\* @type: Bool;
TypedAwaited == AwaitedTyped(awaited)

\* Every variable holds a value of its type.
\* @type: Bool;
VariablesTyped ==
    /\ TypedActive
    /\ TypedRecorded
    /\ TypedData
    /\ TypedInternalQueue
    /\ TypedExternalQueue
    /\ TypedDelayed
    /\ TypedCurrentEvent
    /\ TypedPhase
    /\ TypedExited
    /\ TypedFired
    /\ TypedEntered
    /\ TypedCalled
    /\ TypedArrived
    /\ TypedOutcome
    /\ TypedInvoking
    /\ TypedServices
    /\ TypedAwaited

\* No queue of events holds more than its capacity.
\* @type: Bool;
QueueBound == internalQueue.len <= QueueCapacity /\ externalQueue.len <= QueueCapacity

\* The delayed sends are no more than their capacity.
\* @type: Bool;
DelayedBound == delayed.len <= DelayedCapacity

\* The type invariant: every variable typed, and every bound held.
\* @type: Bool;
TypeOK == VariablesTyped /\ QueueBound /\ DelayedBound

\* The test's verdict: the session never ends in fail, and it ends in pass.
NeverFails == outcome # "fail"
Passes == <>(outcome = "pass")
====
