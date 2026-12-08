---- MODULE Holder ----
(* The tokens of a desk: a party takes a token no party holds, up to its      *)
(* quota, and gives back one it holds. The other of the two services Desk     *)
(* composes.                                                                  *)
EXTENDS Naturals, FiniteSets

CONSTANTS Parties, Quota

VARIABLE held

HolderInit == held = [p \in Parties |-> {}]

Take(p, t) ==
    /\ \A q \in Parties : t \notin held[q]
    /\ Cardinality(held[p]) < Quota
    /\ held' = [held EXCEPT ![p] = @ \cup {t}]

Give(p, t) ==
    /\ t \in held[p]
    /\ held' = [held EXCEPT ![p] = @ \ {t}]
====
