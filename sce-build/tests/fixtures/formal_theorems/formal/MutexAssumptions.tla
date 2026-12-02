---- MODULE MutexAssumptions ----
(* What the proof of Mutex's invariant rests on, and the one module of it *)
(* that may assume anything (docs/adr/0179, D4): the lock's free value is *)
(* no process, and the part Guarded is in.                                *)
EXTENDS Mutex

ASSUME Assumptions == /\ Free \notin Procs
                      /\ Guarded = TRUE
====
