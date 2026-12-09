---- MODULE HeldService ----
(* docs/adr/0156, D6 and D17: the promise the locker of the properties      *)
(* judge's fixture refines, written by hand and never generated: the name   *)
(* of whoever holds the locker, a text as the locker's model holds one, its *)
(* code points. A take names the one who takes it; a give clears the name.  *)
(* Nothing is said of when the locker is given back, so the promise has no  *)
(* fairness.                                                                *)

VARIABLE
    who     \* the name of whoever holds the locker, empty where none does

vars == <<who>>

Init == who = <<>>

Take == who = <<>> /\ who' = <<97, 110, 110>>

Give == who # <<>> /\ who' = <<>>

Next == Take \/ Give

Spec == Init /\ [][Next]_vars
====
