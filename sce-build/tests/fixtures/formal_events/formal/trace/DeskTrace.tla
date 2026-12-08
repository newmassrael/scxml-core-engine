---- MODULE DeskTrace ----
(* The map of an event run of a desk onto Desk, for sce-codegen formal traces *)
(* (docs/adr/0211, D9): which step of the model each event is.                *)
(*                                                                            *)
(* The judge writes DeskTraceRun over this module: the run's events as a      *)
(* sequence of records, a cursor into it, Recorded applied to the event at    *)
(* the cursor, and every step held to Next or to leaving vars as they were    *)
(* (D10). So nothing written here makes the judge accept a run Desk does not  *)
(* have; a mistake here makes it refuse one Desk has.                         *)
EXTENDS Desk

\* The run's events, which the judge gives (the manifest's map.events).
CONSTANT Events

\* What a party has asked for and not yet taken. The run records the asking
\* and the taking as two events, and the model takes one step, at the taking:
\* the map remembers between them, the model does not.
VARIABLE wanted

\* The constants of Desk the run decides, which DeskTrace.cfg substitutes: the
\* tokens it stocked, and the parties its events name. Quota is the header's.
Stocked ==
    {Events[i].token : i \in {j \in DOMAIN Events : Events[j].event = "stock"}}

Seen ==
    {Events[i].who : i \in {j \in DOMAIN Events : "who" \in DOMAIN Events[j]}}

Nothing == "nothing"

MapInit ==
    /\ Init
    /\ wanted = [p \in Parties |-> Nothing]

Recorded(e) ==
    \/ /\ e.event = "open"
       /\ OpenSession(e.who)
       /\ UNCHANGED wanted
    \/ /\ e.event = "want"
       /\ wanted[e.who] = Nothing
       /\ wanted' = [wanted EXCEPT ![e.who] = e.token]
       /\ UNCHANGED vars
    \/ /\ e.event = "take"
       /\ wanted[e.who] # Nothing
       /\ TakeToken(e.who, wanted[e.who])
       /\ wanted' = [wanted EXCEPT ![e.who] = Nothing]
    \/ /\ e.event = "give"
       /\ GiveToken(e.who, e.token)
       /\ UNCHANGED wanted
    \/ /\ e.event = "leave"
       /\ CloseSession(e.who)
       /\ UNCHANGED wanted
    \/ /\ e.event \in {"stock", "note"}
       /\ UNCHANGED <<vars, wanted>>

\* A leave is two steps of the model, the asking and the closing, and the run
\* records one event: the asking is taken unrecorded before it.
Unrecorded(e) ==
    /\ e.event = "leave"
    /\ AskToClose(e.who)
    /\ UNCHANGED wanted
====
