---- MODULE SingleRegionDeepHistoryFlat ----
\* The document docs/formal/documents/single_region_deep_history.scxml as the tables of AppendixD.tla and Appendix D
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
\* module SingleRegionDeepHistory instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS DocumentTables, Effects, SingleRegionDeepHistoryAssumptions

(*
  @typeAlias: data = Str -> Int;
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_done_2estate_2ea(UNIT)
        | Ev_done_2estate_2ea1(UNIT)
        | Ev_done_2estate_2ea2(UNIT)
        | Ev_done_2estate_2ep(UNIT)
        | Ev_e(UNIT);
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
  @typeAlias: fconf = {s_p: Bool, s_a: Bool, s_a1: Bool, s_a2: Bool};
  @typeAlias: fhist = {s_h: $fconf};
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
FlatStates == {"p", "a", "a1", "a2"}

\* @type: Set(Str);
FlatHistories == {"h"}

\* The configuration no state of which is active.
\* @type: $fconf;
Inactive == [s_p |-> FALSE, s_a |-> FALSE, s_a1 |-> FALSE, s_a2 |-> FALSE]

\* The history values of no history that has recorded.
\* @type: $fhist;
UnrecordedHistories == [s_h |-> Inactive]

\* The set of the states the configuration c holds.
\* @type: $fconf => Set(Str);
ConfSet(c) ==
    (IF c.s_p THEN {"p"} ELSE {})
    \cup (IF c.s_a THEN {"a"} ELSE {})
    \cup (IF c.s_a1 THEN {"a1"} ELSE {})
    \cup (IF c.s_a2 THEN {"a2"} ELSE {})

\* The configuration that holds the states of the set states, as
\* the document's conditions and blocks read it.
\* @type: Set(Str) => $fconf;
ConfRecord(states) == [s_p |-> "p" \in states, s_a |-> "a" \in states,
                       s_a1 |-> "a1" \in states, s_a2 |-> "a2" \in states]

\* The history values h as the function of each history to the set
\* it holds.
\* @type: $fhist => (Str -> Set(Str));
HistSets(h) ==
    [x \in FlatHistories |->
        CASE x = "h" -> ConfSet(h.s_h)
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
DocStates == {"p", "h", "a", "a1", "a2"}

\* @type: Seq(Str);
DocOrder == <<"p", "h", "a", "a1", "a2">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s = "p" -> "parallel"
      [] s = "h" -> "history"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |->
    CASE s \in {"h", "a"} -> "p"
      [] s \in {"a1", "a2"} -> "a"
      [] OTHER -> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {"h"} |->
    CASE h = "h" -> "deep"
      [] OTHER -> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("a1", {<<"e">>}, NoCond, <<"h">>, NoContent),
    Initial("a", <<"a1">>, NoContent),
    HistoryDefault("h", <<"a">>, NoContent),
    Initial(Root, <<"p">>, NoContent)
>>

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |-> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [v \in {} |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2estate_2ea", "Ev_done_2estate_2ea1",
                 "Ev_done_2estate_2ea2", "Ev_done_2estate_2ep", "Ev_e"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_done_2estate_2ea" -> <<"done", "state", "a">>
      [] t = "Ev_done_2estate_2ea1" -> <<"done", "state", "a1">>
      [] t = "Ev_done_2estate_2ea2" -> <<"done", "state", "a2">>
      [] t = "Ev_done_2estate_2ep" -> <<"done", "state", "p">>
      [] t = "Ev_e" -> <<"e">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "p" -> Variant("Ev_done_2estate_2ep", UNIT)
      [] s = "a" -> Variant("Ev_done_2estate_2ea", UNIT)
      [] s = "a1" -> Variant("Ev_done_2estate_2ea1", UNIT)
      [] s = "a2" -> Variant("Ev_done_2estate_2ea2", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: Str -> Set(Str);
DocTakers == [t \in {} |-> {}]

\* @type: $event => Bool;
DocEventOK(e) == VariantTag(e) \in DocEventTags

\* @type: $data => Bool;
DocDataOK(d) == TRUE

\* The document makes no call of the host.
\* @type: $call => Bool;
DocCallOK(c) == FALSE

\* No transition of the document has a condition.
\* @type: (Str, $data, $event, $fconf) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) == Holds(FALSE)

\* The document has no executable content.
\* @type: (Str, $data, $event, $fconf, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) == Unchanged(data)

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
    CASE s = "a1" -> <<1>>
      [] OTHER -> <<>>

\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).
\* @type: Set(<<Str, Str>>);
DescendantPairs == {<<"a", "p">>,
                    <<"a1", "p">>,
                    <<"a1", "a">>,
                    <<"a2", "p">>,
                    <<"a2", "a">>}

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
    [pick |-> <<0, 0>>, raise |-> <<>>, cut |-> FALSE]

\* AppendixD.tla's SelectTransitions.
\* @type: ($event, $fmachine) => $fselection;
SelectTransitions(e, m) ==
    LET ev_f1 == IF m.conf.s_a1 THEN (IF (VariantTag(e) \in {"Ev_e"}) THEN 1 ELSE 0) ELSE 0
        ev_d1_2 == ((ev_f1 = 1) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a1) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a2)) /\ ~(((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2)))
        ev_d1_r == ((ev_f1 = 1) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a1) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a2)) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2)))
    IN  [pick |-> <<(IF (ev_f1 = 1) THEN ev_f1 ELSE 0), 0>>, raise |-> <<>>, cut |-> FALSE]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>)

