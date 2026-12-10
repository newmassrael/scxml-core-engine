---- MODULE Links ----
(* Links to peers, each opened, sent on and closed, the fixture of the     *)
(* judge of theorems for an invariant with parts over a set and a type     *)
(* invariant declared by its parts (docs/adr/0221): its invariant is proved *)
(* for every set of peers by TLAPS on the skeleton the judge generates from *)
(* models.json, and its part Resets is taken out by TLC as any model's is. *)
(*                                                                         *)
(* Taken as given: what LinksAssumptions states, and nothing else.         *)
EXTENDS Naturals

CONSTANTS
    Peers,      \* the peers, a link to each
    Cap,        \* the most a link sends before it is closed
    Resets      \* the part: closing a link sets its count back to 0

VARIABLES state, sent, busy

vars == <<state, sent, busy>>

\* The parts of the type invariant.
TState == state \in [Peers -> {"closed", "open"}]

TSent == sent \in [Peers -> 0..Cap]

TBusy == busy \subseteq Peers

TypeOK == TState /\ TSent /\ TBusy

Init == /\ state = [k \in Peers |-> "closed"]
        /\ sent = [k \in Peers |-> 0]
        /\ busy = {}

Open(l) == /\ state[l] = "closed"
           /\ state' = [state EXCEPT ![l] = "open"]
           /\ busy' = busy \cup {l}
           /\ UNCHANGED sent

Send(l) == /\ state[l] = "open"
           /\ sent[l] < Cap
           /\ sent' = [sent EXCEPT ![l] = @ + 1]
           /\ UNCHANGED <<state, busy>>

Close(l) == /\ state[l] = "open"
            /\ state' = [state EXCEPT ![l] = "closed"]
            /\ sent' = [sent EXCEPT ![l] = IF Resets THEN 0 ELSE @]
            /\ busy' = busy \ {l}

Next == \E l \in Peers : Open(l) \/ Send(l) \/ Close(l)

Spec == Init /\ [][Next]_vars

\* The parts of the invariant: the busy peers are the open ones; and of each
\* peer, a closed link has sent nothing, and an open one is busy.
Busy == busy = {k \in Peers : state[k] = "open"}

Quiet(k) == state[k] = "closed" => sent[k] = 0

Member(k) == state[k] = "open" => k \in busy

Inv == TypeOK /\ Busy /\ \A k \in Peers : Quiet(k) /\ Member(k)

\* What the invariant implies, and TLC checks.
Silent == \A k \in Peers : state[k] = "closed" => sent[k] = 0
====
