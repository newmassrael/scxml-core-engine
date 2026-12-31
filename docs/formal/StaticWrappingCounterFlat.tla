---- MODULE StaticWrappingCounterFlat ----
\* The document sce-build/tests/fixtures/static_datamodel/static_wrapping_counter.scxml as the tables of AppendixD.tla and Appendix D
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
\* module StaticWrappingCounter instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
\* sce-semantics-sha256: 58240be01fca8d1a4b1f8ed59e7c522465d95a3a19951fe2f781c8a37cecd2e5
EXTENDS DocumentTables, Effects, StaticWrappingCounterAssumptions

(*
  @typeAlias: data = {ticks: Int, fuel: Int, refusals: Int};
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_burn(UNIT)
        | Ev_done_2estate_2ecounting(UNIT)
        | Ev_done_2estate_2enear(UNIT)
        | Ev_error_2eexecution(UNIT)
        | Ev_probe(UNIT)
        | Ev_tick(UNIT);
  @typeAlias: call =
          Str;
  @typeAlias: services = Str -> Int;
*)
DocTypes == TRUE

\* Whether every lane writes the document's variables in the saved form
\* after each step, which a run trace of it says (docs/adr/0156, D17).
\* @type: Bool;
DocDataSaved == TRUE

(*
  @typeAlias: fconf = {s_counting: Bool, s_near: Bool};
  @typeAlias: fhist = Str -> $fconf;
  @typeAlias: fqueue = {len: Int, over: Bool, s1: $event, s2: $event};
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
FlatStates == {"counting", "near"}

\* @type: Set(Str);
FlatHistories == {}

\* The configuration no state of which is active.
\* @type: $fconf;
Inactive == [s_counting |-> FALSE, s_near |-> FALSE]

\* The history values of no history that has recorded.
\* @type: $fhist;
UnrecordedHistories == [h \in FlatHistories |-> Inactive]

\* The set of the states the configuration c holds.
\* @type: $fconf => Set(Str);
ConfSet(c) ==
    (IF c.s_counting THEN {"counting"} ELSE {})
    \cup (IF c.s_near THEN {"near"} ELSE {})

\* The configuration that holds the states of the set states, as
\* the document's conditions and blocks read it.
\* @type: Set(Str) => $fconf;
ConfRecord(states) == [s_counting |-> "counting" \in states,
                       s_near |-> "near" \in states]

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
DocStates == {"counting", "near"}

\* @type: Seq(Str);
DocOrder == <<"counting", "near">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s = "near" -> "final"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |-> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    InternalTransition("counting", {<<"tick">>}, NoCond, <<>>, "states.counting.transitions[0]"),
    InternalTransition("counting", {<<"burn">>}, NoCond, <<>>, "states.counting.transitions[1]"),
    Transition("counting", {<<"probe">>}, "wrappingSub(ticks, 250) < 10", <<"near">>, NoContent),
    InternalTransition("counting", {<<"error", "execution">>}, NoCond, <<>>, "states.counting.transitions[3]"),
    Initial(Root, <<"counting">>, NoContent)
>>

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |-> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [ticks |-> 0, fuel |-> 0, refusals |-> 0]

\* @type: Str;
DocBindData == "datamodel"

\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

\* @type: $data => Bool;
DocDataOK(d) == InWidth("uint8", d.ticks) /\ InWidth("uint8", d.fuel) /\ InWidth("uint32", d.refusals)

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_burn", "Ev_done_2estate_2ecounting",
                 "Ev_done_2estate_2enear", "Ev_error_2eexecution", "Ev_probe",
                 "Ev_tick"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_burn" -> <<"burn">>
      [] t = "Ev_done_2estate_2ecounting" -> <<"done", "state", "counting">>
      [] t = "Ev_done_2estate_2enear" -> <<"done", "state", "near">>
      [] t = "Ev_error_2eexecution" -> <<"error", "execution">>
      [] t = "Ev_probe" -> <<"probe">>
      [] t = "Ev_tick" -> <<"tick">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "counting" -> Variant("Ev_done_2estate_2ecounting", UNIT)
      [] s = "near" -> Variant("Ev_done_2estate_2enear", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: Str -> Set(Str);
DocTakers == [t \in {} |-> {}]

\* @type: $event => Bool;
DocEventOK(e) == VariantTag(e) \in DocEventTags

\* The document makes no call of the host.
\* @type: $call => Bool;
DocCallOK(c) == FALSE

\* @type: (Str, $data, $event, $fconf) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "wrappingSub(ticks, 250) < 10" -> Tested((LET DocAnswer5 == WrappingSub("uint8", data.ticks, 250) IN IF IsOk(DocAnswer5) THEN Ok((ValueOf(DocAnswer5) < 10)) ELSE IF IsFail(DocAnswer5) THEN Fail(FailureOf(DocAnswer5)) ELSE Beyond), <<Variant("Ev_error_2eexecution", UNIT)>>)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, $fconf, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "datamodel" -> (LET (* @type: ($data) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}; *) DocThen2Step(DocThen2) == Unchanged([DocThen2 EXCEPT !.refusals = 0]) IN Then([(LET (* @type: ($data) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}; *) DocThen1Step(DocThen1) == Unchanged([DocThen1 EXCEPT !.fuel = 2]) IN Then([Unchanged([data EXCEPT !.ticks = 254]) EXCEPT !.ended = FALSE], DocThen1Step)) EXCEPT !.ended = FALSE], DocThen2Step))
      [] block = "states.counting.transitions[0]" -> (LET (* @type: (Int) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}; *) DocGot3Step(DocGot3) == Unchanged([data EXCEPT !.ticks = DocGot3]) IN Computed(data, WrappingAdd("uint8", data.ticks, 1), DocGot3Step, <<Variant("Ev_error_2eexecution", UNIT)>>))
      [] block = "states.counting.transitions[1]" -> (LET (* @type: (Int) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}; *) DocGot4Step(DocGot4) == Unchanged([data EXCEPT !.fuel = DocGot4]) IN Computed(data, SaturatingSub("uint8", data.fuel, 1), DocGot4Step, <<Variant("Ev_error_2eexecution", UNIT)>>))
      [] block = "states.counting.transitions[3]" -> (LET (* @type: (Int) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}; *) DocGot6Step(DocGot6) == Unchanged([data EXCEPT !.refusals = DocGot6]) IN Computed(data, SaturatingAdd("uint32", data.refusals, 1), DocGot6Step, <<Variant("Ev_error_2eexecution", UNIT)>>))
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
     s2 |-> DocNoEvent]

