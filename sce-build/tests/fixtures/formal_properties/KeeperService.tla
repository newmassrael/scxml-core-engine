---- MODULE KeeperService ----
(* docs/adr/0156, D6 and D17; docs/adr/0214, D4: the promise the keeper of  *)
(* the properties judge's fixture refines, written by hand and never        *)
(* generated. A text is written as the keeper's model holds one, its code   *)
(* points.                                                                  *)
(*                                                                          *)
(*   who       the id of the holder, empty while the value is free          *)
(*   answer    what the step answered the asker, empty for no answer        *)
(*   toHolder  the step answered "reserved" to the holder                   *)
(*   fresh     the step reserved the value for one who did not hold it      *)
(*   renewed   the step reserved the value again for its holder             *)
(*                                                                          *)
(* A held value changes hands only by being freed, and "reserved" is       *)
(* answered to the holder alone. Nothing is said of when a request comes,  *)
(* so the promise has no fairness.                                          *)

VARIABLES who, answer, toHolder, fresh, renewed

vars == <<who, answer, toHolder, fresh, renewed>>

Nobody == <<>>
Reserved == <<114, 101, 115, 101, 114, 118, 101, 100>>
Taken == <<116, 97, 107, 101, 110>>
Released == <<114, 101, 108, 101, 97, 115, 101, 100>>
NotHolder == <<110, 111, 116, 95, 104, 111, 108, 100, 101, 114>>
Free == <<102, 114, 101, 101>>

Init ==
    /\ who = Nobody
    /\ answer = <<>>
    /\ toHolder = FALSE
    /\ fresh = FALSE
    /\ renewed = FALSE

\* A free value is reserved for who asks, who then holds it.
Take ==
    /\ who = Nobody
    /\ who' # Nobody
    /\ answer' = Reserved
    /\ toHolder' = TRUE
    /\ fresh' = TRUE
    /\ renewed' = FALSE

\* The holder asks again and is answered as if it had just reserved it.
Renew ==
    /\ who # Nobody
    /\ who' = who
    /\ answer' = Reserved
    /\ toHolder' = TRUE
    /\ fresh' = FALSE
    /\ renewed' = TRUE

\* Another asks for a held value.
Refuse ==
    /\ who # Nobody
    /\ who' = who
    /\ answer' = Taken
    /\ toHolder' = FALSE
    /\ fresh' = FALSE
    /\ renewed' = FALSE

\* The holder gives the value back.
Give ==
    /\ who # Nobody
    /\ who' = Nobody
    /\ answer' = Released
    /\ toHolder' = FALSE
    /\ fresh' = FALSE
    /\ renewed' = FALSE

\* A give by no holder frees nothing.
Decline ==
    /\ who' = who
    /\ answer' = IF who = Nobody THEN Free ELSE NotHolder
    /\ toHolder' = FALSE
    /\ fresh' = FALSE
    /\ renewed' = FALSE

Next == Take \/ Renew \/ Refuse \/ Give \/ Decline

Spec == Init /\ [][Next]_vars
====
