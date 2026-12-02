---- MODULE Mutex ----
(* A lock among processes, the fixture of the judge of theorems           *)
(* (docs/adr/0179): its invariant is proved for every number of processes *)
(* by TLAPS on the skeleton the judge generates from models.json, and its *)
(* part Guarded is taken out by TLC as any model's is.                     *)
(*                                                                         *)
(* Taken as given: what MutexAssumptions states, and nothing else.        *)
EXTENDS Naturals

CONSTANTS
    Procs,      \* the processes
    Free,       \* the value of the lock that no process holds
    Guarded     \* the part: a process takes the lock only when it is free

VARIABLES pc, lock

vars == <<pc, lock>>

TypeOK == /\ pc \in [Procs -> {"idle", "crit"}]
          /\ lock \in Procs \cup {Free}

Init == /\ pc = [p \in Procs |-> "idle"]
        /\ lock = Free

Acquire(p) == /\ pc[p] = "idle"
              /\ (Guarded => lock = Free)
              /\ pc' = [pc EXCEPT ![p] = "crit"]
              /\ lock' = p

Release(p) == /\ pc[p] = "crit"
              /\ pc' = [pc EXCEPT ![p] = "idle"]
              /\ lock' = Free

Next == \E p \in Procs : Acquire(p) \/ Release(p)

Spec == Init /\ [][Next]_vars

\* The parts of the invariant: a process in its critical section holds the
\* lock, and a lock held is held by a process in its critical section.
Owner == \A p \in Procs : pc[p] = "crit" => lock = p

LockHeld == lock # Free => pc[lock] = "crit"

Inv == TypeOK /\ Owner /\ LockHeld

\* What the invariant implies, and TLC checks.
Exclusion == \A p, q \in Procs : (pc[p] = "crit" /\ pc[q] = "crit") => p = q
====
