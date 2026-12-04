---- MODULE AppendixDTimed ----
(***************************************************************************)
(* Appendix D (AppendixD.tla) with a clock (docs/adr/0115, D15): the timed *)
(* module of a document's model, written once over the tables of one       *)
(* document, as Appendix D is. The clock is digital (Henzinger, Manna and  *)
(* Pnueli, "What good are digital clocks?", ICALP 1992): each send pending *)
(* holds the whole number of ticks left before it is due, in left, by its  *)
(* mark (Effects.tla's FreeMark), and a tick is DelayUnit milliseconds. A  *)
(* mark held in two states one step apart is the same send's, since a send *)
(* a step makes takes no mark a send pending as the step began holds; so a *)
(* step keeps the ticks of each send it found pending, and gives each it   *)
(* made the ticks of its delay (Values.tla's DelayIn), which the step      *)
(* tells (made, Effects.tla's TimedMade). A step that would make a send of *)
(* a delay the clock cannot count, no whole number of ticks or more than   *)
(* Horizon of them, is not taken (OffClockHere), as one past TLC's range   *)
(* is not (CutHere).                                                       *)
(*                                                                         *)
(* Time passes by Tick, which takes one from every send that waits; it     *)
(* passes only when the machine is settled (TickSettled), so no time       *)
(* passes within a macrostep; a send comes due only when no tick is left   *)
(* to it (DueAtZero); and no tick passes a send that is due (TickBounded), *)
(* so sends come due in the order of their times. Each of the three is a   *)
(* part a model takes out by giving it FALSE.                              *)
(*                                                                         *)
(* What this module refines is Appendix D: forget left, and each step is   *)
(* one of Appendix D's, a tick one that changes nothing of it. Its         *)
(* fairness (UntimedFair), that the interpreter is not starved and that    *)
(* each send pending comes due, is earned here and not assumed: the        *)
(* interpreter is owed its steps, the clock its ticks and each send its    *)
(* coming due once no tick is left to it (TimedLiveSpec). A document's     *)
(* module checks that TimedLiveSpec implies Spec and UntimedFair over its  *)
(* tables (TimedLease.tla). Each fairness is written as WF by its          *)
(* definition, with a predicate of the state for the enabledness, as       *)
(* AppendixD.tla's LiveSpec is.                                            *)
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

LOCAL INSTANCE Values

VARIABLES
    \* [the mark of each send pending -> the ticks left before it is due]
    \* @type: Int -> Int;
    left

timedVars == <<vars, left>>

\* No send pending.
\* @type: Int -> Int;
NothingLeft == [n \in {} |-> 0]

\* The marks of the sends pending.
\* @type: Seq($pending) => Set(Int);
MarksOf(pending) == {pending[i].mark : i \in DOMAIN pending}

\* The delay of the last send made under the mark n among the sends made.
\* @type: (Seq($made), Int) => Seq(Int);
DelayMade(made, n) ==
    LET \* @type: (Seq(Int), $made) => Seq(Int);
        LaterOf(found, sent) == IF sent.mark = n THEN sent.delay ELSE found
    IN ApaFoldSeqLeft(LaterOf, <<>>, made)

\* The ticks left to each send pending after the step of result r: a send the
\* step found pending keeps its own, and one it made has its delay's.
\* @type: $result => (Int -> Int);
LeftAfter(r) ==
    [n \in MarksOf(r.m.delayed) |->
        IF n \in DOMAIN left THEN left[n]
        ELSE DelayIn(DelayMade(r.m.made, n), DelayUnit, Horizon)]

\* The step of result r makes a send the clock cannot count: of a delay that
\* is no whole number of ticks, or more than Horizon of them.
\* @type: $result => Bool;
OffClock(r) ==
    \E n \in MarksOf(r.m.delayed) \ DOMAIN left :
        DelayIn(DelayMade(r.m.made, n), DelayUnit, Horizon) < 0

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
MarksHeld == DOMAIN left \subseteq Marks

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

\* The i-th send pending comes due (Appendix D's Due), only once no tick is
\* left to it where DueAtZero holds, and leaves the clock.
\* @type: Int => Bool;
TimedDue(i) ==
    /\ Due(i)
    /\ DueAtZero => left[delayed[i].mark] = 0
    /\ left' = [n \in DOMAIN left \ {delayed[i].mark} |-> left[n]]

\* An event comes from outside (Appendix D's Arrive), which takes no time.
\* @type: $event => Bool;
TimedArrive(e) == Arrive(e) /\ UNCHANGED left

\* The clock may tick: the machine is running, settled where TickSettled
\* holds, and some send waits; where TickBounded holds, none is due.
\* @type: Bool;
TickReady ==
    /\ phase = "loop"
    /\ TickSettled => Settled
    /\ \E n \in DOMAIN left : left[n] > 0
    /\ TickBounded => \A n \in DOMAIN left : left[n] > 0

\* One tick passes: every send that waits has one tick less, and nothing of
\* Appendix D's state changes.
\* @type: Bool;
Tick ==
    /\ TickReady
    /\ left' = [n \in DOMAIN left |-> IF left[n] > 0 THEN left[n] - 1 ELSE 0]
    /\ UNCHANGED vars

\* @type: Bool;
TimedInit == Init /\ left = NothingLeft

\* @type: Bool;
TimedNext ==
    \/ TimedStep
    \/ \E i \in DOMAIN delayed : TimedDue(i)
    \/ \E e \in Outside : TimedArrive(e)
    \/ Tick

\* @type: Bool;
TimedSpec == TimedInit /\ [][TimedNext]_timedVars

\* The send pending of the mark n comes due, in Appendix D and here.
\* @type: Int => Bool;
CameDue(n) == \E i \in DOMAIN delayed : delayed[i].mark = n /\ Due(i)
\* @type: Int => Bool;
TimedCameDue(n) == \E i \in DOMAIN delayed : delayed[i].mark = n /\ TimedDue(i)

\* ENABLED <<CameDue(n)>>_vars as a predicate of the state: the send of the
\* mark n is pending, and the environment may give it; and ENABLED
\* <<TimedCameDue(n)>>_timedVars: no tick is left to it, where DueAtZero
\* holds.
\* @type: Int => Bool;
DueEnabled(n) == phase = "loop" /\ (ArriveSettled => Settled) /\ n \in MarksOf(delayed)
\* @type: Int => Bool;
DueNowEnabled(n) == DueEnabled(n) /\ (DueAtZero => n \in DOMAIN left /\ left[n] = 0)

\* The interpreter is not starved: WF of TimedStep, with StepEnabled for its
\* enabledness, so a step withheld by OffClockHere, as one withheld by
\* CutHere, leaves the behaviour unfair.
\* @type: Bool;
InterpreterFair == []<>(~StepEnabled) \/ []<><<TimedStep>>_timedVars

\* The clock is not stopped: WF of Tick.
\* @type: Bool;
TickFair == []<>(~TickReady) \/ []<><<Tick>>_timedVars

\* Each send that is due comes due: WF of TimedCameDue(n), each mark apart.
\* @type: Bool;
DueFair == \A n \in Marks : []<>(~DueNowEnabled(n)) \/ []<><<TimedCameDue(n)>>_timedVars

\* @type: Bool;
TimedLiveSpec == TimedSpec /\ InterpreterFair /\ TickFair /\ DueFair

\* What the timed module earns of Appendix D's: each send pending comes due,
\* WF of CameDue(n) for each mark, and the interpreter is not starved.
\* @type: Bool;
SendsComeDue == \A n \in Marks : []<>(~DueEnabled(n)) \/ []<><<CameDue(n)>>_vars
\* @type: Bool;
UntimedFair == ([]<>(~StepEnabled) \/ []<><<Step>>_vars) /\ SendsComeDue

\* Some send waits for time to pass, on a running machine.
\* @type: Bool;
Waiting == phase = "loop" /\ \E n \in DOMAIN left : left[n] > 0

\* Time is not stuck: while a send waits, a tick comes.
\* @type: Bool;
TimePasses == []<>(~Waiting) \/ []<><<Tick>>_timedVars
====
