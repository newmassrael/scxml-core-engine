------------------------ MODULE EventJournalAssumptions ------------------------
(***************************************************************************)
(* What the proof of the follower's invariant rests on, and the one module *)
(* of it that may assume anything (docs/adr/0179, D4): the sizes are       *)
(* natural numbers, every one of them, and every part of the protocol is   *)
(* in.                                                                     *)
(***************************************************************************)
EXTENDS EventJournal

ASSUME JournalAssumptions ==
    /\ NProc \in Nat
    /\ NSess \in Nat
    /\ MaxInput \in Nat
    /\ MaxOpen \in Nat
    /\ MaxCrash \in Nat
    /\ Fence = TRUE
    /\ Atomic = TRUE
    /\ Horizon = TRUE
    /\ CursorAtomic = TRUE
    /\ ByPosition = TRUE
    /\ Release = TRUE

=============================================================================