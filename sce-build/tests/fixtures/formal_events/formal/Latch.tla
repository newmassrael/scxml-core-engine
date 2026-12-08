---- MODULE Latch ----
(* The sessions of a desk: a party opens its session, asks for it to close,   *)
(* and it is closed. One of the two services Desk composes, and the model an  *)
(* event run of several parties is read against one party at a time           *)
(* (trace/SessionTrace.tla; docs/adr/0211, D11).                              *)
(*                                                                            *)
(* Written for the fixture of sce-codegen formal traces, whose events are     *)
(* judged against a model a person wrote (docs/adr/0211, D9).                 *)
CONSTANT Parties

VARIABLE session

latchVars == <<session>>

LatchInit == session = [p \in Parties |-> "none"]

Open(p) ==
    /\ session[p] = "none"
    /\ session' = [session EXCEPT ![p] = "open"]

AskClose(p) ==
    /\ session[p] = "open"
    /\ session' = [session EXCEPT ![p] = "closing"]

Closed(p) ==
    /\ session[p] = "closing"
    /\ session' = [session EXCEPT ![p] = "none"]

LatchNext ==
    \E p \in Parties :
        \/ Open(p)
        \/ AskClose(p)
        \/ Closed(p)
====
