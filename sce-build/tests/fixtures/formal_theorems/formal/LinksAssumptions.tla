---- MODULE LinksAssumptions ----
(* What the proof of Links's invariant rests on, and the one module of it  *)
(* that may assume anything (docs/adr/0179, D4): the count a link sends is *)
(* a number, and the part Resets is in.                                    *)
EXTENDS Links

ASSUME Assumptions == /\ Cap \in Nat
                      /\ Resets = TRUE
====