\* The events of q, then those of s (AppendixD.tla's \o), with over where
\* they are more than the capacity.
\* @type: ($fqueue, Seq($event)) => $fqueue;
QueueCat(q, s) ==
    [len |-> q.len + Len(s),
     over |-> q.over \/ q.len + Len(s) > QueueCapacity,
     s1 |-> IF 1 <= q.len THEN q.s1 ELSE IF 1 - q.len <= Len(s) THEN s[1 - q.len] ELSE DocNoEvent,
     s2 |-> IF 2 <= q.len THEN q.s2 ELSE IF 2 - q.len <= Len(s) THEN s[2 - q.len] ELSE DocNoEvent]

\* The events of q but its first (AppendixD.tla's Tail).
\* @type: $fqueue => $fqueue;
QueueTail(q) ==
    [len |-> q.len - 1,
     over |-> q.over,
     s1 |-> q.s2,
     s2 |-> DocNoEvent]

\* The events q holds, as the sequence AppendixD.tla holds.
\* @type: $fqueue => Seq($event);
QueueSeq(q) == SubSeq(<<q.s1,
                        q.s2>>, 1, IF q.len > QueueCapacity THEN QueueCapacity ELSE q.len)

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
    CASE s = "counting" -> <<1, 2, 3, 4>>
      [] OTHER -> <<>>

\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).
\* @type: Set(<<Str, Str>>);
DescendantPairs == {}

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
    LET ev_c3 == DocGuard("wrappingSub(ticks, 250) < 10", m.data, m.event, m.conf)
        ev_f1 == IF m.conf.s_counting THEN (IF (VariantTag(e) \in {"Ev_tick"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_burn"}) THEN 2 ELSE (IF ((VariantTag(e) \in {"Ev_probe"}) /\ ev_c3.holds) THEN 3 ELSE (IF (VariantTag(e) \in {"Ev_error_2eexecution"}) THEN 4 ELSE 0)))) ELSE 0
        ev_k1_1 == ((ev_f1 = 1) \/ (ev_f1 = 2) \/ (ev_f1 = 3) \/ (ev_f1 = 4))
    IN  [pick |-> <<(IF ev_k1_1 THEN ev_f1 ELSE 0), 0>>, raise |-> (IF (m.conf.s_counting /\ ~(VariantTag(e) \in {"Ev_tick"}) /\ ~(VariantTag(e) \in {"Ev_burn"}) /\ (VariantTag(e) \in {"Ev_probe"})) THEN ev_c3.raise ELSE <<>>), cut |-> (m.conf.s_counting /\ ~(VariantTag(e) \in {"Ev_tick"}) /\ ~(VariantTag(e) \in {"Ev_burn"}) /\ (VariantTag(e) \in {"Ev_probe"}) /\ ev_c3.cut)]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>)

\* The stage ms_xr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xr1(m, ms_ex1) ==
    IF ms_ex1 THEN [m EXCEPT !.conf.s_near = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr2(ms_ex0, ms_xr1) ==
    IF ms_ex0 THEN [ms_xr1 EXCEPT !.conf.s_counting = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1

\* The stage ms_xo1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xo1(m, ms_ex0) ==
    IF ms_ex0 THEN [m EXCEPT !.conf.s_counting = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xo2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo2(ms_ex1, ms_xo1) ==
    IF ms_ex1 THEN [ms_xo1 EXCEPT !.conf.s_near = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1

\* The stage ms_left of Microstep.
\* @type: (Bool, Bool, $fmachine) => $fmachine;
Microstep_left(ms_ex0, ms_ex1, ms_exited) ==
    [ms_exited EXCEPT !.conf.s_counting = @ /\ ~ms_ex0, !.conf.s_near = @ /\ ~ms_ex1]

\* The stage ms_c1 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c1(sel, ms_left) ==
    IF sel.pick[1] = 1 THEN RunBlock("states.counting.transitions[0]", ms_left) ELSE (IF sel.pick[1] = 2 THEN RunBlock("states.counting.transitions[1]", ms_left) ELSE (IF sel.pick[1] = 4 THEN RunBlock("states.counting.transitions[3]", ms_left) ELSE ms_left))

\* The stage ms_nd2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd2(sel, ms_fired) ==
    LET ms_nd2a == [ms_fired EXCEPT !.conf.s_near = TRUE]
        ms_nd2e == [ms_nd2a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[1] = 3) THEN ms_nd2e ELSE ms_fired

\* The stage ms_nr1 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr1(sel, ms_fired) ==
    LET ms_nr1a == [ms_fired EXCEPT !.conf.s_near = TRUE]
        ms_nr1e == [ms_nr1a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[1] = 3) THEN ms_nr1e ELSE ms_fired

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_ex0 == (m.conf.s_counting /\ (sel.pick[1] = 3))
        ms_ex1 == (m.conf.s_near /\ (sel.pick[1] = 3))
        ms_xr1 == Microstep_xr1(m, ms_ex1)
        ms_xr2 == Microstep_xr2(ms_ex0, ms_xr1)
        ms_xo1 == Microstep_xo1(m, ms_ex0)
        ms_xo2 == Microstep_xo2(ms_ex1, ms_xo1)
        ms_exited == IF ExitOrder THEN ms_xr2 ELSE ms_xo2
        ms_left == Microstep_left(ms_ex0, ms_ex1, ms_exited)
        \* @type: Seq(Str);
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex1 THEN <<"near">> ELSE <<>>) \o (IF ms_ex0 THEN <<"counting">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"counting">> ELSE <<>>) \o (IF ms_ex1 THEN <<"near">> ELSE <<>>)
        ms_c1 == Microstep_c1(sel, ms_left)
        ms_fired == ms_c1
        ms_nd2 == Microstep_nd2(sel, ms_fired)
        ms_nr1 == Microstep_nr1(sel, ms_fired)
        ms_entered == IF EntryOrder THEN ms_nd2 ELSE ms_nr1
        \* @type: Seq(Str);
        ms_entrySeq == (IF (sel.pick[1] = 3) THEN <<"near">> ELSE <<>>)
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
StartFrom_nd1(st_bound) ==
    LET st_nd1a == [st_bound EXCEPT !.conf.s_counting = TRUE]
    IN  st_nd1a

\* The stage st_nr2 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr2(st_bound) ==
    LET st_nr2a == [st_bound EXCEPT !.conf.s_counting = TRUE]
    IN  st_nr2a

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_bound == RunBlock("datamodel", st_b)
        st_nd1 == StartFrom_nd1(st_bound)
        st_nr2 == StartFrom_nr2(st_bound)
        st_entered == IF EntryOrder THEN st_nd1 ELSE st_nr2
        \* @type: Seq(Str);
        st_entrySeq == <<"counting">>
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<5>>, !.entered = st_entrySeq,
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
    IF active.s_near THEN [Machine EXCEPT !.conf.s_near = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xr2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr2(sp_xr1) ==
    IF active.s_counting THEN [sp_xr1 EXCEPT !.conf.s_counting = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr1

\* The stage sp_xo1 of StopResult.
\* @type: $fmachine;
StopResult_xo1 ==
    IF active.s_counting THEN [Machine EXCEPT !.conf.s_counting = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xo2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo2(sp_xo1) ==
    IF active.s_near THEN [sp_xo1 EXCEPT !.conf.s_near = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1

\* AppendixD.tla's StopResult.
\* @type: $fresult;
StopResult ==
    LET sp_xr1 == StopResult_xr1
        sp_xr2 == StopResult_xr2(sp_xr1)
        sp_xo1 == StopResult_xo1
        sp_xo2 == StopResult_xo2(sp_xo1)
        sp_stopped == IF ExitOrder THEN sp_xr2 ELSE sp_xo2
        \* @type: Seq(Str);
        sp_seq == IF ExitOrder THEN (IF active.s_near THEN <<"near">> ELSE <<>>) \o (IF active.s_counting THEN <<"counting">> ELSE <<>>) ELSE (IF active.s_counting THEN <<"counting">> ELSE <<>>) \o (IF active.s_near THEN <<"near">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = Inactive, !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == IF active.s_near THEN "near" ELSE None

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
    (active.s_counting \/ active.s_near) => (IF active.s_counting THEN 1 ELSE 0) + (IF active.s_near THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound == TRUE
\* @type: Bool;
EveryChildOfParallel == TRUE
\* @type: Bool;
AncestorsClosed == TRUE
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
FlatConfigurations == [s_counting: BOOLEAN, s_near: BOOLEAN]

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
TypedOutcome == outcome \in {None, "near"}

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