\* The stage ms_xr1 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr1(ms_ex4, ms_e0) ==
    IF ms_ex4 THEN [ms_e0 EXCEPT !.conf.s_a2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0

\* The stage ms_xr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr2(ms_ex3, ms_xr1) ==
    IF ms_ex3 THEN [ms_xr1 EXCEPT !.conf.s_a1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1

\* The stage ms_xr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr3(ms_ex2, ms_xr2) ==
    IF ms_ex2 THEN [ms_xr2 EXCEPT !.conf.s_a = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2

\* The stage ms_xr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr4(ms_ex0, ms_xr3) ==
    IF ms_ex0 THEN [ms_xr3 EXCEPT !.conf.s_p = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr3

\* The stage ms_xo1 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo1(ms_ex0, ms_e0) ==
    IF ms_ex0 THEN [ms_e0 EXCEPT !.conf.s_p = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_e0

\* The stage ms_xo2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo2(ms_ex2, ms_xo1) ==
    IF ms_ex2 THEN [ms_xo1 EXCEPT !.conf.s_a = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1

\* The stage ms_xo3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo3(ms_ex3, ms_xo2) ==
    IF ms_ex3 THEN [ms_xo2 EXCEPT !.conf.s_a1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2

\* The stage ms_xo4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo4(ms_ex4, ms_xo3) ==
    IF ms_ex4 THEN [ms_xo3 EXCEPT !.conf.s_a2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo3

\* The stage ms_left of Microstep.
\* @type: (Bool, Bool, Bool, Bool, $fmachine) => $fmachine;
Microstep_left(ms_ex0, ms_ex2, ms_ex3, ms_ex4, ms_exited) ==
    [ms_exited EXCEPT !.conf.s_p = @ /\ ~ms_ex0, !.conf.s_a = @ /\ ~ms_ex2, !.conf.s_a1 = @ /\ ~ms_ex3, !.conf.s_a2 = @ /\ ~ms_ex4]

\* The stage ms_nd1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nd1(ms_fired, ms_fp0) ==
    LET ms_nd1a == [ms_fired EXCEPT !.conf.s_p = TRUE]
    IN  IF ms_fp0 THEN ms_nd1a ELSE ms_fired

\* The stage ms_nd2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd2(ms_in2, ms_nd1) ==
    LET ms_nd2a == [ms_nd1 EXCEPT !.conf.s_a = TRUE]
    IN  IF ms_in2 THEN ms_nd2a ELSE ms_nd1

\* The stage ms_nd3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd3(ms_in3, ms_nd2) ==
    LET ms_nd3a == [ms_nd2 EXCEPT !.conf.s_a1 = TRUE]
    IN  IF ms_in3 THEN ms_nd3a ELSE ms_nd2

\* The stage ms_nd4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd4(ms_fr4, ms_nd3) ==
    LET ms_nd4a == [ms_nd3 EXCEPT !.conf.s_a2 = TRUE]
    IN  IF ms_fr4 THEN ms_nd4a ELSE ms_nd3

\* The stage ms_nr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nr1(ms_fired, ms_fr4) ==
    LET ms_nr1a == [ms_fired EXCEPT !.conf.s_a2 = TRUE]
    IN  IF ms_fr4 THEN ms_nr1a ELSE ms_fired

\* The stage ms_nr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr2(ms_in3, ms_nr1) ==
    LET ms_nr2a == [ms_nr1 EXCEPT !.conf.s_a1 = TRUE]
    IN  IF ms_in3 THEN ms_nr2a ELSE ms_nr1

\* The stage ms_nr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr3(ms_in2, ms_nr2) ==
    LET ms_nr3a == [ms_nr2 EXCEPT !.conf.s_a = TRUE]
    IN  IF ms_in2 THEN ms_nr3a ELSE ms_nr2

\* The stage ms_nr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nr4(ms_fp0, ms_nr3) ==
    LET ms_nr4a == [ms_nr3 EXCEPT !.conf.s_p = TRUE]
    IN  IF ms_fp0 THEN ms_nr4a ELSE ms_nr3

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_d1_2 == ((sel.pick[1] = 1) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a1) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a2)) /\ ~(((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2)))
        ms_d1_r == ((sel.pick[1] = 1) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a1) \/ ((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a2)) /\ (((m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2) /\ m.hist.s_h.s_a) \/ ~(m.hist.s_h.s_a \/ m.hist.s_h.s_a1 \/ m.hist.s_h.s_a2)))
        ms_ex0 == (m.conf.s_p /\ ms_d1_r)
        ms_ex2 == (m.conf.s_a /\ ms_d1_r)
        ms_ex3 == (m.conf.s_a1 /\ (ms_d1_2 \/ ms_d1_r))
        ms_ex4 == (m.conf.s_a2 /\ (ms_d1_2 \/ ms_d1_r))
        ms_hist == [m.hist EXCEPT !.s_h = IF (RecordHistory /\ ms_ex0) THEN [s_p |-> FALSE, s_a |-> (m.conf.s_a /\ ~DeepHistory), s_a1 |-> (m.conf.s_a1 /\ DeepHistory), s_a2 |-> (m.conf.s_a2 /\ DeepHistory)] ELSE @]
        ms_e0 == [m EXCEPT !.hist = ms_hist]
        ms_xr1 == Microstep_xr1(ms_ex4, ms_e0)
        ms_xr2 == Microstep_xr2(ms_ex3, ms_xr1)
        ms_xr3 == Microstep_xr3(ms_ex2, ms_xr2)
        ms_xr4 == Microstep_xr4(ms_ex0, ms_xr3)
        ms_xo1 == Microstep_xo1(ms_ex0, ms_e0)
        ms_xo2 == Microstep_xo2(ms_ex2, ms_xo1)
        ms_xo3 == Microstep_xo3(ms_ex3, ms_xo2)
        ms_xo4 == Microstep_xo4(ms_ex4, ms_xo3)
        ms_exited == IF ExitOrder THEN ms_xr4 ELSE ms_xo4
        ms_left == Microstep_left(ms_ex0, ms_ex2, ms_ex3, ms_ex4, ms_exited)
        \* @type: Seq(Str);
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex4 THEN <<"a2">> ELSE <<>>) \o (IF ms_ex3 THEN <<"a1">> ELSE <<>>) \o (IF ms_ex2 THEN <<"a">> ELSE <<>>) \o (IF ms_ex0 THEN <<"p">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"p">> ELSE <<>>) \o (IF ms_ex2 THEN <<"a">> ELSE <<>>) \o (IF ms_ex3 THEN <<"a1">> ELSE <<>>) \o (IF ms_ex4 THEN <<"a2">> ELSE <<>>)
        ms_fired == ms_left
        ms_fp0 == (((sel.pick[1] = 1) /\ EnterAncestors /\ EntryUpToActive /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2)) /\ ~ms_fired.conf.s_p) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ ~EntryUpToActive /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2)) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2))) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1 /\ ~ms_fired.conf.s_p) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1 /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2))) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2 /\ ~ms_fired.conf.s_p) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2 /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2))))
        ms_fr2 == ((sel.pick[1] = 1) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2)))
        ms_fp2 == (((sel.pick[1] = 1) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)) /\ ~(HistoryEntryInactive /\ ms_fired.conf.s_a)) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1 /\ ~ms_fired.conf.s_a) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1 /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2))) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2 /\ ~ms_fired.conf.s_a) \/ ((sel.pick[1] = 1) /\ EnterAncestors /\ ~EntryUpToActive /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2 /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1) \/ ((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)) /\ (((ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a) \/ ~(ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2))))
        ms_fr3 == ((sel.pick[1] = 1) /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a1)
        ms_fr4 == ((sel.pick[1] = 1) /\ (ms_hist.s_h.s_a \/ ms_hist.s_h.s_a1 \/ ms_hist.s_h.s_a2) /\ ms_hist.s_h.s_a2)
        ms_in2 == (ms_fr2 \/ (FillParallel /\ ms_fp0 /\ ~(ms_fr2 \/ ms_fp2 \/ ms_fr3 \/ ms_fr4)) \/ ms_fp2)
        ms_df2 == (ms_fr2 \/ (FillParallel /\ ms_fp0 /\ ~(ms_fr2 \/ ms_fp2 \/ ms_fr3 \/ ms_fr4)))
        ms_in3 == (ms_fr3 \/ ms_df2)
        ms_nd1 == Microstep_nd1(ms_fired, ms_fp0)
        ms_nd2 == Microstep_nd2(ms_in2, ms_nd1)
        ms_nd3 == Microstep_nd3(ms_in3, ms_nd2)
        ms_nd4 == Microstep_nd4(ms_fr4, ms_nd3)
        ms_nr1 == Microstep_nr1(ms_fired, ms_fr4)
        ms_nr2 == Microstep_nr2(ms_in3, ms_nr1)
        ms_nr3 == Microstep_nr3(ms_in2, ms_nr2)
        ms_nr4 == Microstep_nr4(ms_fp0, ms_nr3)
        ms_entered == IF EntryOrder THEN ms_nd4 ELSE ms_nr4
        \* @type: Seq(Str);
        ms_entrySeq == IF EntryOrder THEN (IF ms_fp0 THEN <<"p">> ELSE <<>>) \o (IF ms_in2 THEN <<"a">> ELSE <<>>) \o (IF ms_in3 THEN <<"a1">> ELSE <<>>) \o (IF ms_fr4 THEN <<"a2">> ELSE <<>>) ELSE (IF ms_fr4 THEN <<"a2">> ELSE <<>>) \o (IF ms_in3 THEN <<"a1">> ELSE <<>>) \o (IF ms_in2 THEN <<"a">> ELSE <<>>) \o (IF ms_fp0 THEN <<"p">> ELSE <<>>)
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
    LET st_nd1a == [st_b EXCEPT !.conf.s_p = TRUE]
    IN  st_nd1a

