---- MODULE DoorFlat ----
\* The document sce-build/tests/fixtures/formal_seam_call/door.scxml as the tables of AppendixD.tla and Appendix D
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
\* module Door instantiates AppendixD.tla over the same tables and checks
\* that every step of this one is Appendix D's (Refines).
\* sce-semantics-sha256: 28ebf1c2ffd509cf29df81ac447575929d00cf4b0e476e8d8a44820dd0db2631
EXTENDS DocumentTables, Effects, DoorAssumptions

(*
  @typeAlias: data = {got: Bool};
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_done_2einvoke_2eask({result: Bool})
        | Ev_done_2einvoke_2echeck({result: Bool})
        | Ev_done_2estate_2eagain(UNIT)
        | Ev_done_2estate_2easking(UNIT)
        | Ev_done_2estate_2efail(UNIT)
        | Ev_done_2estate_2epass(UNIT)
        | Ev_error_2eexecution(UNIT)
        | Ev_error_2eseam_2econtract(UNIT);
  @typeAlias: call =
          Str;
  @typeAlias: services = {gate: {state: {open: Bool}}};
*)
DocTypes == TRUE

\* Whether every lane writes the document's variables in the saved form
\* after each step, which a run trace of it says (docs/adr/0156, D17).
\* @type: Bool;
DocDataSaved == TRUE

