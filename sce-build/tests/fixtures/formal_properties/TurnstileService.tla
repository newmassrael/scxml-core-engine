---- MODULE TurnstileService ----
(* docs/adr/0156, D6: the promise the turnstile of the properties judge's    *)
(* fixture refines, written by hand and never generated: a gate that is open *)
(* or shut, and the coins paid. A coin pays one and opens the gate, open or  *)
(* not; an open gate shuts and keeps what was paid. Nothing is said of when  *)
(* the gate shuts, so the promise has no fairness.                           *)
EXTENDS Naturals

VARIABLES
    open,   \* whether the gate lets the next one through
    paid    \* the coins paid since the start

vars == <<open, paid>>

Init == open = FALSE /\ paid = 0

Pay == paid' = paid + 1 /\ open' = TRUE

Shut == open /\ open' = FALSE /\ paid' = paid

Next == Pay \/ Shut

Spec == Init /\ [][Next]_vars
====