\* The stage st_nd2 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd2(st_nd1) ==
    LET st_nd2a == [st_nd1 EXCEPT !.conf.s_a = TRUE]
    IN  IF FillParallel THEN st_nd2a ELSE st_nd1

\* The stage st_nd3 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nd3(st_nd2) ==
    LET st_nd3a == [st_nd2 EXCEPT !.conf.s_a1 = TRUE]
    IN  IF FillParallel THEN st_nd3a ELSE st_nd2

\* The stage st_nr2 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr2(st_b) ==
    LET st_nr2a == [st_b EXCEPT !.conf.s_a1 = TRUE]
    IN  IF FillParallel THEN st_nr2a ELSE st_b

\* The stage st_nr3 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr3(st_nr2) ==
    LET st_nr3a == [st_nr2 EXCEPT !.conf.s_a = TRUE]
    IN  IF FillParallel THEN st_nr3a ELSE st_nr2

\* The stage st_nr4 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr4(st_nr3) ==
    LET st_nr4a == [st_nr3 EXCEPT !.conf.s_p = TRUE]
    IN  st_nr4a

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_nd1 == StartFrom_nd1(st_b)
        st_nd2 == StartFrom_nd2(st_nd1)
        st_nd3 == StartFrom_nd3(st_nd2)
        st_nr2 == StartFrom_nr2(st_b)
        st_nr3 == StartFrom_nr3(st_nr2)
        st_nr4 == StartFrom_nr4(st_nr3)
        st_entered == IF EntryOrder THEN st_nd3 ELSE st_nr4
        \* @type: Seq(Str);
        st_entrySeq == IF EntryOrder THEN <<"p">> \o (IF FillParallel THEN <<"a">> ELSE <<>>) \o (IF FillParallel THEN <<"a1">> ELSE <<>>) ELSE (IF FillParallel THEN <<"a1">> ELSE <<>>) \o (IF FillParallel THEN <<"a">> ELSE <<>>) \o <<"p">>
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<4>>, !.entered = st_entrySeq,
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
    IF active.s_a2 THEN [Machine EXCEPT !.conf.s_a2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xr2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr2(sp_xr1) ==
    IF active.s_a1 THEN [sp_xr1 EXCEPT !.conf.s_a1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr1

\* The stage sp_xr3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr3(sp_xr2) ==
    IF active.s_a THEN [sp_xr2 EXCEPT !.conf.s_a = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2

\* The stage sp_xr4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr4(sp_xr3) ==
    IF active.s_p THEN [sp_xr3 EXCEPT !.conf.s_p = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr3

\* The stage sp_xo1 of StopResult.
\* @type: $fmachine;
StopResult_xo1 ==
    IF active.s_p THEN [Machine EXCEPT !.conf.s_p = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xo2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo2(sp_xo1) ==
    IF active.s_a THEN [sp_xo1 EXCEPT !.conf.s_a = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1

\* The stage sp_xo3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo3(sp_xo2) ==
    IF active.s_a1 THEN [sp_xo2 EXCEPT !.conf.s_a1 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2

\* The stage sp_xo4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo4(sp_xo3) ==
    IF active.s_a2 THEN [sp_xo3 EXCEPT !.conf.s_a2 = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo3

\* AppendixD.tla's StopResult.
\* @type: $fresult;
StopResult ==
    LET sp_xr1 == StopResult_xr1
        sp_xr2 == StopResult_xr2(sp_xr1)
        sp_xr3 == StopResult_xr3(sp_xr2)
        sp_xr4 == StopResult_xr4(sp_xr3)
        sp_xo1 == StopResult_xo1
        sp_xo2 == StopResult_xo2(sp_xo1)
        sp_xo3 == StopResult_xo3(sp_xo2)
        sp_xo4 == StopResult_xo4(sp_xo3)
        sp_stopped == IF ExitOrder THEN sp_xr4 ELSE sp_xo4
        \* @type: Seq(Str);
        sp_seq == IF ExitOrder THEN (IF active.s_a2 THEN <<"a2">> ELSE <<>>) \o (IF active.s_a1 THEN <<"a1">> ELSE <<>>) \o (IF active.s_a THEN <<"a">> ELSE <<>>) \o (IF active.s_p THEN <<"p">> ELSE <<>>) ELSE (IF active.s_p THEN <<"p">> ELSE <<>>) \o (IF active.s_a THEN <<"a">> ELSE <<>>) \o (IF active.s_a1 THEN <<"a1">> ELSE <<>>) \o (IF active.s_a2 THEN <<"a2">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = Inactive, !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == None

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
    (active.s_p \/ active.s_a \/ active.s_a1 \/ active.s_a2) => (IF active.s_p THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound ==
    /\ active.s_a => (IF active.s_a1 THEN 1 ELSE 0) + (IF active.s_a2 THEN 1 ELSE 0) = 1
\* @type: Bool;
EveryChildOfParallel ==
    /\ active.s_p => (active.s_a)
\* @type: Bool;
AncestorsClosed ==
    /\ active.s_a => active.s_p
    /\ active.s_a1 => active.s_a
    /\ active.s_a2 => active.s_a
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
FlatConfigurations == [s_p: BOOLEAN, s_a: BOOLEAN, s_a1: BOOLEAN,
                       s_a2: BOOLEAN]

\* @type: Set($fhist);
FlatHistoryValues == [s_h: FlatConfigurations]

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
TypedOutcome == outcome \in {None}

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

====
