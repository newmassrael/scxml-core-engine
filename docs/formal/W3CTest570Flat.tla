---- MODULE W3CTest570Flat ----
\* The document resources/570/test570.scxml as the tables of AppendixD.tla and Appendix D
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
\* module W3CTest570 instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS DocumentTables, Effects, W3CTest570Assumptions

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
  @typeAlias: services = Str -> Int;
*)
DocTypes == TRUE

\* Whether every lane writes the document's variables in the saved form
\* after each step, which a run trace of it says (docs/adr/0156, D17).
\* @type: Bool;
DocDataSaved == FALSE

(*
  @typeAlias: fconf = {s_p0: Bool, s_p0s1: Bool, s_p0s11: Bool,
                       s_p0s1final: Bool, s_p0s2: Bool, s_p0s21: Bool,
                       s_p0s2final: Bool, s_s1: Bool, s_pass: Bool,
                       s_fail: Bool};
  @typeAlias: fhist = Str -> $fconf;
  @typeAlias: fqueue = {len: Int, over: Bool, s1: $event, s2: $event,
                        s3: $event};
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
FlatStates == {"p0", "p0s1", "p0s11", "p0s1final", "p0s2", "p0s21", "p0s2final", "s1", "pass", "fail"}

\* @type: Set(Str);
FlatHistories == {}

\* The configuration no state of which is active.
\* @type: $fconf;
Inactive == [s_p0 |-> FALSE, s_p0s1 |-> FALSE, s_p0s11 |-> FALSE,
             s_p0s1final |-> FALSE, s_p0s2 |-> FALSE, s_p0s21 |-> FALSE,
             s_p0s2final |-> FALSE, s_s1 |-> FALSE, s_pass |-> FALSE,
             s_fail |-> FALSE]

\* The history values of no history that has recorded.
\* @type: $fhist;
UnrecordedHistories == [h \in FlatHistories |-> Inactive]

\* The set of the states the configuration c holds.
\* @type: $fconf => Set(Str);
ConfSet(c) ==
    (IF c.s_p0 THEN {"p0"} ELSE {})
    \cup (IF c.s_p0s1 THEN {"p0s1"} ELSE {})
    \cup (IF c.s_p0s11 THEN {"p0s11"} ELSE {})
    \cup (IF c.s_p0s1final THEN {"p0s1final"} ELSE {})
    \cup (IF c.s_p0s2 THEN {"p0s2"} ELSE {})
    \cup (IF c.s_p0s21 THEN {"p0s21"} ELSE {})
    \cup (IF c.s_p0s2final THEN {"p0s2final"} ELSE {})
    \cup (IF c.s_s1 THEN {"s1"} ELSE {})
    \cup (IF c.s_pass THEN {"pass"} ELSE {})
    \cup (IF c.s_fail THEN {"fail"} ELSE {})

\* The configuration that holds the states of the set states, as
\* the document's conditions and blocks read it.
\* @type: Set(Str) => $fconf;
ConfRecord(states) == [s_p0 |-> "p0" \in states, s_p0s1 |-> "p0s1" \in states,
                       s_p0s11 |-> "p0s11" \in states,
                       s_p0s1final |-> "p0s1final" \in states,
                       s_p0s2 |-> "p0s2" \in states,
                       s_p0s21 |-> "p0s21" \in states,
                       s_p0s2final |-> "p0s2final" \in states,
                       s_s1 |-> "s1" \in states, s_pass |-> "pass" \in states,
                       s_fail |-> "fail" \in states]

\* The history values h as the function of each history to the set
\* it holds.
\* @type: $fhist => (Str -> Set(Str));
HistSets(h) == [x \in FlatHistories |-> {}]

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

\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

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
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, $fconf, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "states.p0.transitions[0]" -> Effect([data EXCEPT !.Var1 = 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry p0" -> Effect(data, <<Variant("Ev_e1", UNIT), Variant("Ev_e2", UNIT)>>, <<>>, <<Variant("Delay", [event |-> Variant("Ev_timeout", UNIT), id |-> Absent, delay |-> <<50, 115>>])>>, <<>>)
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
     s1 |-> DocNoEvent,
     s2 |-> DocNoEvent,
     s3 |-> DocNoEvent]

\* The events of q, then those of s (AppendixD.tla's \o), with over where
\* they are more than the capacity.
\* @type: ($fqueue, Seq($event)) => $fqueue;
QueueCat(q, s) ==
    [len |-> q.len + Len(s),
     over |-> q.over \/ q.len + Len(s) > QueueCapacity,
     s1 |-> IF 1 <= q.len THEN q.s1 ELSE IF 1 - q.len <= Len(s) THEN s[1 - q.len] ELSE DocNoEvent,
     s2 |-> IF 2 <= q.len THEN q.s2 ELSE IF 2 - q.len <= Len(s) THEN s[2 - q.len] ELSE DocNoEvent,
     s3 |-> IF 3 <= q.len THEN q.s3 ELSE IF 3 - q.len <= Len(s) THEN s[3 - q.len] ELSE DocNoEvent]

\* The events of q but its first (AppendixD.tla's Tail).
\* @type: $fqueue => $fqueue;
QueueTail(q) ==
    [len |-> q.len - 1,
     over |-> q.over,
     s1 |-> q.s2,
     s2 |-> q.s3,
     s3 |-> DocNoEvent]

\* The events q holds, as the sequence AppendixD.tla holds.
\* @type: $fqueue => Seq($event);
QueueSeq(q) == SubSeq(<<q.s1, q.s2,
                        q.s3>>, 1, IF q.len > QueueCapacity THEN QueueCapacity ELSE q.len)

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
    CASE s = "p0" -> <<1, 2, 3>>
      [] s = "p0s11" -> <<4>>
      [] s = "p0s21" -> <<5>>
      [] s = "s1" -> <<6, 7>>
      [] OTHER -> <<>>

\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).
\* @type: Set(<<Str, Str>>);
DescendantPairs == {<<"p0s1", "p0">>,
                    <<"p0s11", "p0">>,
                    <<"p0s11", "p0s1">>,
                    <<"p0s1final", "p0">>,
                    <<"p0s1final", "p0s1">>,
                    <<"p0s2", "p0">>,
                    <<"p0s21", "p0">>,
                    <<"p0s21", "p0s2">>,
                    <<"p0s2final", "p0">>,
                    <<"p0s2final", "p0s2">>}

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
    [pick |-> <<0, 0, 0, 0, 0, 0, 0>>, raise |-> <<>>, cut |-> FALSE]

\* AppendixD.tla's SelectTransitions.
\* @type: ($event, $fmachine) => $fselection;
SelectTransitions(e, m) ==
    LET ev_c6 == DocGuard("Var1 == 1", m.data, m.event, m.conf)
        ev_f1 == IF m.conf.s_p0s11 THEN (IF (VariantTag(e) \in {"Ev_e1"}) THEN 4 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s1"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s2"}) THEN 2 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 3 ELSE 0)))) ELSE 0
        ev_f2 == IF m.conf.s_p0s1final THEN (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s1"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s2"}) THEN 2 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 3 ELSE 0))) ELSE 0
        ev_f3 == IF m.conf.s_p0s21 THEN (IF (VariantTag(e) \in {"Ev_e2"}) THEN 5 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s1"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s2"}) THEN 2 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 3 ELSE 0)))) ELSE 0
        ev_f4 == IF m.conf.s_p0s2final THEN (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s1"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2ep0s2"}) THEN 2 ELSE (IF (VariantTag(e) \in {"Ev_timeout"}) THEN 3 ELSE 0))) ELSE 0
        ev_f5 == IF m.conf.s_s1 THEN (IF ((VariantTag(e) \in {"Ev_done_2estate_2ep0"}) /\ ev_c6.holds) THEN 6 ELSE (IF (VariantTag(e) \in {"Ev_done_2estate_2efail", "Ev_done_2estate_2ep0", "Ev_done_2estate_2ep0s1", "Ev_done_2estate_2ep0s11", "Ev_done_2estate_2ep0s1final", "Ev_done_2estate_2ep0s2", "Ev_done_2estate_2ep0s21", "Ev_done_2estate_2ep0s2final", "Ev_done_2estate_2epass", "Ev_done_2estate_2es1", "Ev_e1", "Ev_e2", "Ev_timeout"}) THEN 7 ELSE 0)) ELSE 0
        ev_d1_r == ((ev_f1 = 2) \/ (ev_f1 = 3))
        ev_d2_r == ((ev_f2 = 2) \/ (ev_f2 = 3))
        ev_d3_r == ((ev_f3 = 2) \/ (ev_f3 = 3))
        ev_d4_r == ((ev_f4 = 2) \/ (ev_f4 = 3))
        ev_d5_r == ((ev_f5 = 6) \/ (ev_f5 = 7))
        ev_k1_1 == ((ev_f1 = 4) \/ (ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3))
        ev_b1 == (m.conf.s_p0s11 \/ m.conf.s_p0s1final)
        ev_br == (m.conf.s_p0 \/ m.conf.s_p0s1 \/ m.conf.s_p0s11 \/ m.conf.s_p0s1final \/ m.conf.s_p0s2 \/ m.conf.s_p0s21 \/ m.conf.s_p0s2final \/ m.conf.s_s1 \/ m.conf.s_pass \/ m.conf.s_fail)
        ev_x2_1 == ((ev_d2_r /\ (ev_f1 = 4) /\ ev_b1) \/ (ev_d2_r /\ ev_d1_r /\ ev_br))
        ev_k2_2 == (((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3)) /\ ~(((ev_f1 = 1) /\ (ev_f2 = 1)) \/ ((ev_f1 = 2) /\ (ev_f2 = 2)) \/ ((ev_f1 = 3) /\ (ev_f2 = 3))) /\ ~(RemoveConflicts /\ ev_k1_1 /\ ev_x2_1 /\ ((((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3))) \/ (((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3)) /\ (ev_f1 = 4)))))
        ev_k2_1 == (ev_k1_1 /\ ~(RemoveConflicts /\ ev_k2_2 /\ ev_x2_1))
        ev_b4 == (m.conf.s_p0s21 \/ m.conf.s_p0s2final)
        ev_x3_1 == (((ev_f3 = 5) /\ ev_d1_r /\ ev_b4) \/ (ev_d3_r /\ (ev_f1 = 4) /\ ev_b1) \/ (ev_d3_r /\ ev_d1_r /\ ev_br))
        ev_x3_2 == (((ev_f3 = 5) /\ ev_d2_r /\ ev_b4) \/ (ev_d3_r /\ ev_d2_r /\ ev_br))
        ev_k3_3 == (((ev_f3 = 5) \/ (ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3)) /\ ~(((ev_f1 = 1) /\ (ev_f3 = 1)) \/ ((ev_f1 = 2) /\ (ev_f3 = 2)) \/ ((ev_f1 = 3) /\ (ev_f3 = 3))) /\ ~(((ev_f2 = 1) /\ (ev_f3 = 1)) \/ ((ev_f2 = 2) /\ (ev_f3 = 2)) \/ ((ev_f2 = 3) /\ (ev_f3 = 3))) /\ ~(RemoveConflicts /\ ((ev_k2_1 /\ ev_x3_1 /\ ((((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3))) \/ (((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3)) /\ (ev_f1 = 4)) \/ ((ev_f3 = 5) /\ (ev_f1 = 4)))) \/ (ev_k2_2 /\ ev_x3_2 /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3)) /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3))))))
        ev_k3_1 == (ev_k2_1 /\ ~(RemoveConflicts /\ ev_k3_3 /\ ev_x3_1))
        ev_k3_2 == (ev_k2_2 /\ ~(RemoveConflicts /\ ev_k3_3 /\ ev_x3_2))
        ev_x4_1 == ((ev_d4_r /\ (ev_f1 = 4) /\ ev_b1) \/ (ev_d4_r /\ ev_d1_r /\ ev_br))
        ev_x4_2 == (ev_d4_r /\ ev_d2_r /\ ev_br)
        ev_x4_3 == ((ev_d4_r /\ (ev_f3 = 5) /\ ev_b4) \/ (ev_d4_r /\ ev_d3_r /\ ev_br))
        ev_k4_4 == (((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ ~(((ev_f1 = 1) /\ (ev_f4 = 1)) \/ ((ev_f1 = 2) /\ (ev_f4 = 2)) \/ ((ev_f1 = 3) /\ (ev_f4 = 3))) /\ ~(((ev_f2 = 1) /\ (ev_f4 = 1)) \/ ((ev_f2 = 2) /\ (ev_f4 = 2)) \/ ((ev_f2 = 3) /\ (ev_f4 = 3))) /\ ~(((ev_f3 = 1) /\ (ev_f4 = 1)) \/ ((ev_f3 = 2) /\ (ev_f4 = 2)) \/ ((ev_f3 = 3) /\ (ev_f4 = 3))) /\ ~(RemoveConflicts /\ ((ev_k3_1 /\ ev_x4_1 /\ ((((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3))) \/ (((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ (ev_f1 = 4)))) \/ (ev_k3_2 /\ ev_x4_2 /\ ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3))) \/ (ev_k3_3 /\ ev_x4_3 /\ ((((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3))) \/ (((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3)) /\ (ev_f3 = 5)))))))
        ev_k4_1 == (ev_k3_1 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_1))
        ev_k4_2 == (ev_k3_2 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_2))
        ev_k4_3 == (ev_k3_3 /\ ~(RemoveConflicts /\ ev_k4_4 /\ ev_x4_3))
        ev_x5_1 == ((ev_d5_r /\ (ev_f1 = 4) /\ ev_b1) \/ (ev_d5_r /\ ev_d1_r /\ ev_br))
        ev_x5_2 == (ev_d5_r /\ ev_d2_r /\ ev_br)
        ev_x5_3 == ((ev_d5_r /\ (ev_f3 = 5) /\ ev_b4) \/ (ev_d5_r /\ ev_d3_r /\ ev_br))
        ev_x5_4 == (ev_d5_r /\ ev_d4_r /\ ev_br)
        ev_k5_5 == (((ev_f5 = 6) \/ (ev_f5 = 7)) /\ ~(RemoveConflicts /\ ((ev_k4_1 /\ ev_x5_1 /\ ((((ev_f5 = 6) \/ (ev_f5 = 7)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3))) \/ (((ev_f5 = 6) \/ (ev_f5 = 7)) /\ (ev_f1 = 4)))) \/ (ev_k4_2 /\ ev_x5_2 /\ ((ev_f5 = 6) \/ (ev_f5 = 7)) /\ ((ev_f2 = 1) \/ (ev_f2 = 2) \/ (ev_f2 = 3))) \/ (ev_k4_3 /\ ev_x5_3 /\ ((((ev_f5 = 6) \/ (ev_f5 = 7)) /\ ((ev_f3 = 1) \/ (ev_f3 = 2) \/ (ev_f3 = 3))) \/ (((ev_f5 = 6) \/ (ev_f5 = 7)) /\ (ev_f3 = 5)))) \/ (ev_k4_4 /\ ev_x5_4 /\ ((ev_f5 = 6) \/ (ev_f5 = 7)) /\ ((ev_f4 = 1) \/ (ev_f4 = 2) \/ (ev_f4 = 3))))))
        ev_k5_1 == (ev_k4_1 /\ ~(RemoveConflicts /\ ev_k5_5 /\ ev_x5_1))
        ev_k5_2 == (ev_k4_2 /\ ~(RemoveConflicts /\ ev_k5_5 /\ ev_x5_2))
        ev_k5_3 == (ev_k4_3 /\ ~(RemoveConflicts /\ ev_k5_5 /\ ev_x5_3))
        ev_k5_4 == (ev_k4_4 /\ ~(RemoveConflicts /\ ev_k5_5 /\ ev_x5_4))
    IN  [pick |-> <<(IF ev_k5_1 THEN ev_f1 ELSE 0), (IF ev_k5_2 THEN ev_f2 ELSE 0), (IF ev_k5_3 THEN ev_f3 ELSE 0), (IF ev_k5_4 THEN ev_f4 ELSE 0), (IF ev_k5_5 THEN ev_f5 ELSE 0), 0, 0>>, raise |-> (IF (m.conf.s_s1 /\ (VariantTag(e) \in {"Ev_done_2estate_2ep0"})) THEN ev_c6.raise ELSE <<>>), cut |-> (m.conf.s_s1 /\ (VariantTag(e) \in {"Ev_done_2estate_2ep0"}) /\ ev_c6.cut)]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0 \/ sel.pick[3] # 0 \/ sel.pick[4] # 0 \/ sel.pick[5] # 0 \/ sel.pick[6] # 0 \/ sel.pick[7] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>) \o (IF sel.pick[3] # 0 THEN <<sel.pick[3]>> ELSE <<>>) \o (IF sel.pick[4] # 0 THEN <<sel.pick[4]>> ELSE <<>>) \o (IF sel.pick[5] # 0 THEN <<sel.pick[5]>> ELSE <<>>) \o (IF sel.pick[6] # 0 THEN <<sel.pick[6]>> ELSE <<>>) \o (IF sel.pick[7] # 0 THEN <<sel.pick[7]>> ELSE <<>>)

