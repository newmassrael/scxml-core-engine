---------------------------- MODULE TimedLease ----------------------------
(***************************************************************************)
(* A lease kept alive by a heartbeat, written by hand (docs/adr/0115, D15) *)
(* as `sce-codegen model` writes a document's module, over Appendix D with *)
(* a clock (AppendixDTimed.tla):                                           *)
(*                                                                         *)
(*   <scxml initial="open">                                                *)
(*     <state id="open">                                                   *)
(*       <onentry>                                                         *)
(*         <send event="beat" id="b" delay="1s"/>                          *)
(*         <send event="lease" id="l" delay="3s"/>                         *)
(*       </onentry>                                                        *)
(*       <transition event="beat">                                         *)
(*         <cancel sendid="l"/>                                            *)
(*         <send event="lease" id="l" delay="3s"/>                         *)
(*         <send event="beat" id="b" delay="1s"/>                          *)
(*       </transition>                                                     *)
(*       <transition event="lease" target="lost"/>                         *)
(*     </state>                                                            *)
(*     <final id="lost"/>                                                  *)
(*   </scxml>                                                              *)
(*                                                                         *)
(* Each beat cancels the lease and arms it again 3s on, and the next beat  *)
(* 1s on, so the lease never comes due and the session is never lost       *)
(* (NeverLost), with a tick a second. That holds by time alone: in the     *)
(* untimed module a send is due at any moment after it is made, and the    *)
(* lease comes due first (TimedLease_untimed.cfg). Each part of the clock  *)
(* taken out loses the session too: time passing while a beat waits to be  *)
(* taken runs the lease out; a send due before its time is the lease at    *)
(* once; and ticks past a beat that is due run the lease out before the    *)
(* beat is taken. With every part in, the timed module refines the untimed *)
(* one (Refines): forget left, and each step is Appendix D's, with the     *)
(* fairness Appendix D's sends are owed.                                   *)
(***************************************************************************)
EXTENDS DocumentTables, Effects

(*
  @typeAlias: data = {seen: Int};
  @typeAlias: event =
          Ev_(UNIT)
        | Ev_beat(UNIT)
        | Ev_done_2estate_2elost(UNIT)
        | Ev_done_2estate_2eopen(UNIT)
        | Ev_lease(UNIT);
  @typeAlias: call =
          Str;
  @typeAlias: services = Str -> Int;
*)
TimedLeaseTypes == TRUE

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
    CallsComplete,
    \* the milliseconds of one tick
    \* @type: Int;
    DelayUnit,
    \* the most ticks a send may wait
    \* @type: Int;
    Horizon,
    \* the marks a send pending may hold
    \* @type: Set(Int);
    Marks,
    \* @type: Bool;
    TickSettled,
    \* @type: Bool;
    DueAtZero,
    \* @type: Bool;
    TickBounded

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
    \* @type: Seq($pending);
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
    outcome,
    \* @type: Set(Str);
    invoking,
    \* @type: $services;
    services,
    \* @type: Seq({state: Str, events: Seq($event)});
    awaited,
    \* @type: Int -> Int;
    left

\* @type: Set(Str);
DocStates == {"open", "lost"}

\* @type: Seq(Str);
DocOrder == <<"open", "lost">>

\* @type: Str -> Str;
DocKind == [s \in DocStates |-> IF s = "lost" THEN "final" ELSE "state"]

\* @type: Str -> Str;
DocParent == [s \in DocStates |-> Root]

\* @type: Str -> Str;
DocHistoryType == [h \in {} |-> "shallow"]

\* @type: Seq($row);
DocTransitions == <<
    Transition("open", {<<"beat">>}, NoCond, <<>>, "states.open.transitions[0]"),
    Transition("open", {<<"lease">>}, NoCond, <<"lost">>, NoContent),
    Initial(Root, <<"open">>, NoContent)
>>

\* @type: Str -> Seq(Str);
DocOnEntry == [s \in DocStates |-> IF s = "open" THEN <<"onentry open">> ELSE <<>>]

\* @type: Str -> Seq(Str);
DocOnExit == [s \in DocStates |-> <<>>]

\* @type: $data;
DocData0 == [seen |-> 0]

\* @type: Str;
DocBindData == NoContent

\* @type: Set(Str);
DocEventTags == {"Ev_", "Ev_beat", "Ev_done_2estate_2elost", "Ev_done_2estate_2eopen",
                 "Ev_lease"}

\* @type: Str -> Seq(Str);
DocEventName ==
    [t \in DocEventTags |->
    CASE t = "Ev_beat" -> <<"beat">>
      [] t = "Ev_done_2estate_2elost" -> <<"done", "state", "lost">>
      [] t = "Ev_done_2estate_2eopen" -> <<"done", "state", "open">>
      [] t = "Ev_lease" -> <<"lease">>
      [] OTHER -> <<>>]

\* @type: $event;
DocNoEvent == Variant("Ev_", UNIT)

\* @type: Str -> $event;
DocDone ==
    [s \in DocStates |->
    IF s = "open" THEN Variant("Ev_done_2estate_2eopen", UNIT)
    ELSE Variant("Ev_done_2estate_2elost", UNIT)]

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* The ids "b" and "l", as code points.
BeatId == <<98>>
LeaseId == <<108>>

\* The sends of the beat and of the lease, with their delays "1s" and "3s"
\* as code points.
\* @type: $timer;
BeatSent == Variant("Delay", [event |-> Variant("Ev_beat", UNIT), id |-> Present(BeatId),
                              delay |-> <<49, 115>>])
\* @type: $timer;
LeaseSent == Variant("Delay", [event |-> Variant("Ev_lease", UNIT), id |-> Present(LeaseId),
                               delay |-> <<51, 115>>])

\* No transition of the document has a condition.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) == Holds(FALSE)

\* The <onentry> of open sends the beat and then the lease; a beat cancels
\* the lease, then sends the lease and the beat again.
\* @type: (Str, $data, $event, Set(Str), Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf, pending) ==
    CASE block = "onentry open" -> Effect(data, <<>>, <<>>, <<BeatSent, LeaseSent>>, <<>>)
      [] block = "states.open.transitions[0]" ->
             Effect(data, <<>>, <<>>, <<Variant("Cancel", LeaseId), LeaseSent, BeatSent>>, <<>>)
      [] OTHER -> Unchanged(data)

\* The document calls no seam.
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

\* @type: (Str, $data, $event, Set(Str), $services) => Set({intq: Seq($event), extq: Seq($event), wait: Seq({state: Str, events: Seq($event)}), services: $services, kept: Bool, cut: Bool});
DocInvoke(state, data, event, conf, sv) == {}

\* Appendix D with a clock over the tables.
Lease == INSTANCE AppendixDTimed WITH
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
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure,
    Invokers <- DocInvokers,
    ServicesStart <- DocServicesStart,
    Takers <- DocTakers,
    Guard <- DocGuard,
    Execute <- DocExecute,
    Invoke <- DocInvoke,
    Sample <- DocSample

ASSUME Lease!TablesHold

\* The timed module with every fairness it owes.
LiveSpec == Lease!TimedLiveSpec

\* The timed module without the fairness of the clock: time may stop while a
\* send waits.
ClockUnfairSpec == Lease!TimedSpec /\ Lease!InterpreterFair /\ Lease!DueFair

\* The timed module without the fairness of a send that is due: it may never
\* come, and time stops before the next.
DueUnfairSpec == Lease!TimedSpec /\ Lease!InterpreterFair /\ Lease!TickFair

\* The untimed module, which keeps no time: a send is due at any moment after
\* it is made.
UntimedSpec ==
    /\ Lease!Init
    /\ left = Lease!NothingLeft
    /\ [][Lease!Next /\ UNCHANGED left]_<<Lease!vars, left>>
    /\ Lease!UntimedFair

\* The session is never lost: the lease never comes due.
NeverLost == "lost" \notin configuration

\* No step makes a send the clock cannot count.
OnClock == Lease!OnClock

\* Every send pending holds a mark its fairness names.
MarksHeld == Lease!MarksHeld

\* The timed module refines the untimed one: forget left, and each step is
\* Appendix D's, with the fairness its sends are owed.
Refines == Lease!Spec /\ Lease!UntimedFair

\* While a send waits, a tick comes.
TimePasses == Lease!TimePasses
=============================================================================
