---- MODULE Desk ----
(* A desk: parties open sessions and take tokens in them. It composes two     *)
(* services, the sessions (Latch) and the tokens (Holder), and adds what      *)
(* neither says alone: a token is taken in an open session, and a session     *)
(* closes when its party holds nothing.                                       *)
(*                                                                            *)
(* The model the event runs of trace/runs are judged against, through the     *)
(* map trace/DeskTrace.tla (docs/adr/0211, D9).                               *)
CONSTANTS Parties, Tokens, Quota

VARIABLES session, held

L == INSTANCE Latch
H == INSTANCE Holder

vars == <<session, held>>

Init ==
    /\ L!LatchInit
    /\ H!HolderInit

OpenSession(p) ==
    /\ L!Open(p)
    /\ UNCHANGED held

AskToClose(p) ==
    /\ L!AskClose(p)
    /\ UNCHANGED held

CloseSession(p) ==
    /\ held[p] = {}
    /\ L!Closed(p)
    /\ UNCHANGED held

TakeToken(p, t) ==
    /\ session[p] = "open"
    /\ H!Take(p, t)
    /\ UNCHANGED session

GiveToken(p, t) ==
    /\ session[p] # "none"
    /\ H!Give(p, t)
    /\ UNCHANGED session

Next ==
    \E p \in Parties :
        \/ OpenSession(p)
        \/ AskToClose(p)
        \/ CloseSession(p)
        \/ \E t \in Tokens :
            \/ TakeToken(p, t)
            \/ GiveToken(p, t)
====