(*
  @typeAlias: fconf = {s_asking: Bool, s_again: Bool, s_pass: Bool,
                       s_fail: Bool};
  @typeAlias: fhist = Str -> $fconf;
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
FlatStates == {"asking", "again", "pass", "fail"}

\* @type: Set(Str);
FlatHistories == {}

\* The configuration no state of which is active.
\* @type: $fconf;
Inactive == [s_asking |-> FALSE, s_again |-> FALSE, s_pass |-> FALSE,
             s_fail |-> FALSE]

\* The history values of no history that has recorded.
\* @type: $fhist;
UnrecordedHistories == [h \in FlatHistories |-> Inactive]

\* The set of the states the configuration c holds.
\* @type: $fconf => Set(Str);
ConfSet(c) ==
    (IF c.s_asking THEN {"asking"} ELSE {})
    \cup (IF c.s_again THEN {"again"} ELSE {})
    \cup (IF c.s_pass THEN {"pass"} ELSE {})
    \cup (IF c.s_fail THEN {"fail"} ELSE {})

\* The configuration that holds the states of the set states, as
\* the document's conditions and blocks read it.
\* @type: Set(Str) => $fconf;
ConfRecord(states) == [s_asking |-> "asking" \in states,
                       s_again |-> "again" \in states,
                       s_pass |-> "pass" \in states,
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
DocStates == {"asking", "again", "pass", "fail"}

\* @type: Seq(Str);
DocOrder == <<"asking", "again", "pass", "fail">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |->
    CASE s \in {"pass", "fail"} -> "final"
      [] OTHER -> "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |-> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("asking", {<<"done", "invoke", "ask">>}, NoCond, <<"again">>, "states.asking.transitions[0]"),
    Transition("asking", {<<"error", "seam", "contract">>}, NoCond, <<"fail">>, NoContent),
    Transition("again", {<<"done", "invoke", "check">>}, "_event.data.result on done.invoke.check", <<"pass">>, NoContent),
    Transition("again", {<<"done", "invoke", "check">>}, NoCond, <<"fail">>, NoContent),
    Transition("again", {<<"error", "seam", "contract">>}, NoCond, <<"fail">>, NoContent),
    Initial(Root, <<"asking">>, NoContent)
>>

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |-> <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [got |-> FALSE]

\* @type: Str;
DocBindData == "datamodel"

\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

\* @type: $data => Bool;
DocDataOK(d) == d.got \in BOOLEAN

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_done_2einvoke_2eask", "Ev_done_2einvoke_2echeck",
                 "Ev_done_2estate_2eagain", "Ev_done_2estate_2easking",
                 "Ev_done_2estate_2efail", "Ev_done_2estate_2epass",
                 "Ev_error_2eexecution", "Ev_error_2eseam_2econtract"}

\* @type: Str -> Seq(Str);
DocEventName == [t \in DocEventTags |->
    CASE t = "Ev_done_2einvoke_2eask" -> <<"done", "invoke", "ask">>
      [] t = "Ev_done_2einvoke_2echeck" -> <<"done", "invoke", "check">>
      [] t = "Ev_done_2estate_2eagain" -> <<"done", "state", "again">>
      [] t = "Ev_done_2estate_2easking" -> <<"done", "state", "asking">>
      [] t = "Ev_done_2estate_2efail" -> <<"done", "state", "fail">>
      [] t = "Ev_done_2estate_2epass" -> <<"done", "state", "pass">>
      [] t = "Ev_error_2eexecution" -> <<"error", "execution">>
      [] t = "Ev_error_2eseam_2econtract" -> <<"error", "seam", "contract">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone == [s \in DocStates |->
    CASE s = "asking" -> Variant("Ev_done_2estate_2easking", UNIT)
      [] s = "again" -> Variant("Ev_done_2estate_2eagain", UNIT)
      [] s = "pass" -> Variant("Ev_done_2estate_2epass", UNIT)
      [] s = "fail" -> Variant("Ev_done_2estate_2efail", UNIT)
      [] OTHER -> DocNoEvent]

\* @type: Str -> Set(Str);
DocTakers == [t \in {} |-> {}]

\* @type: $event => Bool;
DocEventOK(e) == VariantTag(e) \in DocEventTags /\ (VariantTag(e) = "Ev_done_2einvoke_2eask" => (VariantGetUnsafe("Ev_done_2einvoke_2eask", e).result \in BOOLEAN)) /\ (VariantTag(e) = "Ev_done_2einvoke_2echeck" => (VariantGetUnsafe("Ev_done_2einvoke_2echeck", e).result \in BOOLEAN))

\* The document makes no call of the host.
\* @type: $call => Bool;
DocCallOK(c) == FALSE

\* @type: (Str, $data, $event, $fconf) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "_event.data.result on done.invoke.check" -> Holds(VariantGetOrElse("Ev_done_2einvoke_2echeck", event, [result |-> FALSE]).result)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, $fconf, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "datamodel" -> Unchanged([data EXCEPT !.got = FALSE])
      [] block = "states.asking.transitions[0]" -> Unchanged([data EXCEPT !.got = VariantGetOrElse("Ev_done_2einvoke_2eask", event, [result |-> FALSE]).result])
      [] OTHER -> Unchanged(data)

\* The seam `gate`, imported as `gate`: what its contract reads.
\* @type: {open: Bool};
DocSeamGateStateInitial == [open |-> TRUE]

\* Its states, and the states it starts in.
\* @type: Set({state: {open: Bool}});
DocSeamGateStates == [state: [open: BOOLEAN]]

\* @type: Set({state: {open: Bool}});
DocSeamGateStarts == [state: {DocSeamGateStateInitial}]

\* The call `ask` of `gate.pass` in the state `asking` (docs/adr/0170, the
\* amendment in order step 8, items 2 and 3): every outcome of the operation.
\* @type: Set({tag: Str, result: Bool, after: {state: {open: Bool}}});
DocInvoke1Outcomes == [tag: {"done"}, result: BOOLEAN, after: DocSeamGateStates]

\* Its preconditions the call does not check: the chart's obligation.
\* @type: ($services, {first: Bool}) => Bool;
DocInvoke1Kept(sv, p) == (sv.gate.state.open)

\* Its preconditions the call checks, and refuses where one does not hold.
\* @type: ($services, {first: Bool}) => Bool;
DocInvoke1Checked(sv, p) == (p.first)

\* An outcome the seam may give: within the frame each operation declares and
\* keeping them under the seam's guarantee where the chart kept the
\* preconditions; keeping those the call checks where it answers the result,
\* and breaking one where it answers their breach.
\* @type: ($services, {first: Bool}, {tag: Str, result: Bool, after: {state: {open: Bool}}}) => Bool;
DocInvoke1Ran(sv, p, o) == (SeamsKeepContracts /\ DocInvoke1Kept(sv, p)) => ((o.result = o.after.state.open) /\ (o.after.state.open = sv.gate.state.open))

\* The answer of an outcome: its event on the external queue, as the runtime
\* delivers it, and the seam in the state the outcome leaves it in.
\* @type: ($services, {first: Bool}, {tag: Str, result: Bool, after: {state: {open: Bool}}}) => $fanswer;
DocInvoke1Answer(sv, p, o) ==
    [intq |-> <<>>,
     extq |-> <<Variant("Ev_done_2einvoke_2eask", [result |-> o.result])>>,
     wait |-> <<>>,
     services |-> [sv EXCEPT !.gate = o.after],
     kept |-> DocInvoke1Kept(sv, p),
     cut |-> FALSE]

\* The answers of the call from the answers acc of the calls before it: an
\* outcome of each, or the refusal of a precondition the call checks.
\* @type: (Set($fanswer), {first: Bool}) => Set($fanswer);
DocInvoke1Called(acc, p) ==
    {AnswerAfter(q[1], DocInvoke1Answer(q[1].services, p, q[2])) :
        q \in {r \in acc \X DocInvoke1Outcomes : DocInvoke1Checked(r[1].services, p) /\ DocInvoke1Ran(r[1].services, p, r[2])}}
    \cup {AnswerAfter(a, [intq |-> <<>>, extq |-> <<Variant("Ev_error_2eseam_2econtract", UNIT)>>, wait |-> <<>>,
                         services |-> a.services, kept |-> FALSE, cut |-> FALSE]) :
        a \in {b \in acc : ~DocInvoke1Checked(b.services, p)}}

\* The call with its arguments computed: one that fails raises its error
\* and calls nothing.
\* @type: (Set($fanswer), $data, $event, $fconf) => Set($fanswer);
DocInvoke1After(acc, data, event, conf) == DocInvoke1Called(acc, [first |-> TRUE])

\* The call `check` of `gate.pass` in the state `again` (docs/adr/0170, the
\* amendment in order step 8, items 2 and 3): every outcome of the operation.
\* @type: Set({tag: Str, result: Bool, after: {state: {open: Bool}}});
DocInvoke2Outcomes == [tag: {"done"}, result: BOOLEAN, after: DocSeamGateStates]

\* Its preconditions the call does not check: the chart's obligation.
\* @type: ($services, {first: Bool}) => Bool;
DocInvoke2Kept(sv, p) == (sv.gate.state.open)

\* Its preconditions the call checks, and refuses where one does not hold.
\* @type: ($services, {first: Bool}) => Bool;
DocInvoke2Checked(sv, p) == (p.first)

\* An outcome the seam may give: within the frame each operation declares and
\* keeping them under the seam's guarantee where the chart kept the
\* preconditions; keeping those the call checks where it answers the result,
\* and breaking one where it answers their breach.
\* @type: ($services, {first: Bool}, {tag: Str, result: Bool, after: {state: {open: Bool}}}) => Bool;
DocInvoke2Ran(sv, p, o) == (SeamsKeepContracts /\ DocInvoke2Kept(sv, p)) => ((o.result = o.after.state.open) /\ (o.after.state.open = sv.gate.state.open))

\* The answer of an outcome: its event on the external queue, as the runtime
\* delivers it, and the seam in the state the outcome leaves it in.
\* @type: ($services, {first: Bool}, {tag: Str, result: Bool, after: {state: {open: Bool}}}) => $fanswer;
DocInvoke2Answer(sv, p, o) ==
    [intq |-> <<>>,
     extq |-> <<Variant("Ev_done_2einvoke_2echeck", [result |-> o.result])>>,
     wait |-> <<>>,
     services |-> [sv EXCEPT !.gate = o.after],
     kept |-> DocInvoke2Kept(sv, p),
     cut |-> FALSE]

\* The answers of the call from the answers acc of the calls before it: an
\* outcome of each, or the refusal of a precondition the call checks.
\* @type: (Set($fanswer), {first: Bool}) => Set($fanswer);
DocInvoke2Called(acc, p) ==
    {AnswerAfter(q[1], DocInvoke2Answer(q[1].services, p, q[2])) :
        q \in {r \in acc \X DocInvoke2Outcomes : DocInvoke2Checked(r[1].services, p) /\ DocInvoke2Ran(r[1].services, p, r[2])}}
    \cup {AnswerAfter(a, [intq |-> <<>>, extq |-> <<Variant("Ev_error_2eseam_2econtract", UNIT)>>, wait |-> <<>>,
                         services |-> a.services, kept |-> FALSE, cut |-> FALSE]) :
        a \in {b \in acc : ~DocInvoke2Checked(b.services, p)}}

\* The call with its arguments computed: one that fails raises its error
\* and calls nothing.
\* @type: (Set($fanswer), $data, $event, $fconf) => Set($fanswer);
DocInvoke2After(acc, data, event, conf) == DocInvoke2Called(acc, [first |-> data.got])

\* The calls of the state `state`, in document order, each from the answers
\* of the calls before it (AppendixD.tla's Invoked).
\* @type: (Str, Set($fanswer), $data, $event, $fconf) => Set($fanswer);
DocInvokeAfter(state, acc, data, event, conf) ==
    CASE state = "asking" -> DocInvoke1After(acc, data, event, conf)
      [] state = "again" -> DocInvoke2After(acc, data, event, conf)
      [] OTHER -> acc

\* @type: Set(Str);
DocInvokers == {"asking", "again"}

\* @type: Set($services);
DocServicesStart == [gate: DocSeamGateStarts]

\* Every state the seams the document calls may be in, which the type
\* invariant holds services to.
\* @type: Set($services);
DocServices == [gate: DocSeamGateStates]

\* @type: (Str, $data, $event, $fconf, $services) => Set($fanswer);
DocInvoke(state, data, event, conf, sv) == DocInvokeAfter(state, {NoAnswer(sv)}, data, event, conf)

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
    CASE s = "asking" -> <<1, 2>>
      [] s = "again" -> <<3, 4, 5>>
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
    [pick |-> <<0, 0, 0, 0>>, raise |-> <<>>, cut |-> FALSE]

\* AppendixD.tla's SelectTransitions.
\* @type: ($event, $fmachine) => $fselection;
SelectTransitions(e, m) ==
    LET ev_c3 == DocGuard("_event.data.result on done.invoke.check", m.data, m.event, m.conf)
        ev_f1 == IF m.conf.s_asking THEN (IF (VariantTag(e) \in {"Ev_done_2einvoke_2eask"}) THEN 1 ELSE (IF (VariantTag(e) \in {"Ev_error_2eseam_2econtract"}) THEN 2 ELSE 0)) ELSE 0
        ev_f2 == IF m.conf.s_again THEN (IF ((VariantTag(e) \in {"Ev_done_2einvoke_2echeck"}) /\ ev_c3.holds) THEN 3 ELSE (IF (VariantTag(e) \in {"Ev_done_2einvoke_2echeck"}) THEN 4 ELSE (IF (VariantTag(e) \in {"Ev_error_2eseam_2econtract"}) THEN 5 ELSE 0))) ELSE 0
        ev_d1_r == ((ev_f1 = 1) \/ (ev_f1 = 2))
        ev_d2_r == ((ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5))
        ev_k1_1 == ((ev_f1 = 1) \/ (ev_f1 = 2))
        ev_br == (m.conf.s_asking \/ m.conf.s_again \/ m.conf.s_pass \/ m.conf.s_fail)
        ev_x2_1 == (ev_d2_r /\ ev_d1_r /\ ev_br)
        ev_k2_2 == (((ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5)) /\ ~(RemoveConflicts /\ ev_k1_1 /\ ev_x2_1 /\ ((ev_f2 = 3) \/ (ev_f2 = 4) \/ (ev_f2 = 5)) /\ ((ev_f1 = 1) \/ (ev_f1 = 2))))
        ev_k2_1 == (ev_k1_1 /\ ~(RemoveConflicts /\ ev_k2_2 /\ ev_x2_1))
    IN  [pick |-> <<(IF ev_k2_1 THEN ev_f1 ELSE 0), (IF ev_k2_2 THEN ev_f2 ELSE 0), 0, 0>>, raise |-> (IF (m.conf.s_again /\ (VariantTag(e) \in {"Ev_done_2einvoke_2echeck"})) THEN ev_c3.raise ELSE <<>>), cut |-> (m.conf.s_again /\ (VariantTag(e) \in {"Ev_done_2einvoke_2echeck"}) /\ ev_c3.cut)]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0 \/ sel.pick[3] # 0 \/ sel.pick[4] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>) \o (IF sel.pick[3] # 0 THEN <<sel.pick[3]>> ELSE <<>>) \o (IF sel.pick[4] # 0 THEN <<sel.pick[4]>> ELSE <<>>)

\* The stage ms_xr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xr1(m, ms_ex3) ==
    IF ms_ex3 THEN [m EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xr2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr2(ms_ex2, ms_xr1) ==
    IF ms_ex2 THEN [ms_xr1 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1

\* The stage ms_xr3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr3(ms_ex1, ms_xr2) ==
    IF ms_ex1 THEN [ms_xr2 EXCEPT !.conf.s_again = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2

\* The stage ms_xr4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xr4(ms_ex0, ms_xr3) ==
    IF ms_ex0 THEN [ms_xr3 EXCEPT !.conf.s_asking = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr3

\* The stage ms_xo1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_xo1(m, ms_ex0) ==
    IF ms_ex0 THEN [m EXCEPT !.conf.s_asking = IF ExitOneByOne THEN FALSE ELSE @] ELSE m

\* The stage ms_xo2 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo2(ms_ex1, ms_xo1) ==
    IF ms_ex1 THEN [ms_xo1 EXCEPT !.conf.s_again = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1

\* The stage ms_xo3 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo3(ms_ex2, ms_xo2) ==
    IF ms_ex2 THEN [ms_xo2 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2

\* The stage ms_xo4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_xo4(ms_ex3, ms_xo3) ==
    IF ms_ex3 THEN [ms_xo3 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo3

\* The stage ms_left of Microstep.
\* @type: (Bool, Bool, Bool, Bool, $fmachine) => $fmachine;
Microstep_left(ms_ex0, ms_ex1, ms_ex2, ms_ex3, ms_exited) ==
    [ms_exited EXCEPT !.conf.s_asking = @ /\ ~ms_ex0, !.conf.s_again = @ /\ ~ms_ex1, !.conf.s_pass = @ /\ ~ms_ex2, !.conf.s_fail = @ /\ ~ms_ex3, !.inv = @ \ ((IF ms_ex0 THEN {"asking"} ELSE {}) \cup (IF ms_ex1 THEN {"again"} ELSE {}))]

\* The stage ms_c1 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_c1(sel, ms_left) ==
    IF sel.pick[1] = 1 THEN RunBlock("states.asking.transitions[0]", ms_left) ELSE ms_left

\* The stage ms_nd2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd2(sel, ms_fired) ==
    LET ms_nd2a == [ms_fired EXCEPT !.conf.s_again = TRUE, !.inv = @ \cup {"again"}]
    IN  IF (sel.pick[1] = 1) THEN ms_nd2a ELSE ms_fired

\* The stage ms_nd3 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nd3(sel, ms_nd2) ==
    LET ms_nd3a == [ms_nd2 EXCEPT !.conf.s_pass = TRUE]
        ms_nd3e == [ms_nd3a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[2] = 3) THEN ms_nd3e ELSE ms_nd2

\* The stage ms_nd4 of Microstep.
\* @type: (Bool, $fmachine) => $fmachine;
Microstep_nd4(ms_fr3, ms_nd3) ==
    LET ms_nd4a == [ms_nd3 EXCEPT !.conf.s_fail = TRUE]
        ms_nd4e == [ms_nd4a EXCEPT !.phase = "exit"]
    IN  IF ms_fr3 THEN ms_nd4e ELSE ms_nd3

\* The stage ms_nr1 of Microstep.
\* @type: ($fmachine, Bool) => $fmachine;
Microstep_nr1(ms_fired, ms_fr3) ==
    LET ms_nr1a == [ms_fired EXCEPT !.conf.s_fail = TRUE]
        ms_nr1e == [ms_nr1a EXCEPT !.phase = "exit"]
    IN  IF ms_fr3 THEN ms_nr1e ELSE ms_fired

\* The stage ms_nr2 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr2(sel, ms_nr1) ==
    LET ms_nr2a == [ms_nr1 EXCEPT !.conf.s_pass = TRUE]
        ms_nr2e == [ms_nr2a EXCEPT !.phase = "exit"]
    IN  IF (sel.pick[2] = 3) THEN ms_nr2e ELSE ms_nr1

\* The stage ms_nr3 of Microstep.
\* @type: ($fselection, $fmachine) => $fmachine;
Microstep_nr3(sel, ms_nr2) ==
    LET ms_nr3a == [ms_nr2 EXCEPT !.conf.s_again = TRUE, !.inv = @ \cup {"again"}]
    IN  IF (sel.pick[1] = 1) THEN ms_nr3a ELSE ms_nr2

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_d1_r == ((sel.pick[1] = 1) \/ (sel.pick[1] = 2))
        ms_d2_r == ((sel.pick[2] = 3) \/ (sel.pick[2] = 4) \/ (sel.pick[2] = 5))
        ms_ex0 == (m.conf.s_asking /\ (ms_d1_r \/ ms_d2_r))
        ms_ex1 == (m.conf.s_again /\ (ms_d1_r \/ ms_d2_r))
        ms_ex2 == (m.conf.s_pass /\ (ms_d1_r \/ ms_d2_r))
        ms_ex3 == (m.conf.s_fail /\ (ms_d1_r \/ ms_d2_r))
        ms_xr1 == Microstep_xr1(m, ms_ex3)
        ms_xr2 == Microstep_xr2(ms_ex2, ms_xr1)
        ms_xr3 == Microstep_xr3(ms_ex1, ms_xr2)
        ms_xr4 == Microstep_xr4(ms_ex0, ms_xr3)
        ms_xo1 == Microstep_xo1(m, ms_ex0)
        ms_xo2 == Microstep_xo2(ms_ex1, ms_xo1)
        ms_xo3 == Microstep_xo3(ms_ex2, ms_xo2)
        ms_xo4 == Microstep_xo4(ms_ex3, ms_xo3)
        ms_exited == IF ExitOrder THEN ms_xr4 ELSE ms_xo4
        ms_left == Microstep_left(ms_ex0, ms_ex1, ms_ex2, ms_ex3, ms_exited)
        \* @type: Seq(Str);
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex3 THEN <<"fail">> ELSE <<>>) \o (IF ms_ex2 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex1 THEN <<"again">> ELSE <<>>) \o (IF ms_ex0 THEN <<"asking">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"asking">> ELSE <<>>) \o (IF ms_ex1 THEN <<"again">> ELSE <<>>) \o (IF ms_ex2 THEN <<"pass">> ELSE <<>>) \o (IF ms_ex3 THEN <<"fail">> ELSE <<>>)
        ms_c1 == Microstep_c1(sel, ms_left)
        ms_fired == ms_c1
        ms_fr3 == ((sel.pick[1] = 2) \/ (sel.pick[2] = 4) \/ (sel.pick[2] = 5))
        ms_nd2 == Microstep_nd2(sel, ms_fired)
        ms_nd3 == Microstep_nd3(sel, ms_nd2)
        ms_nd4 == Microstep_nd4(ms_fr3, ms_nd3)
        ms_nr1 == Microstep_nr1(ms_fired, ms_fr3)
        ms_nr2 == Microstep_nr2(sel, ms_nr1)
        ms_nr3 == Microstep_nr3(sel, ms_nr2)
        ms_entered == IF EntryOrder THEN ms_nd4 ELSE ms_nr3
        \* @type: Seq(Str);
        ms_entrySeq == IF EntryOrder THEN (IF (sel.pick[1] = 1) THEN <<"again">> ELSE <<>>) \o (IF (sel.pick[2] = 3) THEN <<"pass">> ELSE <<>>) \o (IF ms_fr3 THEN <<"fail">> ELSE <<>>) ELSE (IF ms_fr3 THEN <<"fail">> ELSE <<>>) \o (IF (sel.pick[2] = 3) THEN <<"pass">> ELSE <<>>) \o (IF (sel.pick[1] = 1) THEN <<"again">> ELSE <<>>)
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
    LET st_nd1a == [st_bound EXCEPT !.conf.s_asking = TRUE, !.inv = @ \cup {"asking"}]
    IN  st_nd1a

\* The stage st_nr4 of StartFrom.
\* @type: $fmachine => $fmachine;
StartFrom_nr4(st_bound) ==
    LET st_nr4a == [st_bound EXCEPT !.conf.s_asking = TRUE, !.inv = @ \cup {"asking"}]
    IN  st_nr4a

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_bound == RunBlock("datamodel", st_b)
        st_nd1 == StartFrom_nd1(st_bound)
        st_nr4 == StartFrom_nr4(st_bound)
        st_entered == IF EntryOrder THEN st_nd1 ELSE st_nr4
        \* @type: Seq(Str);
        st_entrySeq == <<"asking">>
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<6>>, !.entered = st_entrySeq,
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
    IF active.s_again THEN [sp_xr2 EXCEPT !.conf.s_again = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2

\* The stage sp_xr4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xr4(sp_xr3) ==
    IF active.s_asking THEN [sp_xr3 EXCEPT !.conf.s_asking = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr3

\* The stage sp_xo1 of StopResult.
\* @type: $fmachine;
StopResult_xo1 ==
    IF active.s_asking THEN [Machine EXCEPT !.conf.s_asking = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine

\* The stage sp_xo2 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo2(sp_xo1) ==
    IF active.s_again THEN [sp_xo1 EXCEPT !.conf.s_again = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1

\* The stage sp_xo3 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo3(sp_xo2) ==
    IF active.s_pass THEN [sp_xo2 EXCEPT !.conf.s_pass = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2

\* The stage sp_xo4 of StopResult.
\* @type: $fmachine => $fmachine;
StopResult_xo4(sp_xo3) ==
    IF active.s_fail THEN [sp_xo3 EXCEPT !.conf.s_fail = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo3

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
        sp_seq == IF ExitOrder THEN (IF active.s_fail THEN <<"fail">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_again THEN <<"again">> ELSE <<>>) \o (IF active.s_asking THEN <<"asking">> ELSE <<>>) ELSE (IF active.s_asking THEN <<"asking">> ELSE <<>>) \o (IF active.s_again THEN <<"again">> ELSE <<>>) \o (IF active.s_pass THEN <<"pass">> ELSE <<>>) \o (IF active.s_fail THEN <<"fail">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = Inactive, !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == IF active.s_pass THEN "pass" ELSE IF active.s_fail THEN "fail" ELSE None

\* AppendixD.tla's CanInvoke.
\* @type: Bool;
CanInvoke == phase = "loop" /\ invoking # {} /\ MacrostepDone(Machine)

\* The stage ia_1 of InvokeAnswers.
\* @type: Set($fanswer);
InvokeAnswers_1 ==
    IF "asking" \in invoking
                 THEN DocInvokeAfter("asking", {NoAnswer(services)}, datamodel, currentEvent, active)
                 ELSE {NoAnswer(services)}

\* The stage ia_2 of InvokeAnswers.
\* @type: Set($fanswer) => Set($fanswer);
InvokeAnswers_2(ia_1) ==
    IF "again" \in invoking
                 THEN DocInvokeAfter("again", ia_1, datamodel, currentEvent, active)
                 ELSE ia_1

\* AppendixD.tla's InvokeAnswers.
\* @type: Set($fanswer);
InvokeAnswers ==
    LET ia_1 == InvokeAnswers_1
        ia_2 == InvokeAnswers_2(ia_1)
    IN  ia_2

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
    (active.s_asking \/ active.s_again \/ active.s_pass \/ active.s_fail) => (IF active.s_asking THEN 1 ELSE 0) + (IF active.s_again THEN 1 ELSE 0) + (IF active.s_pass THEN 1 ELSE 0) + (IF active.s_fail THEN 1 ELSE 0) = 1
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
FlatConfigurations == [s_asking: BOOLEAN, s_again: BOOLEAN, s_pass: BOOLEAN,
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
