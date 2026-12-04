---- MODULE Clock ----
(***************************************************************************)
(* The digital clock of a timed module (docs/adr/0115, D15), written once  *)
(* (Henzinger, Manna and Pnueli, "What good are digital clocks?", ICALP    *)
(* 1992). Appendix D with a clock (AppendixDTimed.tla) and the timed       *)
(* module of each document, which `sce-codegen model --timed` writes, put  *)
(* it beside their steps by an instance, each with its own constants and   *)
(* its own left. What it reads of a step is the sends the step leaves      *)
(* pending and the sends it made, as Effects.tla holds them, so it reads a *)
(* step of Appendix D and one of a flat module alike.                      *)
(*                                                                         *)
(* Each send pending holds the whole number of ticks left before it is     *)
(* due, in left, by its mark (Effects.tla's FreeMark), and a tick is       *)
(* DelayUnit milliseconds. A mark held in two states one step apart is the *)
(* same send's, since a send a step makes takes no mark a send pending as  *)
(* the step began holds; so a step keeps the ticks of each send it found   *)
(* pending, and gives each it made the ticks of its delay (Values.tla's    *)
(* DelayIn), which the step tells (Effects.tla's TimedMade). A delay that  *)
(* is no whole number of ticks, or more than Horizon of them, the clock    *)
(* cannot count (Uncountable), and the module that reads the clock takes   *)
(* no step that would make a send of one.                                  *)
(*                                                                         *)
(* Time passes by a tick, which takes one from every send that waits; it   *)
(* passes only when the machine is settled (TickSettled), so no time       *)
(* passes within a macrostep; a send comes due only when no tick is left   *)
(* to it (DueAtZero); and no tick passes a send that is due (TickBounded), *)
(* so sends come due in the order of their times. Each of the three is a   *)
(* part a model takes out by giving it FALSE.                              *)
(***************************************************************************)
EXTENDS Effects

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

\* No send pending.
\* @type: Int -> Int;
NoTicks == [n \in {} |-> 0]

\* The marks of the sends pending.
\* @type: Seq($pending) => Set(Int);
PendingMarks(pending) == {pending[i].mark : i \in DOMAIN pending}

\* The delay of the last send made under the mark n among the sends made.
\* @type: (Seq($made), Int) => Seq(Int);
MadeDelay(made, n) ==
    LET \* @type: (Seq(Int), $made) => Seq(Int);
        LaterMade(found, sent) == IF sent.mark = n THEN sent.delay ELSE found
    IN ApaFoldSeqLeft(LaterMade, <<>>, made)

\* The ticks of the delay t, or -1 where the clock cannot count it.
\* @type: Seq(Int) => Int;
TicksOf(t) == DelayIn(t, DelayUnit, Horizon)

\* The ticks left to each send pending after a step, of the sends pending
\* after it and the sends it made: a send the step found pending keeps its
\* own, and one it made has its delay's.
\* @type: (Seq($pending), Seq($made)) => (Int -> Int);
TicksAfter(pending, made) ==
    [n \in PendingMarks(pending) |->
        IF n \in DOMAIN left THEN left[n] ELSE TicksOf(MadeDelay(made, n))]

\* The step of the sends pending after it and the sends it made makes a send
\* the clock cannot count: of a delay that is no whole number of ticks, or
\* more than Horizon of them.
\* @type: (Seq($pending), Seq($made)) => Bool;
Uncountable(pending, made) ==
    \E n \in PendingMarks(pending) \ DOMAIN left :
        TicksOf(MadeDelay(made, n)) < 0

\* No tick is left to the send pending of the mark n.
\* @type: Int => Bool;
ZeroLeft(n) == n \in DOMAIN left /\ left[n] = 0

\* The send pending of the mark n may come due: no tick is left to it, where
\* DueAtZero holds.
\* @type: Int => Bool;
DueNow(n) == DueAtZero => ZeroLeft(n)

\* The ticks of the sends pending but the one of the mark n, which came due.
\* @type: Int => (Int -> Int);
LeftWithout(n) == [k \in DOMAIN left \ {n} |-> left[k]]

\* Some send waits for time to pass, on a machine running where running
\* holds.
\* @type: Bool => Bool;
Waits(running) == running /\ \E n \in DOMAIN left : left[n] > 0

\* The clock may tick: some send waits on a running machine, settled where
\* TickSettled holds, and where TickBounded holds, none is due.
\* @type: (Bool, Bool) => Bool;
TickAllowed(running, settled) ==
    /\ Waits(running)
    /\ TickSettled => settled
    /\ TickBounded => \A n \in DOMAIN left : left[n] > 0

\* One tick passes: every send that waits has one tick less.
\* @type: Bool;
Ticked ==
    left' = [n \in DOMAIN left |-> IF left[n] > 0 THEN left[n] - 1 ELSE 0]

\* A step that moves the clock alone: the same sends pending, and fewer
\* ticks left to some. A step of the interpreter keeps the ticks of every
\* send it found, and one that makes or ends a send changes the marks held.
\* @type: Bool;
Ticking == DOMAIN left' = DOMAIN left /\ left' # left

\* Every send pending holds a mark the fairness of each send names.
\* @type: Bool;
HeldByMarks == DOMAIN left \subseteq Marks
====
