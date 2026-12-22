------------------------- MODULE ExitMomentFlat -------------------------
(***************************************************************************)
(* The document of ExitMoment.tla as the tables of AppendixD.tla and       *)
(* Appendix D evaluated over them ahead of the checker (docs/adr/0156,     *)
(* D17), written by hand as `sce-codegen model --flat` writes a document's *)
(* flat module, since the generator translates neither In() nor            *)
(* _event.data yet. Each operator after the tables is AppendixD.tla's of   *)
(* the same name with what the tables fix computed (a partial evaluation;  *)
(* Jones, Gomard and Sestoft 1993): the configuration is the               *)
(* characteristic function active, and a selection picks a row or 0 for    *)
(* each atomic state in document order, c and then q. ExitMoment.tla       *)
(* instantiates AppendixD.tla over the same tables and checks that every   *)
(* step of this module is Appendix D's (Refines), so a slip of the hand    *)
(* here is a red run of that module, never a step taken on trust.          *)
(*                                                                         *)
(* go, the one row (row 1, written in p), is selected from c: its domain   *)
(* is the <scxml> element, so it exits q, c and p where each is active,    *)
(* children first, and enters q. Each state exited leaves the              *)
(* configuration right after its own <onexit> where ExitOneByOne holds,    *)
(* which is what p's <onexit> reads of c.                                  *)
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
  @typeAlias: services = Str -> Int;
*)
DocTypes == TRUE

(*
  @typeAlias: fmachine = {conf: Str -> Bool, hist: Str -> (Str -> Bool), data: $data,
                          intq: Seq($event), extq: Seq($event), delayed: Seq($pending),
                          armed: Seq($pending), event: $event, phase: Str, calls: Seq($call),
                          cut: Bool, made: Seq($made), inv: Set(Str)};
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
    ExitOneByOne,
    \* @type: Bool;
    EntryUpToActive,
    \* @type: Bool;
    HistoryEntryInactive,
    \* @type: Bool;
    CallsComplete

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
    \* @type: Seq($pending);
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
FlatStates == {"p", "c", "q"}

\* @type: Set(Str);
FlatHistories == {}

\* The refinement mapping to AppendixD.tla's variables: the configuration
\* and the history values as the sets their characteristic functions are.
\* @type: Set(Str);
configuration == {s \in FlatStates : active[s]}

\* @type: Str -> Set(Str);
historyValue == [h \in FlatHistories |-> {s \in FlatStates : recorded[h][s]}]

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
\* @type: (Str, $data, $event, Str -> Bool) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) == Holds(FALSE)

\* The <onexit> of p reads In('c') in the configuration it is handed, as the
\* characteristic function of the states active, and _event.data.n in the
\* event it is handed, as they are when it runs.
\* @type: (Str, $data, $event, Str -> Bool, Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "onentry p" -> Raised(data, Variant("Ev_go", [n |-> 7]))
      [] block = "onexit c" -> Unchanged([data EXCEPT !.wrote = 1])
      [] block = "onexit p" ->
             Unchanged([data EXCEPT !.cAtExit = conf["c"],
                                    !.n = VariantGetOrElse("Ev_go", event, [n |-> 0]).n])
      [] OTHER -> Unchanged(data)

\* The document invokes no seam.
\* @type: Set(Str);
DocInvokers == {}

\* @type: Set($services);
DocServicesStart == {[v \in {} |-> 0]}

\* No state takes a journal (docs/adr/0243, D5).
\* @type: Str -> Set(Str);
DocTakers == [t \in {} |-> {}]

\* The document reads no value the deployment supplies and no input.
\* @type: (Bool, $data) => Set($data);
DocSample(start, d) == {d}

\* @type: (Str, $data, $event, Str -> Bool, $services) => Set($fanswer);
DocInvoke(state, data, event, conf, sv) == {}

\* The rows written in each state, in document order (AppendixD.tla's
\* TransitionsOf), which a trace names a row by.
\* @type: Str => Seq(Int);
TransitionsOf(s) ==
    CASE s = "p" -> <<1>>
      [] OTHER -> <<>>

\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).
\* @type: Set(<<Str, Str>>);
DescendantPairs == {<<"c", "p">>}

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
Unstarted == [conf |-> [s \in FlatStates |-> FALSE],
              hist |-> [h \in FlatHistories |-> [s \in FlatStates |-> FALSE]],
              data |-> DocData0, intq |-> <<>>, extq |-> <<>>, delayed |-> <<>>,
              armed |-> <<>>, event |-> DocNoEvent, phase |-> "start", calls |-> <<>>, cut |-> FALSE,
              made |-> <<>>, inv |-> {}]

\* @type: $fmachine => $fmachine;
Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]

\* AppendixD.tla's RunBlock, of a block the document writes.
\* @type: (Str, $fmachine) => $fmachine;
RunBlock(b, m) ==
    LET blockEffect == DocExecute(b, m.data, m.event, m.conf, m.delayed)
    IN  [m EXCEPT !.data = blockEffect.data, !.intq = @ \o blockEffect.raise,
                  !.extq = @ \o blockEffect.send,
                  !.delayed = Timed(@, blockEffect.timers, m.armed),
                  !.calls = @ \o blockEffect.call, !.cut = @ \/ blockEffect.cut,
                  !.made = @ \o TimedMade(m.delayed, blockEffect.timers, m.armed)]

\* AppendixD.tla's SelectEventlessTransitions.
\* @type: $fmachine => $fselection;
SelectEventlessTransitions(m) ==
    [pick |-> <<0, 0>>, raise |-> <<>>, cut |-> FALSE]

\* AppendixD.tla's SelectTransitions.
\* @type: ($event, $fmachine) => $fselection;
SelectTransitions(e, m) ==
    LET ev_f1 == IF m.conf["c"] THEN (IF (VariantTag(e) \in {"Ev_go"}) THEN 1 ELSE 0) ELSE 0
    IN  [pick |-> <<(IF (ev_f1 = 1) THEN ev_f1 ELSE 0), 0>>, raise |-> <<>>, cut |-> FALSE]

\* The selection takes a row.
\* @type: $fselection => Bool;
Fires(sel) == sel.pick[1] # 0 \/ sel.pick[2] # 0

\* The rows the selection takes, in the order taken.
\* @type: $fselection => Seq(Int);
Fired(sel) == (IF sel.pick[1] # 0 THEN <<sel.pick[1]>> ELSE <<>>) \o (IF sel.pick[2] # 0 THEN <<sel.pick[2]>> ELSE <<>>)

\* AppendixD.tla's Microstep.
\* @type: ($fselection, $fmachine) => $fresult;
Microstep(sel, m) ==
    LET ms_ex0 == (m.conf["p"] /\ (sel.pick[1] = 1))
        ms_ex1 == (m.conf["c"] /\ (sel.pick[1] = 1))
        ms_ex2 == (m.conf["q"] /\ (sel.pick[1] = 1))
        ms_xr1 == IF ms_ex2 THEN [m EXCEPT !.conf["q"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE m
        ms_xr2 == IF ms_ex1 THEN [RunBlock("onexit c", ms_xr1) EXCEPT !.conf["c"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr1
        ms_xr3 == IF ms_ex0 THEN [RunBlock("onexit p", ms_xr2) EXCEPT !.conf["p"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xr2
        ms_xo1 == IF ms_ex0 THEN [RunBlock("onexit p", m) EXCEPT !.conf["p"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE m
        ms_xo2 == IF ms_ex1 THEN [RunBlock("onexit c", ms_xo1) EXCEPT !.conf["c"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo1
        ms_xo3 == IF ms_ex2 THEN [ms_xo2 EXCEPT !.conf["q"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE ms_xo2
        ms_exited == IF ExitOrder THEN ms_xr3 ELSE ms_xo3
        ms_left == [ms_exited EXCEPT !.conf["p"] = @ /\ ~ms_ex0, !.conf["c"] = @ /\ ~ms_ex1, !.conf["q"] = @ /\ ~ms_ex2]
        ms_exitSeq == IF ExitOrder THEN (IF ms_ex2 THEN <<"q">> ELSE <<>>) \o (IF ms_ex1 THEN <<"c">> ELSE <<>>) \o (IF ms_ex0 THEN <<"p">> ELSE <<>>) ELSE (IF ms_ex0 THEN <<"p">> ELSE <<>>) \o (IF ms_ex1 THEN <<"c">> ELSE <<>>) \o (IF ms_ex2 THEN <<"q">> ELSE <<>>)
        ms_fired == ms_left
        ms_nd3a == [ms_fired EXCEPT !.conf["q"] = TRUE]
        ms_nd3 == IF (sel.pick[1] = 1) THEN ms_nd3a ELSE ms_fired
        ms_nr1a == [ms_fired EXCEPT !.conf["q"] = TRUE]
        ms_nr1 == IF (sel.pick[1] = 1) THEN ms_nr1a ELSE ms_fired
        ms_entered == IF EntryOrder THEN ms_nd3 ELSE ms_nr1
        ms_entrySeq == (IF (sel.pick[1] = 1) THEN <<"q">> ELSE <<>>)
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
Settled == phase = "loop" /\ MacrostepDone(Machine) /\ invoking = {} /\ externalQueue = <<>>

\* AppendixD.tla's TurnOpened.
\* @type: Set($data);
TurnOpened == IF Settled THEN DocSample(FALSE, datamodel) ELSE {datamodel}

\* AppendixD.tla's NotCancelled: no call of the document waits, so none is
\* held.
\* @type: (Seq($fawaited), Seq(Str)) => Seq($fawaited);
NotCancelled(nc_aw, nc_exited) == nc_aw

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

\* AppendixD.tla's StartFrom.
\* @type: $fmachine => $fresult;
StartFrom(m) ==
    LET st_b == [m EXCEPT !.phase = "loop"]
        st_nd1a == [st_b EXCEPT !.conf["p"] = TRUE]
        st_nd1b == RunBlock("onentry p", st_nd1a)
        st_nd1 == st_nd1b
        st_nd2a == [st_nd1 EXCEPT !.conf["c"] = TRUE]
        st_nd2 == st_nd2a
        st_nr2a == [st_b EXCEPT !.conf["c"] = TRUE]
        st_nr2 == st_nr2a
        st_nr3a == [st_nr2 EXCEPT !.conf["p"] = TRUE]
        st_nr3b == RunBlock("onentry p", st_nr3a)
        st_nr3 == st_nr3b
        st_entered == IF EntryOrder THEN st_nd2 ELSE st_nr3
        st_entrySeq == IF EntryOrder THEN <<"p">> \o <<"c">> ELSE <<"c">> \o <<"p">>
    IN  [m |-> st_entered,
        told |-> [NoTold EXCEPT !.fired = <<3>>, !.entered = st_entrySeq,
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
    /\ RunToCompletion => (MacrostepDone(Machine) /\ invoking = {})
\* @type: $fresult;
ExternalResult == TakeEvent([Machine EXCEPT !.extq = Tail(@), !.event = Head(externalQueue)])

\* @type: Bool;
CanStop == phase = "exit"

\* AppendixD.tla's StopResult.
\* @type: $fresult;
StopResult ==
    LET sp_xr1 == IF active["q"] THEN [Machine EXCEPT !.conf["q"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine
        sp_xr2 == IF active["c"] THEN [RunBlock("onexit c", sp_xr1) EXCEPT !.conf["c"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr1
        sp_xr3 == IF active["p"] THEN [RunBlock("onexit p", sp_xr2) EXCEPT !.conf["p"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xr2
        sp_xo1 == IF active["p"] THEN [RunBlock("onexit p", Machine) EXCEPT !.conf["p"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE Machine
        sp_xo2 == IF active["c"] THEN [RunBlock("onexit c", sp_xo1) EXCEPT !.conf["c"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo1
        sp_xo3 == IF active["q"] THEN [sp_xo2 EXCEPT !.conf["q"] = IF ExitOneByOne THEN FALSE ELSE @] ELSE sp_xo2
        sp_stopped == IF ExitOrder THEN sp_xr3 ELSE sp_xo3
        sp_seq == IF ExitOrder THEN (IF active["q"] THEN <<"q">> ELSE <<>>) \o (IF active["c"] THEN <<"c">> ELSE <<>>) \o (IF active["p"] THEN <<"p">> ELSE <<>>) ELSE (IF active["p"] THEN <<"p">> ELSE <<>>) \o (IF active["c"] THEN <<"c">> ELSE <<>>) \o (IF active["q"] THEN <<"q">> ELSE <<>>)
    IN  [m |-> [sp_stopped EXCEPT !.conf = [s \in FlatStates |-> FALSE], !.phase = "end", !.inv = {}],
        told |-> [NoTold EXCEPT !.exited = sp_seq, !.called = sp_stopped.calls]]

\* AppendixD.tla's StopOutcome: the first top-level final state active.
\* @type: Str;
StopOutcome == None

\* AppendixD.tla's NoAnswer.
\* @type: $services => $fanswer;
NoAnswer(sv) == [intq |-> <<>>, extq |-> <<>>, wait |-> <<>>, services |-> sv, kept |-> TRUE, cut |-> FALSE]

\* AppendixD.tla's CanInvoke.
\* @type: Bool;
CanInvoke == phase = "loop" /\ invoking # {} /\ MacrostepDone(Machine)

\* AppendixD.tla's InvokeAnswers: no state of the document invokes, so the
\* calls answer nothing.
\* @type: Set($fanswer);
InvokeAnswers == {NoAnswer(services)}

\* A computation of the calls is Beyond.
\* @type: Bool;
InvokeCut == \E a \in InvokeAnswers : a.cut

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

\* AppendixD.tla's Call.
\* @type: Bool;
Call ==
    /\ CanInvoke
    /\ ~CutInLoop
    /\ \E a \in InvokeAnswers :
           /\ internalQueue' = internalQueue \o a.intq
           /\ externalQueue' = externalQueue \o a.extq
           /\ awaited' = awaited \o a.wait
           /\ services' = a.services
    /\ invoking' = {}
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, datamodel, delayed, currentEvent, phase, arrived,
                   outcome>>

\* AppendixD.tla's Due.
\* @type: Int => Bool;
Due(i) ==
    /\ phase = "loop"
    /\ ArriveSettled => Settled
    /\ delayed[i].internal => (MacrostepDone(Machine) /\ invoking = {})
    /\ internalQueue' = IF delayed[i].internal THEN Append(internalQueue, delayed[i].event)
                        ELSE internalQueue
    /\ externalQueue' = IF delayed[i].internal THEN externalQueue
                        ELSE Append(externalQueue, delayed[i].event)
    /\ delayed' = SubSeq(delayed, 1, i - 1) \o SubSeq(delayed, i + 1, Len(delayed))
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, currentEvent, phase, arrived, outcome, invoking,
                   services, awaited>>

\* AppendixD.tla's Handed.
\* @type: $event => Bool;
Handed(e) ==
    VariantTag(e) \in DOMAIN DocTakers => DocTakers[VariantTag(e)] \cap configuration # {}

\* AppendixD.tla's Arrive.
\* @type: $event => Bool;
Arrive(e) ==
    /\ phase = "loop"
    /\ Handed(e)
    /\ IF ArriveSettled THEN Settled ELSE arrived < MaxOutside
    /\ externalQueue' = Append(externalQueue, e)
    /\ arrived' = IF ArriveSettled THEN arrived ELSE arrived + 1
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, internalQueue, delayed,
                   currentEvent, phase, outcome, invoking, services, awaited>>

\* AppendixD.tla's CompleteReady.
\* @type: Bool;
CompleteReady == phase = "loop" /\ (ArriveSettled => Settled)

\* AppendixD.tla's Complete.
\* @type: Int => Bool;
Complete(i) ==
    /\ CallsComplete
    /\ CompleteReady
    /\ externalQueue' = externalQueue \o awaited[i].events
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
Completes == \E i \in DOMAIN awaited : Complete(i)

\* @type: Bool;
Step == Start \/ Macrostep \/ External \/ Stop

\* @type: Bool;
Next ==
    \/ Step
    \/ Call
    \/ \E i \in DOMAIN delayed : Due(i)
    \/ \E e \in Outside : Arrive(e)
    \/ Completes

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

\* AppendixD.tla's LegalConfiguration, of the configuration active holds.
\* @type: Bool;
OneChildOfScxml ==
    (active["p"] \/ active["c"] \/ active["q"]) => (IF active["p"] THEN 1 ELSE 0) + (IF active["q"] THEN 1 ELSE 0) = 1
\* @type: Bool;
OneChildOfCompound ==
    /\ active["p"] => (IF active["c"] THEN 1 ELSE 0) = 1
\* @type: Bool;
EveryChildOfParallel == TRUE
\* @type: Bool;
AncestorsClosed ==
    /\ active["c"] => active["p"]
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

\* Once go has been taken, p's <onexit> read the moment it ran in: c already
\* gone from the configuration, c's write done, and go's data.
\* @type: Bool;
MomentRead ==
    "q" \in configuration =>
        /\ ~datamodel.cAtExit
        /\ datamodel.n = 7
        /\ datamodel.wrote = 1
=============================================================================
