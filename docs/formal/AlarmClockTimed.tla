---- MODULE AlarmClockTimed ----
\* The document docs/formal/documents/alarm_clock.scxml with a clock (docs/adr/0115, D15), written by
\* `sce-codegen model --timed`: regenerate it, never edit it. The module
\* AlarmClock checks that each step of its flat module is Appendix D's
\* (Refines); this one puts the digital clock of Clock.tla beside those
\* steps, as AppendixDTimed.tla puts it beside Appendix D's, and checks that
\* with the clock the module still refines Appendix D, its fairness to the
\* interpreter and to each send earned from the clock's (TimedRefines).
\* sce-semantics-sha256: d503c005f533b8921288bab41343d2da8e00e3e62859e77a3e773987842be29a
EXTENDS AlarmClock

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
    TickBounded,
    \* a turn opens at the instant on the clock (docs/adr/0172, D3)
    \* @type: Bool;
    ClockOpensTurns

VARIABLES
    \* [the mark of each send pending -> the ticks left before it is due]
    \* @type: Int -> Int;
    left,
    \* the turn's instant on the clock: its milliseconds since its origin,
    \* DelayUnit more at each tick (docs/adr/0172, D3)
    \* @type: Int;
    clockNow

timedVars == <<vars, left, clockNow>>

\* The clock (Clock.tla) over the sends the flat module holds.
DocClock == INSTANCE Clock

\* The ticks left to each send pending after the step of result r.
\* @type: $fresult => (Int -> Int);
LeftAfter(r) == DocClock!TicksAfter(DelayedSeq(r.m.delayed), r.m.made)

\* The step of result r makes a send the clock cannot count.
\* @type: $fresult => Bool;
OffClock(r) == DocClock!Uncountable(DelayedSeq(r.m.delayed), r.m.made)

\* The step the flat module would take next makes a send the clock cannot
\* count, so no step of the interpreter is taken.
\* @type: Bool;
OffClockHere ==
    \/ CanStart /\ OffClock(StartResult)
    \/ (CanEventless \/ CanInternal) /\ OffClock(EventlessResult)
    \/ CanExternal /\ OffClock(ExternalResult)
    \/ CanStop /\ OffClock(StopResult)

\* No run reaches a step that makes a send the clock cannot count.
\* @type: Bool;
OnClock == ~OffClockHere

\* Every send pending holds a mark the fairness of each send names.
\* @type: Bool;
MarksHeld == DocClock!HeldByMarks

\* The last moment the exploration names for the turn's instant, where time
\* ends in the model (docs/adr/0172, D6).
\* @type: Int;
LastMoment == 1000

\* No tick is left to the clock before the last moment.
\* @type: Bool;
ClockEnded == clockNow + DelayUnit > LastMoment

\* The clock stands at a moment a turn may open at: one the exploration
\* names, not below the instant of the last turn.
\* @type: Bool;
ClockOnAMoment == \E co_d \in DocSample(FALSE, datamodel) : co_d._x_now_ms = clockNow

