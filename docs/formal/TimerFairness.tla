--------------------------- MODULE TimerFairness ----------------------------
(***************************************************************************)
(* docs/adr/0156, D17: the sends a machine keeps pending, each an entry of *)
(* its event, its id and its mark, run by Effects.tla's Timed: a           *)
(* keep-alive armed again under its id each time it comes due and is       *)
(* taken, and a deadline pending beside it, whose taking cancels the       *)
(* keep-alive.                                                             *)
(*                                                                         *)
(* A mark is the least one free of the sends pending (FreeMark), so the    *)
(* keep-alive armed for ever takes the same mark each time and the space   *)
(* is finite: TLC explores it whole. Where the environment is fair to each *)
(* send pending by its mark (LiveSpec, the properties module's             *)
(* TimeGoesOn), the deadline comes however often the keep-alive does       *)
(* (Expires). Where it is fair only to some send coming due (AnySendSpec), *)
(* the keep-alive may come again and again while the deadline is passed    *)
(* over for ever, and TLC finds that behaviour                             *)
(* (TimerFairness_any_send.cfg).                                           *)
(***************************************************************************)
EXTENDS Effects

(*
  @typeAlias: data = {x: Int};
  @typeAlias: event = Str;
  @typeAlias: call = Str;
*)
TimerFairnessTypes == TRUE

VARIABLES
    \* the sends pending, in the order made
    \* @type: Seq($pending);
    pending,
    \* the events come due and not yet taken, in the order they came
    \* @type: Seq(Str);
    due,
    \* whether the deadline was taken
    \* @type: Bool;
    expired

vars == <<pending, due, expired>>

\* The most sends pending at once, and the marks they can hold (FreeMark).
Capacity == 2
Marks == 1..(2 * Capacity)

\* The keep-alive's id, "p" as its code points.
Pulse == <<112>>

\* The keep-alive comes due 1s after it is armed, the deadline 5s after the
\* machine starts, each delay as its code points: this module keeps no value
\* of either, as Effects.tla's Timed keeps none.
\* @type: $timer;
Beat == Variant("Delay", [event |-> "beat", id |-> Present(Pulse), delay |-> <<49, 115>>])

\* @type: $timer;
Deadline == Variant("Delay", [event |-> "deadline", id |-> Absent, delay |-> <<53, 115>>])

Init ==
    /\ pending = Timed(<<>>, <<Beat, Deadline>>, <<>>)
    /\ due = <<>>
    /\ expired = FALSE

\* The send at the place i comes due: it leaves the sends pending, and its
\* event joins those come due.
Due(i) ==
    /\ ~expired
    /\ i \in DOMAIN pending
    /\ due' = Append(due, pending[i].event)
    /\ pending' = [j \in 1..(Len(pending) - 1) |-> IF j < i THEN pending[j] ELSE pending[j + 1]]
    /\ UNCHANGED expired

\* The event come due first is taken, the timers of its block run on the
\* sends pending as it began: the keep-alive arms itself again, and the
\* deadline cancels it. An event taken after the deadline does nothing.
Take ==
    /\ due # <<>>
    /\ due' = Tail(due)
    /\ IF expired
       THEN UNCHANGED <<pending, expired>>
       ELSE IF Head(due) = "beat"
       THEN /\ pending' = Timed(pending, <<Beat>>, pending)
            /\ UNCHANGED expired
       ELSE /\ pending' = Timed(pending, <<Variant("Cancel", Pulse)>>, pending)
            /\ expired' = TRUE

Next ==
    \/ \E i \in 1..Capacity : Due(i)
    \/ Take

Spec == Init /\ [][Next]_vars

\* The send pending of the mark n comes due.
DueMarked(n) == \E i \in DOMAIN pending : pending[i].mark = n /\ Due(i)

\* The environment is fair to each send pending, by its mark, and the
\* machine takes what came.
LiveSpec == Spec /\ WF_vars(Take) /\ \A n \in Marks : WF_vars(DueMarked(n))

\* The environment is fair only to some send coming due.
AnySendSpec == Spec /\ WF_vars(Take) /\ WF_vars(\E i \in 1..Capacity : Due(i))

\* The deadline is taken in the end.
Expires == <>expired

=============================================================================