\* The stage ms_xr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xr1(m, ms_ex9) ==
    IF ms_ex9 THEN [m EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr2(ms_ex8, ms_xr1) ==
    IF ms_ex8 THEN [ms_xr1 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1

\* The stage ms_xr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr3(ms_ex7, ms_xr2) ==
    IF ms_ex7 THEN [ms_xr2 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2

\* The stage ms_xr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr4(ms_ex6, ms_xr3) ==
    IF ms_ex6 THEN [ms_xr3 EXCEPT !.conf.s_p0s2final = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr3

\* The stage ms_xr5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr5(ms_ex5, ms_xr4) ==
    IF ms_ex5 THEN [ms_xr4 EXCEPT !.conf.s_p0s21 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr4

\* The stage ms_xr6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr6(ms_ex4, ms_xr5) ==
    IF ms_ex4 THEN [ms_xr5 EXCEPT !.conf.s_p0s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr5

\* The stage ms_xr7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr7(ms_ex3, ms_xr6) ==
    IF ms_ex3 THEN [ms_xr6 EXCEPT !.conf.s_p0s1final = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr6

\* The stage ms_xr8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr8(ms_ex2, ms_xr7) ==
    IF ms_ex2 THEN [ms_xr7 EXCEPT !.conf.s_p0s11 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr7

\* The stage ms_xr9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr9(ms_ex1, ms_xr8) ==
    IF ms_ex1 THEN [ms_xr8 EXCEPT !.conf.s_p0s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr8

\* The stage ms_xr10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr10(ms_ex0, ms_xr9) ==
    IF ms_ex0 THEN [ms_xr9 EXCEPT !.conf.s_p0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr9

\* The stage ms_xo1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xo1(m, ms_ex0) ==
    IF ms_ex0 THEN [m EXCEPT !.conf.s_p0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xo2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo2(ms_ex1, ms_xo1) ==
    IF ms_ex1 THEN [ms_xo1 EXCEPT !.conf.s_p0s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1

\* The stage ms_xo3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo3(ms_ex2, ms_xo2) ==
    IF ms_ex2 THEN [ms_xo2 EXCEPT !.conf.s_p0s11 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2

\* The stage ms_xo4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo4(ms_ex3, ms_xo3) ==
    IF ms_ex3 THEN [ms_xo3 EXCEPT !.conf.s_p0s1final = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo3

\* The stage ms_xo5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo5(ms_ex4, ms_xo4) ==
    IF ms_ex4 THEN [ms_xo4 EXCEPT !.conf.s_p0s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo4

\* The stage ms_xo6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo6(ms_ex5, ms_xo5) ==
    IF ms_ex5 THEN [ms_xo5 EXCEPT !.conf.s_p0s21 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo5

\* The stage ms_xo7 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo7(ms_ex6, ms_xo6) ==
    IF ms_ex6 THEN [ms_xo6 EXCEPT !.conf.s_p0s2final = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo6

\* The stage ms_xo8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo8(ms_ex7, ms_xo7) ==
    IF ms_ex7 THEN [ms_xo7 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo7

\* The stage ms_xo9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo9(ms_ex8, ms_xo8) ==
    IF ms_ex8 THEN [ms_xo8 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo8

\* The stage ms_xo10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo10(ms_ex9, ms_xo9) ==
    IF ms_ex9 THEN [ms_xo9 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo9

\* The stage ms_left of Microstep.
\* @type: (Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, Bool, $fmachine) => $fmachine;
Microstep_left(ms_ex0, ms_ex1, ms_ex2, ms_ex3, ms_ex4, ms_ex5, ms_ex6, ms_ex7, ms_ex8, ms_ex9, ms_exited) ==
    [ms_exited EXCEPT !.conf.s_p0 = @ /\ ~ms_ex0, !.conf.s_p0s1 = @ /\ ~ms_ex1, !.conf.s_p0s11 = @ /\ ~ms_ex2, !.conf.s_p0s1final = @ /\ ~ms_ex3, !.conf.s_p0s2 = @ /\ ~ms_ex4, !.conf.s_p0s21 = @ /\ ~ms_ex5, !.conf.s_p0s2final = @ /\ ~ms_ex6, !.conf.s_s1 = @ /\ ~ms_ex7, !.conf.s_pass = @ /\ ~ms_ex8, !.conf.s_fail = @ /\ ~ms_ex9]

\* The stage ms_c1 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c1(sel, ms_left) ==
    IF sel.pick[1] = 1 THEN RunBlock("states.p0.transitions[0]", ms_left) ELSE ms_left

\* The stage ms_c2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c2(sel, ms_c1) ==
    IF sel.pick[2] = 1 THEN RunBlock("states.p0.transitions[0]", ms_c1) ELSE ms_c1

\* The stage ms_c3 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c3(sel, ms_c2) ==
    IF sel.pick[3] = 1 THEN RunBlock("states.p0.transitions[0]", ms_c2) ELSE ms_c2

\* The stage ms_c4 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c4(sel, ms_c3) ==
    IF sel.pick[4] = 1 THEN RunBlock("states.p0.transitions[0]", ms_c3) ELSE ms_c3

\* The stage ms_nd1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nd1(ms_fired, ms_fp0) ==
    LET ms_nd1a == [ms_fired EXCEPT !.conf.s_p0 = TRUE]
        ms_nd1b == RunBlock("onentry p0", ms_nd1a)
    IN  IF ms_fp0 THEN ms_nd1b ELSE ms_fired

\* The stage ms_nd2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd2(ms_in1, ms_nd1) ==
    LET ms_nd2a == [ms_nd1 EXCEPT !.conf.s_p0s1 = TRUE]
    IN  IF ms_in1 THEN ms_nd2a ELSE ms_nd1

\* The stage ms_nd3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd3(ms_df1, ms_nd2) ==
    LET ms_nd3a == [ms_nd2 EXCEPT !.conf.s_p0s11 = TRUE]
    IN  IF ms_df1 THEN ms_nd3a ELSE ms_nd2

\* The stage ms_nd4 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd4(sel, ms_nd3) ==
    LET ms_nd4a == [ms_nd3 EXCEPT !.conf.s_p0s1final = TRUE]
        ms_nd4w == IF DoneCompound THEN [ms_nd4a EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0s1", UNIT)>>)] ELSE ms_nd4a
        ms_nd4e == IF (DoneParallel /\ ms_nd4w.conf.s_p0s1final /\ ms_nd4w.conf.s_p0s2final) THEN [ms_nd4w EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0", UNIT)>>)] ELSE ms_nd4w
    IN  IF (sel.pick[1] = 4) THEN ms_nd4e ELSE ms_nd3

\* The stage ms_nd5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd5(ms_in4, ms_nd4) ==
    LET ms_nd5a == [ms_nd4 EXCEPT !.conf.s_p0s2 = TRUE]
    IN  IF ms_in4 THEN ms_nd5a ELSE ms_nd4

\* The stage ms_nd6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd6(ms_df4, ms_nd5) ==
    LET ms_nd6a == [ms_nd5 EXCEPT !.conf.s_p0s21 = TRUE]
    IN  IF ms_df4 THEN ms_nd6a ELSE ms_nd5

\* The stage ms_nd7 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd7(sel, ms_nd6) ==
    LET ms_nd7a == [ms_nd6 EXCEPT !.conf.s_p0s2final = TRUE]
        ms_nd7w == IF DoneCompound THEN [ms_nd7a EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0s2", UNIT)>>)] ELSE ms_nd7a
        ms_nd7e == IF (DoneParallel /\ ms_nd7w.conf.s_p0s1final /\ ms_nd7w.conf.s_p0s2final) THEN [ms_nd7w EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0", UNIT)>>)] ELSE ms_nd7w
    IN  IF (sel.pick[3] = 5) THEN ms_nd7e ELSE ms_nd6

\* The stage ms_nd8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd8(ms_fr7, ms_nd7) ==
    LET ms_nd8a == [ms_nd7 EXCEPT !.conf.s_s1 = TRUE]
    IN  IF ms_fr7 THEN ms_nd8a ELSE ms_nd7

\* The stage ms_nd9 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd9(sel, ms_nd8) ==
    LET ms_nd9a == [ms_nd8 EXCEPT !.conf.s_pass = TRUE]
        ms_nd9e == [ms_nd9a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[5] = 6) THEN ms_nd9e ELSE ms_nd8

\* The stage ms_nd10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd10(ms_fr9, ms_nd9) ==
    LET ms_nd10a == [ms_nd9 EXCEPT !.conf.s_fail = TRUE]
        ms_nd10e == [ms_nd10a EXCEPT !.phase = "exit"]
    IN  IF ms_fr9 THEN ms_nd10e ELSE ms_nd9

\* The stage ms_nr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nr1(ms_fired, ms_fr9) ==
    LET ms_nr1a == [ms_fired EXCEPT !.conf.s_fail = TRUE]
        ms_nr1e == [ms_nr1a EXCEPT !.phase = "exit"]
    IN  IF ms_fr9 THEN ms_nr1e ELSE ms_fired

\* The stage ms_nr2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr2(sel, ms_nr1) ==
    LET ms_nr2a == [ms_nr1 EXCEPT !.conf.s_pass = TRUE]
        ms_nr2e == [ms_nr2a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[5] = 6) THEN ms_nr2e ELSE ms_nr1

\* The stage ms_nr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr3(ms_fr7, ms_nr2) ==
    LET ms_nr3a == [ms_nr2 EXCEPT !.conf.s_s1 = TRUE]
    IN  IF ms_fr7 THEN ms_nr3a ELSE ms_nr2

\* The stage ms_nr4 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr4(sel, ms_nr3) ==
    LET ms_nr4a == [ms_nr3 EXCEPT !.conf.s_p0s2final = TRUE]
        ms_nr4w == IF DoneCompound THEN [ms_nr4a EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0s2", UNIT)>>)] ELSE ms_nr4a
        ms_nr4e == IF (DoneParallel /\ ms_nr4w.conf.s_p0s1final /\ ms_nr4w.conf.s_p0s2final) THEN [ms_nr4w EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0", UNIT)>>)] ELSE ms_nr4w
    IN  IF (sel.pick[3] = 5) THEN ms_nr4e ELSE ms_nr3

\* The stage ms_nr5 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr5(ms_df4, ms_nr4) ==
    LET ms_nr5a == [ms_nr4 EXCEPT !.conf.s_p0s21 = TRUE]
    IN  IF ms_df4 THEN ms_nr5a ELSE ms_nr4

\* The stage ms_nr6 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr6(ms_in4, ms_nr5) ==
    LET ms_nr6a == [ms_nr5 EXCEPT !.conf.s_p0s2 = TRUE]
    IN  IF ms_in4 THEN ms_nr6a ELSE ms_nr5

\* The stage ms_nr7 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr7(sel, ms_nr6) ==
    LET ms_nr7a == [ms_nr6 EXCEPT !.conf.s_p0s1final = TRUE]
        ms_nr7w == IF DoneCompound THEN [ms_nr7a EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0s1", UNIT)>>)] ELSE ms_nr7a
        ms_nr7e == IF (DoneParallel /\ ms_nr7w.conf.s_p0s1final /\ ms_nr7w.conf.s_p0s2final) THEN [ms_nr7w EXCEPT !.intq = QueueCat(@, <<Variant("Ev_done_2estate_2ep0", UNIT)>>)] ELSE ms_nr7w
    IN  IF (sel.pick[1] = 4) THEN ms_nr7e ELSE ms_nr6

\* The stage ms_nr8 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr8(ms_df1, ms_nr7) ==
    LET ms_nr8a == [ms_nr7 EXCEPT !.conf.s_p0s11 = TRUE]
    IN  IF ms_df1 THEN ms_nr8a ELSE ms_nr7

\* The stage ms_nr9 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr9(ms_in1, ms_nr8) ==
    LET ms_nr9a == [ms_nr8 EXCEPT !.conf.s_p0s1 = TRUE]
    IN  IF ms_in1 THEN ms_nr9a ELSE ms_nr8

\* The stage ms_nr10 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr10(ms_fp0, ms_nr9) ==
    LET ms_nr10a == [ms_nr9 EXCEPT !.conf.s_p0 = TRUE]
        ms_nr10b == RunBlock("onentry p0", ms_nr10a)
    IN  IF ms_fp0 THEN ms_nr10b ELSE ms_nr9

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_d1_r == ((sel.pick[1] = 2) \/ (sel.pick[1] = 3))
        ms_d2_r == ((sel.pick[2] = 2) \/ (sel.pick[2] = 3))
        ms_d3_r == ((sel.pick[3] = 2) \/ (sel.pick[3] = 3))
        ms_d4_r == ((sel.pick[4] = 2) \/ (sel.pick[4] = 3))
        ms_d5_r == ((sel.pick[5] = 6) \/ (sel.pick[5] = 7))
        ms_ex0 == (m.conf.s_p0 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex1 == (m.conf.s_p0s1 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex2 == (m.conf.s_p0s11 /\ ((sel.pick[1] = 4) \/ ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex3 == (m.conf.s_p0s1final /\ ((sel.pick[1] = 4) \/ ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex4 == (m.conf.s_p0s2 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex5 == (m.conf.s_p0s21 /\ (ms_d1_r \/ ms_d2_r \/ (sel.pick[3] = 5) \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex6 == (m.conf.s_p0s2final /\ (ms_d1_r \/ ms_d2_r \/ (sel.pick[3] = 5) \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex7 == (m.conf.s_s1 /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex8 == (m.conf.s_pass /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_ex9 == (m.conf.s_fail /\ (ms_d1_r \/ ms_d2_r \/ ms_d3_r \/ ms_d4_r \/ ms_d5_r))
        ms_xr1 == Microstep_xr1(m, ms_ex9)
        ms_xr2 == Microstep_xr2(ms_ex8, ms_xr1)
        ms_xr3 == Microstep_xr3(ms_ex7, ms_xr2)
        ms_xr4 == Microstep_xr4(ms_ex6, ms_xr3)
        ms_xr5 == Microstep_xr5(ms_ex5, ms_xr4)
        ms_xr6 == Microstep_xr6(ms_ex4, ms_xr5)
        ms_xr7 == Microstep_xr7(ms_ex3, ms_xr6)
        ms_xr8 == Microstep_xr8(ms_ex2, ms_xr7)
        ms_xr9 == Microstep_xr9(ms_ex1, ms_xr8)
        ms_xr10 == Microstep_xr10(ms_ex0, ms_xr9)
        ms_xo1 == Microstep_xo1(m, ms_ex0)
        ms_xo2 == Microstep_xo2(ms_ex1, ms_xo1)
        ms_xo3 == Microstep_xo3(ms_ex2, ms_xo2)
        ms_xo4 == Microstep_xo4(ms_ex3, ms_xo3)
        ms_xo5 == Microstep_xo5(ms_ex4, ms_xo4)
        ms_xo6 == Microstep_xo6(ms_ex5, ms_xo5)
        ms_xo7 == Microstep_xo7(ms_ex6, ms_xo6)
        ms_xo8 == Microstep_xo8(ms_ex7, ms_xo7)
        ms_xo9 == Microstep_xo9(ms_ex8, ms_xo8)
        ms_xo10 == Microstep_xo10(ms_ex9, ms_xo9)
        ms_exited == IF ExitOrder THEN ms_xr10 ELSE ms_xo10
        ms_left == Microstep_left(ms_ex0, ms_ex1, ms_ex2, ms_ex3, ms_ex4, ms_ex5, ms_ex6, ms_ex7, ms_ex8, ms_ex9, ms_exited)
        \* @type: Seq(Str);
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex9 THEN <<"fail">> ELSE <<>>) \o (IF ms_ex8 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex6 THEN <<"p0s2final">> ELSE <<>>) \o (IF ms_ex5 THEN <<"p0s21">> ELSE <<>>) \o (IF ms_ex4 THEN <<"p0s2">> ELSE <<>>) \o (IF ms_ex3 THEN <<"p0s1final">> ELSE <<>>) \o (IF ms_ex2 THEN <<"p0s11">> ELSE <<>>) \o (IF ms_ex1 THEN <<"p0s1">> ELSE <<>>) \o (IF ms_ex0 THEN <<"p0">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"p0">> ELSE <<>>) \o (IF ms_ex1 THEN <<"p0s1">> ELSE <<>>) \o (IF ms_ex2 THEN <<"p0s11">> ELSE <<>>) \o (IF ms_ex3 THEN <<"p0s1final">> ELSE <<>>) \o (IF ms_ex4 THEN <<"p0s2">> ELSE <<>>) \o (IF ms_ex5 THEN <<"p0s21">> ELSE <<>>) \o (IF ms_ex6 THEN <<"p0s2final">> ELSE <<>>) \o (IF ms_ex7 THEN <<"s1">> ELSE <<>>) \o (IF ms_ex8 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex9 THEN <<"fail">> ELSE <<>>)
        ms_c1 == Microstep_c1(sel, ms_left)
        ms_c2 == Microstep_c2(sel, ms_c1)
        ms_c3 == Microstep_c3(sel, ms_c2)
        ms_c4 == Microstep_c4(sel, ms_c3)
        ms_fired == ms_c4
        ms_fp0 == (((sel.pick[1] = 4) /\ EnterAncestors /\ EntryUpToActive /\ ~ms_fired.conf.s_p0) \/ ((sel.pick[3] = 5) /\ EnterAncestors /\ EntryUpToActive /\ ~ms_fired.conf.s_p0))
        ms_fp1 == ((sel.pick[1] = 4) /\ EnterAncestors /\ EntryUpToActive /\ ~ms_fired.conf.s_p0s1)
        ms_fp4 == ((sel.pick[3] = 5) /\ EnterAncestors /\ EntryUpToActive /\ ~ms_fired.conf.s_p0s2)
        ms_fr7 == ((sel.pick[1] = 2) \/ (sel.pick[2] = 2) \/ (sel.pick[3] = 2) \/ (sel.pick[4] = 2))
        ms_fr9 == ((sel.pick[1] = 3) \/ (sel.pick[2] = 3) \/ (sel.pick[3] = 3) \/ (sel.pick[4] = 3) \/ (sel.pick[5] = 7))
        ms_in1 == ((FillParallel /\ ms_fp0 /\ ~(ms_fp1 \/ (sel.pick[1] = 4))) \/ ms_fp1)
        ms_df1 == (FillParallel /\ ms_fp0 /\ ~(ms_fp1 \/ (sel.pick[1] = 4)))
        ms_in4 == ((FillParallel /\ ms_fp0 /\ ~(ms_fp4 \/ (sel.pick[3] = 5))) \/ ms_fp4)
        ms_df4 == (FillParallel /\ ms_fp0 /\ ~(ms_fp4 \/ (sel.pick[3] = 5)))
        ms_nd1 == Microstep_nd1(ms_fired, ms_fp0)
        ms_nd2 == Microstep_nd2(ms_in1, ms_nd1)
        ms_nd3 == Microstep_nd3(ms_df1, ms_nd2)
        ms_nd4 == Microstep_nd4(sel, ms_nd3)
        ms_nd5 == Microstep_nd5(ms_in4, ms_nd4)
        ms_nd6 == Microstep_nd6(ms_df4, ms_nd5)
        ms_nd7 == Microstep_nd7(sel, ms_nd6)
        ms_nd8 == Microstep_nd8(ms_fr7, ms_nd7)
        ms_nd9 == Microstep_nd9(sel, ms_nd8)
        ms_nd10 == Microstep_nd10(ms_fr9, ms_nd9)
        ms_nr1 == Microstep_nr1(ms_fired, ms_fr9)
        ms_nr2 == Microstep_nr2(sel, ms_nr1)
        ms_nr3 == Microstep_nr3(ms_fr7, ms_nr2)
        ms_nr4 == Microstep_nr4(sel, ms_nr3)
        ms_nr5 == Microstep_nr5(ms_df4, ms_nr4)
        ms_nr6 == Microstep_nr6(ms_in4, ms_nr5)
        ms_nr7 == Microstep_nr7(sel, ms_nr6)
        ms_nr8 == Microstep_nr8(ms_df1, ms_nr7)
        ms_nr9 == Microstep_nr9(ms_in1, ms_nr8)
        ms_nr10 == Microstep_nr10(ms_fp0, ms_nr9)
        ms_entered == IF EntryOrder THEN ms_nd10 ELSE ms_nr10
        \* @type: Seq(Str);
        ms_entrySeq == IF EntryOrder THEN (IF ms_fp0 THEN <<"p0">> ELSE <<>>) \o (IF ms_in1 THEN <<"p0s1">> ELSE <<>>) \o (IF ms_df1 THEN <<"p0s11">> ELSE <<>>) \o (IF (sel.pick[1] = 4) THEN <<"p0s1final">> ELSE <<>>) \o (IF ms_in4 THEN <<"p0s2">> ELSE <<>>) \o (IF ms_df4 THEN <<"p0s21">> ELSE <<>>) \o (IF (sel.pick[3] = 5) THEN <<"p0s2final">> ELSE <<>>) \o (IF ms_fr7 THEN <<"s1">> ELSE <<>>) \o (IF (sel.pick[5] = 6) THEN <<"pass">> ELSE <<>>) \o (IF ms_fr9 THEN <<"fail">> ELSE <<>>) ELSE (IF ms_fr9 THEN <<"fail">> ELSE <<>>) \o (IF (sel.pick[5] = 6) THEN <<"pass">> ELSE <<>>) \o (IF ms_fr7 THEN <<"s1">> ELSE <<>>) \o (IF (sel.pick[3] = 5) THEN <<"p0s2final">> ELSE <<>>) \o (IF ms_df4 THEN <<"p0s21">> ELSE <<>>) \o (IF ms_in4 THEN <<"p0s2">> ELSE <<>>) \o (IF (sel.pick[1] = 4) THEN <<"p0s1final">> ELSE <<>>) \o (IF ms_df1 THEN <<"p0s11">> ELSE <<>>) \o (IF ms_in1 THEN <<"p0s1">> ELSE <<>>) \o (IF ms_fp0 THEN <<"p0">> ELSE <<>>)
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
\* @type: $fmachine => $fmachine;
StartFrom_nd1(st_b) ==
    LET st_nd1a == [st_b EXCEPT !.conf.s_p0 = TRUE]
        st_nd1b == RunBlock("onentry p0", st_nd1a)
    IN  st_nd1b

\* The stage st_nd2 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd2(st_nd1) ==
    LET st_nd2a == [st_nd1 EXCEPT !.conf.s_p0s1 = TRUE]
    IN  IF FillParallel THEN st_nd2a ELSE st_nd1

\* The stage st_nd3 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd3(st_nd2) ==
    LET st_nd3a == [st_nd2 EXCEPT !.conf.s_p0s11 = TRUE]
    IN  IF FillParallel THEN st_nd3a ELSE st_nd2

\* The stage st_nd5 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd5(st_nd3) ==
    LET st_nd5a == [st_nd3 EXCEPT !.conf.s_p0s2 = TRUE]
    IN  IF FillParallel THEN st_nd5a ELSE st_nd3

\* The stage st_nd6 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd6(st_nd5) ==
    LET st_nd6a == [st_nd5 EXCEPT !.conf.s_p0s21 = TRUE]
    IN  IF FillParallel THEN st_nd6a ELSE st_nd5

\* The stage st_nr5 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr5(st_b) ==
    LET st_nr5a == [st_b EXCEPT !.conf.s_p0s21 = TRUE]
    IN  IF FillParallel THEN st_nr5a ELSE st_b

\* The stage st_nr6 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr6(st_nr5) ==
    LET st_nr6a == [st_nr5 EXCEPT !.conf.s_p0s2 = TRUE]
    IN  IF FillParallel THEN st_nr6a ELSE st_nr5

\* The stage st_nr8 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr8(st_nr6) ==
    LET st_nr8a == [st_nr6 EXCEPT !.conf.s_p0s11 = TRUE]
    IN  IF FillParallel THEN st_nr8a ELSE st_nr6

\* The stage st_nr9 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr9(st_nr8) ==
    LET st_nr9a == [st_nr8 EXCEPT !.conf.s_p0s1 = TRUE]
    IN  IF FillParallel THEN st_nr9a ELSE st_nr8

\* The stage st_nr10 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr10(st_nr9) ==
    LET st_nr10a == [st_nr9 EXCEPT !.conf.s_p0 = TRUE]
        st_nr10b == RunBlock("onentry p0", st_nr10a)
    IN  st_nr10b

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_nd1 == StartFrom_nd1(st_b)
        st_nd2 == StartFrom_nd2(st_nd1)
        st_nd3 == StartFrom_nd3(st_nd2)
        st_nd5 == StartFrom_nd5(st_nd3)
        st_nd6 == StartFrom_nd6(st_nd5)
        st_nr5 == StartFrom_nr5(st_b)
        st_nr6 == StartFrom_nr6(st_nr5)
        st_nr8 == StartFrom_nr8(st_nr6)
        st_nr9 == StartFrom_nr9(st_nr8)
        st_nr10 == StartFrom_nr10(st_nr9)
        st_entered == IF EntryOrder THEN st_nd6 ELSE st_nr10
        \* @type: Seq(Str);
        st_entrySeq == IF EntryOrder THEN <<"p0">> \o (IF FillParallel THEN <<"p0s1">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s11">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s2">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s21">> ELSE <<>>) ELSE (IF FillParallel THEN <<"p0s21">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s2">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s11">> ELSE <<>>) \o (IF FillParallel THEN <<"p0s1">> ELSE <<>>) \o <<"p0">>
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<10>>, !.entered = st_entrySeq,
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
    IF active.s_s1 THEN [sp_xr2 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2

\* The stage sp_xr4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr4(sp_xr3) ==
    IF active.s_p0s2final THEN [sp_xr3 EXCEPT !.conf.s_p0s2final = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr3

\* The stage sp_xr5 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr5(sp_xr4) ==
    IF active.s_p0s21 THEN [sp_xr4 EXCEPT !.conf.s_p0s21 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr4

\* The stage sp_xr6 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr6(sp_xr5) ==
    IF active.s_p0s2 THEN [sp_xr5 EXCEPT !.conf.s_p0s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr5

\* The stage sp_xr7 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr7(sp_xr6) ==
    IF active.s_p0s1final THEN [sp_xr6 EXCEPT !.conf.s_p0s1final = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr6

\* The stage sp_xr8 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr8(sp_xr7) ==
    IF active.s_p0s11 THEN [sp_xr7 EXCEPT !.conf.s_p0s11 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr7

\* The stage sp_xr9 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr9(sp_xr8) ==
    IF active.s_p0s1 THEN [sp_xr8 EXCEPT !.conf.s_p0s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr8

\* The stage sp_xr10 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr10(sp_xr9) ==
    IF active.s_p0 THEN [sp_xr9 EXCEPT !.conf.s_p0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr9

\* The stage sp_xo1 of StopResult.
\* @type: $fmachine;
StopResult_xo1 ==
    IF active.s_p0 THEN [Machine EXCEPT !.conf.s_p0 = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xo2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo2(sp_xo1) ==
    IF active.s_p0s1 THEN [sp_xo1 EXCEPT !.conf.s_p0s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1

\* The stage sp_xo3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo3(sp_xo2) ==
    IF active.s_p0s11 THEN [sp_xo2 EXCEPT !.conf.s_p0s11 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2

\* The stage sp_xo4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo4(sp_xo3) ==
    IF active.s_p0s1final THEN [sp_xo3 EXCEPT !.conf.s_p0s1final = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo3

\* The stage sp_xo5 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo5(sp_xo4) ==
    IF active.s_p0s2 THEN [sp_xo4 EXCEPT !.conf.s_p0s2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo4

\* The stage sp_xo6 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo6(sp_xo5) ==
    IF active.s_p0s21 THEN [sp_xo5 EXCEPT !.conf.s_p0s21 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo5

\* The stage sp_xo7 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo7(sp_xo6) ==
    IF active.s_p0s2final THEN [sp_xo6 EXCEPT !.conf.s_p0s2final = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo6

\* The stage sp_xo8 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo8(sp_xo7) ==
    IF active.s_s1 THEN [sp_xo7 EXCEPT !.conf.s_s1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo7

\* The stage sp_xo9 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo9(sp_xo8) ==
    IF active.s_pass THEN [sp_xo8 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo8

\* The stage sp_xo10 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo10(sp_xo9) ==
    IF active.s_fail THEN [sp_xo9 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo9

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
        sp_stopped == IF ExitOrder THEN sp_xr10 ELSE sp_xo10
        \* @type: Seq(Str);
        sp_seq == IF ExitOrder THEN (IF active.s_fail THEN <<"fail">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_s1 THEN <<"s1">> ELSE <<>>) \o (IF active.s_p0s2final THEN <<"p0s2final">> ELSE <<>>) \o (IF active.s_p0s21 THEN <<"p0s21">> ELSE <<>>) \o (IF active.s_p0s2 THEN <<"p0s2">> ELSE <<>>) \o (IF active.s_p0s1final THEN <<"p0s1final">> ELSE <<>>) \o (IF active.s_p0s11 THEN <<"p0s11">> ELSE <<>>) \o (IF active.s_p0s1 THEN <<"p0s1">> ELSE <<>>) \o (IF active.s_p0 THEN <<"p0">> ELSE <<>>) ELSE (IF active.s_p0 THEN <<"p0">> ELSE <<>>) \o (IF active.s_p0s1 THEN <<"p0s1">> ELSE <<>>) \o (IF active.s_p0s11 THEN <<"p0s11">> ELSE <<>>) \o (IF active.s_p0s1final THEN <<"p0s1final">> ELSE <<>>) \o (IF active.s_p0s2 THEN <<"p0s2">> ELSE <<>>) \o (IF active.s_p0s21 THEN <<"p0s21">> ELSE <<>>) \o (IF active.s_p0s2final THEN <<"p0s2final">> ELSE <<>>) \o (IF active.s_s1 THEN <<"s1">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_fail THEN <<"fail">> ELSE <<>>)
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
    (active.s_p0 \/ active.s_p0s1 \/ active.s_p0s11 \/ active.s_p0s1final \/ active.s_p0s2 \/ active.s_p0s21 \/ active.s_p0s2final \/ active.s_s1 \/ active.s_pass \/ active.s_fail) => (IF active.s_p0 THEN 1 ELSE 0) + (IF active.s_s1 THEN 1 ELSE 0) + (IF active.s_pass THEN 1 ELSE 0) + (IF active.s_fail THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound ==
    /\ active.s_p0s1 => (IF active.s_p0s11 THEN 1 ELSE 0) + (IF active.s_p0s1final THEN 1 ELSE 0) = 1
    /\ active.s_p0s2 => (IF active.s_p0s21 THEN 1 ELSE 0) + (IF active.s_p0s2final THEN 1 ELSE 0) = 1
\* @type: Bool;
EveryChildOfParallel ==
    /\ active.s_p0 => (active.s_p0s1 /\ active.s_p0s2)
\* @type: Bool;
AncestorsClosed ==
    /\ active.s_p0s1 => active.s_p0
    /\ active.s_p0s11 => active.s_p0s1
    /\ active.s_p0s1final => active.s_p0s1
    /\ active.s_p0s2 => active.s_p0
    /\ active.s_p0s21 => active.s_p0s2
    /\ active.s_p0s2final => active.s_p0s2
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
FlatConfigurations == [s_p0: BOOLEAN, s_p0s1: BOOLEAN, s_p0s11: BOOLEAN,
                       s_p0s1final: BOOLEAN, s_p0s2: BOOLEAN, s_p0s21: BOOLEAN,
                       s_p0s2final: BOOLEAN, s_s1: BOOLEAN, s_pass: BOOLEAN,
                       s_fail: BOOLEAN]

\* @type: Set($fhist);
FlatHistoryValues == [FlatHistories -> FlatConfigurations]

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
    /\ DocEventOK(q.s2)
    /\ DocEventOK(q.s3)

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
