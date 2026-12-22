---- MODULE AppendixDTimed ----
(***************************************************************************)
(* Appendix D (AppendixD.tla) with a clock (docs/adr/0115, D15): the timed *)
(* module of a document's model, written once over the tables of one       *)
(* document, as Appendix D is. The clock is Clock.tla's, digital, beside   *)
(* Appendix D's steps: each send pending holds the whole number of ticks   *)
(* left before it is due, in left, by its mark, and each step gives the    *)
(* sends it made the ticks of their delays. A step that would make a send  *)
(* of a delay the clock cannot count is not taken (OffClockHere), as one   *)
(* past TLC's range is not (CutHere). Time passes by Tick, only when the   *)
(* clock allows it (TickSettled, TickBounded), and a send comes due only   *)
(* when it does (DueAtZero).                                               *)
(*                                                                         *)
(* What this module refines is Appendix D: forget left, and each step is   *)
(* one of Appendix D's, a tick one that changes nothing of it. Its         *)
(* fairness (UntimedFair), that the interpreter is not starved, that the   *)
(* calls of seams a macrostep left are made (Call, which takes no time),   *)
(* that a call that waits completes (Completes, which takes none either),  *)
(* and that each send pending comes due, is earned here and not assumed:   *)
(* the interpreter is owed its steps and its calls, the clock its ticks    *)
(* and each send its coming due once no tick is left to it                 *)
(* (TimedLiveSpec). A document's module checks that TimedLiveSpec implies  *)
(* Spec and UntimedFair over its tables (TimedLease.tla); the timed module *)
(* the generator writes of a document puts the same clock beside its flat  *)
(* module's steps. Each fairness is written by its definition, with a      *)
(* predicate of the state for the enabledness, as AppendixD.tla's LiveSpec *)
(* is: the interpreter's and its calls' as WF, the clock's as SF, and each *)
(* send's as strong fairness to that send, by its mark (MarkHeld). Under   *)
(* ArriveSettled the steps of the machine and the events from outside take *)
(* the clock's turn and a send's away each time it comes, and a run in     *)
(* which time stops while it may pass again and again is no run of a       *)
(* machine on a host (docs/adr/0115, the amendment of 2026-12-11).         *)
(***************************************************************************)
EXTENDS AppendixD

CONSTANTS
    \* the milliseconds of one tick
    \* @type: Int;
    DelayUnit,
    \* the most ticks a send may wait
    \* @type: Int;
    Horizon,
    \* the marks a send pending may hold, each owed its coming due
    \* @type: Set(Int);
    Marks,
    \* time passes only when the machine is settled
    \* @type: Bool;
    TickSettled,
    \* a send comes due only when no tick is left to it
    \* @type: Bool;
    DueAtZero,
    \* no tick passes a send that is due
    \* @type: Bool;
    TickBounded

VARIABLES
    \* [the mark of each send pending -> the ticks left before it is due]
    \* @type: Int -> Int;
    left

timedVars == <<vars, left>>

\* The clock over Appendix D's sends.
Clocked == INSTANCE Clock

\* No send pending.
\* @type: Int -> Int;
NothingLeft == Clocked!NoTicks

\* The ticks left to each send pending after the step of result r.
\* @type: $result => (Int -> Int);
LeftAfter(r) == Clocked!TicksAfter(r.m.delayed, r.m.made)

\* The step of result r makes a send the clock cannot count.
\* @type: $result => Bool;
OffClock(r) == Clocked!Uncountable(r.m.delayed, r.m.made)

\* The step Appendix D would take next makes a send the clock cannot count,
\* so no step of the interpreter is taken.
\* @type: Bool;
OffClockHere ==
    \/ CanStart /\ OffClock(StartResult)
    \/ CanEventless /\ OffClock(EventlessResult)
    \/ CanInternal /\ OffClock(InternalResult)
    \/ CanExternal /\ OffClock(ExternalResult)
    \/ CanStop /\ OffClock(StopResult)

\* No run reaches a step that makes a send the clock cannot count.
\* @type: Bool;
OnClock == ~OffClockHere

\* Every send pending holds a mark the fairness of each send names.
\* @type: Bool;
MarksHeld == Clocked!HeldByMarks

\* Appendix D's steps, each giving the sends pending after it their ticks.
\* @type: Bool;
TimedStart == Start /\ ~OffClockHere /\ left' = LeftAfter(StartResult)
\* @type: Bool;
TimedEventless == Eventless /\ ~OffClockHere /\ left' = LeftAfter(EventlessResult)
\* @type: Bool;
TimedInternal == Internal /\ ~OffClockHere /\ left' = LeftAfter(InternalResult)
\* @type: Bool;
TimedExternal == External /\ ~OffClockHere /\ left' = LeftAfter(ExternalResult)
\* @type: Bool;
TimedStop == Stop /\ ~OffClockHere /\ left' = LeftAfter(StopResult)

\* What the interpreter does, as against its environment and the clock.
\* @type: Bool;
TimedStep == TimedStart \/ TimedEventless \/ TimedInternal \/ TimedExternal \/ TimedStop

\* The i-th send pending comes due (Appendix D's Due), only once the clock
\* allows it, and leaves the clock.
\* @type: Int => Bool;
TimedDue(i) ==
    /\ Due(i)
    /\ Clocked!DueNow(delayed[i].mark)
    /\ left' = Clocked!LeftWithout(delayed[i].mark)

\* The calls a macrostep left to make are made (Appendix D's Call), which
\* takes no time and makes no send.
\* @type: Bool;
TimedCall == Call /\ UNCHANGED left

\* An event comes from outside (Appendix D's Arrive), which takes no time.
\* @type: $event => Bool;
TimedArrive(e) == Arrive(e) /\ UNCHANGED left

\* A completion of a call that waits comes (Appendix D's Completes), which
\* takes no time and makes no send.
\* @type: Bool;
TimedComplete == Completes /\ UNCHANGED left

\* The clock may tick on the running machine, settled as Appendix D settles.
\* @type: Bool;
TickReady == Clocked!TickAllowed(phase = "loop", Settled)

\* One tick passes: every send that waits has one tick less, and nothing of
\* Appendix D's state changes.
\* @type: Bool;
Tick == TickReady /\ Clocked!Ticked /\ UNCHANGED vars

\* @type: Bool;
TimedInit == Init /\ left = NothingLeft

\* @type: Bool;
TimedNext ==
    \/ TimedStep
    \/ TimedCall
    \/ \E i \in DOMAIN delayed : TimedDue(i)
    \/ \E e \in Outside : TimedArrive(e)
    \/ TimedComplete
    \/ Tick

\* @type: Bool;
TimedSpec == TimedInit /\ [][TimedNext]_timedVars

\* The send pending of the mark n comes due, in Appendix D and here.
\* @type: Int => Bool;
CameDue(n) == \E i \in DOMAIN delayed : delayed[i].mark = n /\ Due(i)
\* @type: Int => Bool;
TimedCameDue(n) == \E i \in DOMAIN delayed : delayed[i].mark = n /\ TimedDue(i)

\* A send pending holds the mark n. A step marks a send with the least mark
\* free of the sends pending as it began and as it runs (Effects.tla's
\* FreeMark), so a mark held in two states in a row is one send's, and a
\* mark held for ever is one send's for ever.
\* @type: Int => Bool;
MarkHeld(n) == \E i \in DOMAIN delayed : delayed[i].mark = n

\* ENABLED <<CameDue(n)>>_vars as a predicate of the state: the send of the
\* mark n is pending, and the environment may give it (Appendix D's
\* DueReady, which holds a send to the internal queue to the end of a
\* macrostep); and ENABLED <<TimedCameDue(n)>>_timedVars: the clock allows
\* it too.
\* @type: Int => Bool;
DueEnabled(n) == \E i \in DOMAIN delayed : delayed[i].mark = n /\ DueReady(i)
\* @type: Int => Bool;
DueNowEnabled(n) == DueEnabled(n) /\ Clocked!DueNow(n)

\* The interpreter is not starved: WF of TimedStep, with StepEnabled for its
\* enabledness, so a step withheld by OffClockHere, as one withheld by
\* CutHere, leaves the behaviour unfair.
\* @type: Bool;
InterpreterFair == []<>(~StepEnabled) \/ []<><<TimedStep>>_timedVars

\* The calls a macrostep left to make are made: WF of TimedCall, as
\* Appendix D's LiveSpec owes Call.
\* @type: Bool;
CallFair == []<>(~CanInvoke) \/ []<><<TimedCall>>_timedVars

\* A call that waits completes: WF of TimedComplete, as Appendix D's
\* LiveSpec owes Completes.
\* @type: Bool;
CompleteFair == []<>(~CanComplete) \/ []<><<TimedComplete>>_timedVars

\* The clock is not stopped: SF of Tick, with TickReady for its enabledness,
\* so time passes though the steps of the machine and the events from
\* outside take its turn away each time it comes.
\* @type: Bool;
TickFair == <>[](~TickReady) \/ []<><<Tick>>_timedVars

\* Each send that is due comes due: TimedCameDue(n) strongly fair to each
\* send, by its mark, with DueNowEnabled for its enabledness. A send held
\* for ever is from some point never one that may come due, however often
\* the steps between take that away; a send cancelled and made again is a
\* new one.
\* @type: Bool;
DueFair == \A n \in Marks : []<>(~MarkHeld(n)) \/ <>[](~DueNowEnabled(n))

\* @type: Bool;
TimedLiveSpec == TimedSpec /\ InterpreterFair /\ CallFair /\ CompleteFair /\ TickFair /\ DueFair

\* What the timed module earns of Appendix D's: each send pending comes due,
\* CameDue(n) strongly fair to each send by its mark, with DueEnabled for its
\* enabledness, the interpreter is not starved, the calls a macrostep left
\* to make are made, and a call that waits completes.
\* @type: Bool;
SendsComeDue == \A n \in Marks : []<>(~MarkHeld(n)) \/ <>[](~DueEnabled(n))
\* @type: Bool;
UntimedFair ==
    /\ []<>(~StepEnabled) \/ []<><<Step>>_vars
    /\ []<>(~CanInvoke) \/ []<><<Call>>_vars
    /\ []<>(~CanComplete) \/ []<><<Completes>>_vars
    /\ SendsComeDue

\* Some send waits for time to pass, on a running machine.
\* @type: Bool;
Waiting == Clocked!Waits(phase = "loop")

\* Time is not stuck: while a send waits, a tick comes.
\* @type: Bool;
TimePasses == []<>(~Waiting) \/ []<><<Tick>>_timedVars
====