\* A step that opens a turn, which leaves a settled machine unsettled as an
\* event from outside and a send coming due to the session do, opens it at
\* the instant on the clock: the turn's instant and the clock are one
\* (docs/adr/0172, D3).
\* @type: Bool;
TurnOnClock == Settled /\ ~(Settled') => datamodel'._x_now_ms = clockNow

\* The send of the mark n is left waiting where the clock ends: no tick is
\* left, and it is not due or the clock stands at no moment a turn may
\* open at.
\* @type: Int => Bool;
LeftAtClockEnd(n) == ClockEnded /\ (~DocClock!DueNow(n) \/ ~ClockOnAMoment)

\* The flat module's steps, each giving the sends pending after it their
\* ticks.
\* @type: Bool;
TimedStart == Start /\ ~OffClockHere /\ left' = LeftAfter(StartResult) /\ UNCHANGED clockNow
\* @type: Bool;
TimedMacrostep == Macrostep /\ ~OffClockHere /\ left' = LeftAfter(EventlessResult) /\ UNCHANGED clockNow
\* @type: Bool;
TimedExternal == External /\ ~OffClockHere /\ left' = LeftAfter(ExternalResult) /\ UNCHANGED clockNow
\* @type: Bool;
TimedStop == Stop /\ ~OffClockHere /\ left' = LeftAfter(StopResult) /\ UNCHANGED clockNow

\* What the interpreter does, as against its environment and the clock.
\* @type: Bool;
TimedStep == TimedStart \/ TimedMacrostep \/ TimedExternal \/ TimedStop

\* The mark of the send at the place i of the sends pending.
\* @type: Int => Int;
MarkAt(i) == DelayedAt(delayed, i).mark

\* The send at the place i comes due (the flat module's Due), only once the
\* clock allows it, and leaves the clock.
\* @type: Int => Bool;
TimedDue(i) ==
    /\ Due(i)
    /\ DocClock!DueNow(MarkAt(i))
    /\ left' = DocClock!LeftWithout(MarkAt(i))
    /\ (ClockOpensTurns => TurnOnClock)
    /\ UNCHANGED clockNow

\* The calls a macrostep left to make are made (the flat module's Call),
\* which takes no time and makes no send.
\* @type: Bool;
TimedCall == Call /\ UNCHANGED <<left, clockNow>>

\* An event comes from outside (the flat module's Arrive), which takes no
\* time.
\* @type: $event => Bool;
TimedArrive(e) == Arrive(e) /\ UNCHANGED <<left, clockNow>> /\ (ClockOpensTurns => TurnOnClock)

\* A completion of a call that waits comes (the flat module's Completes),
\* which takes no time and opens a turn as an event from outside does.
\* @type: Bool;
TimedComplete == Completes /\ UNCHANGED <<left, clockNow>> /\ (ClockOpensTurns => TurnOnClock)

\* The clock may tick on the running machine, settled as the flat module
\* settles, whether or not a send waits, since the instant a later turn
\* opens at passes too, and never past the last moment; where TickBounded
\* holds, it passes a send that is due only where the clock stands at no
\* moment a turn may open at.
\* @type: Bool;
TickReady ==
    /\ phase = "loop"
    /\ TickSettled => Settled
    /\ TickBounded => (ClockOnAMoment => \A n \in DOMAIN left : left[n] > 0)
    /\ ~ClockEnded

\* One tick passes: every send that waits has one tick less, and nothing of
\* the flat module's state changes.
\* @type: Bool;
Tick == TickReady /\ DocClock!Ticked /\ clockNow' = clockNow + DelayUnit /\ UNCHANGED vars

\* @type: Bool;
TimedInit == Init /\ left = DocClock!NoTicks /\ clockNow = datamodel._x_now_ms

\* @type: Bool;
TimedNext ==
    \/ TimedStep
    \/ TimedCall
    \/ \E i \in 1..DelayedCapacity : TimedDue(i)
    \/ \E e \in Outside : TimedArrive(e)
    \/ TimedComplete
    \/ Tick

\* @type: Bool;
TimedSpec == TimedInit /\ [][TimedNext]_timedVars

\* The send pending of the mark n comes due, in the flat module and here.
\* @type: Int => Bool;
CameDue(n) == \E i \in 1..DelayedCapacity : Due(i) /\ MarkAt(i) = n
\* @type: Int => Bool;
TimedCameDue(n) == \E i \in 1..DelayedCapacity : TimedDue(i) /\ MarkAt(i) = n

\* A send pending holds the mark n. A step marks a send with the least mark
\* free of the sends pending as it began and as it runs (Effects.tla's
\* FreeMark), so a mark held in two states in a row is one send's, and a
\* mark held for ever is one send's for ever.
\* @type: Int => Bool;
MarkHeld(n) == \E i \in 1..DelayedCapacity : i <= delayed.len /\ MarkAt(i) = n

\* ENABLED <<CameDue(n)>>_vars as a predicate of the state: the send of the
\* mark n is pending, and the environment may give it (the flat module's
\* DueReady, which holds a send to the internal queue to the end of a
\* macrostep and the calls it left to make); and ENABLED
\* <<TimedCameDue(n)>>_timedVars: the clock allows it too.
\* @type: Int => Bool;
DueEnabled(n) == \E i \in 1..DelayedCapacity : DueReady(i) /\ MarkAt(i) = n
\* @type: Int => Bool;
DueNowEnabled(n) == DueEnabled(n) /\ DocClock!DueNow(n) /\ (Settled => ClockOnAMoment)

\* The interpreter is not starved: WF of TimedStep, with StepEnabled for its
\* enabledness, so a step withheld by OffClockHere, as one withheld by a
\* cut, leaves the behaviour unfair.
\* @type: Bool;
InterpreterFair == []<>(~StepEnabled) \/ []<><<TimedStep>>_timedVars

\* The calls a macrostep left to make are made: WF of TimedCall, as the
\* flat module's LiveSpec owes Call.
\* @type: Bool;
CallFair == []<>(~CanInvoke) \/ []<><<TimedCall>>_timedVars

\* A call that waits completes: WF of TimedComplete, as the flat module's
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

\* What the module with the clock earns of the module's fairness: each send
\* pending comes due, CameDue(n) strongly fair to each send by its mark, with
\* DueEnabled for its enabledness, the interpreter is not starved, the calls
\* a macrostep left to make are made, and a call that waits completes.
\* @type: Bool;
SendsComeDue == \A n \in Marks : []<>(~MarkHeld(n)) \/ <>[](~DueEnabled(n)) \/ <>[]LeftAtClockEnd(n)
\* @type: Bool;
UntimedFair ==
    /\ []<>(~StepEnabled) \/ []<><<Step>>_vars
    /\ []<>(~CanInvoke) \/ []<><<Call>>_vars
    /\ []<>(~CanComplete) \/ []<><<Completes>>_vars
    /\ SendsComeDue

\* With the clock beside its steps, the module still refines Appendix D
\* (Refines), with the fairness the interpreter and each send are owed,
\* earned from the clock's and not assumed.
TimedRefines == Refines /\ UntimedFair

\* No time passes within a macrostep: a step that moves the clock alone is
\* taken on a settled machine.
TimeWaitsForSettling == [][(DocClock!Ticking \/ clockNow' # clockNow) => Settled]_timedVars

\* A send comes due only when no tick is left to it.
DueOnTime ==
    [][\A i \in 1..DelayedCapacity : Due(i) => DocClock!ZeroLeft(MarkAt(i))]_timedVars
====
