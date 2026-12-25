------------------------------ MODULE WholeSession ------------------------------
(***************************************************************************)
(* What a host may rely on of a session the store keeps (docs/adr/0115,    *)
(* D1; the promise of docs/adr/0249). No table, row, place, checkpoint,    *)
(* digest, process, crash or version is in it.                             *)
(*                                                                         *)
(* A session is a sequence of states, each written whole, and only grows.  *)
(* A restore gives one of them, whole: the last one, and never a state put *)
(* together from two. Where a hand writes the medium (Back), the state a   *)
(* restore gives may be an earlier one, since a medium put back as it once *)
(* was says nothing of what came after; it is still one that was written,  *)
(* whole. That a restore is answered at all is not in it: a store that     *)
(* finds the medium changed gives nothing.                                 *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   Nothing: it is what a user may rely on, and names no mechanism.       *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS
    Back,      \* whether a hand writes the medium
    Nothing    \* what is given before a restore: no state of a session

VARIABLES
    kept,      \* the states written, in order
    gave       \* the state the last restore gave

vars == <<kept, gave>>

Init == Len(kept) = 1 /\ gave = Nothing

Write ==
    /\ Len(kept') = Len(kept) + 1 /\ SubSeq(kept', 1, Len(kept)) = kept
    /\ gave' = gave

Restore ==
    /\ kept' = kept
    /\ gave' \in (IF Back THEN {kept[i] : i \in 1..Len(kept)} ELSE {kept[Len(kept)]})

Spec == Init /\ [][Write \/ Restore]_vars

=============================================================================
