---- MODULE SubscriptionsTrace ----
(***************************************************************************)
(* The map of an event run of the server's subscriptions onto              *)
(* Subscriptions (docs/adr/0152, D10; docs/adr/0211, D9): which step of    *)
(* the model each event is. The run is written by                          *)
(* backends/rust/mesh/src/https/server/subscriptions/trace.rs, in the      *)
(* model's terms: the value 1, the keys 1 and 2, a row 1 or 0, and each    *)
(* version and generation the place of the write that made it.             *)
(*                                                                         *)
(* The judge writes SubscriptionsTraceRun over this module: the run's      *)
(* events as a sequence of records, a cursor into it, Recorded applied to  *)
(* the event at the cursor, and every step held to Next or to leaving vars *)
(* as they were (D10). So nothing written here makes the judge accept a    *)
(* run Subscriptions does not have; a mistake here makes it refuse one it  *)
(* has.                                                                    *)
(*                                                                         *)
(* What each event holds the code to:                                      *)
(*   start   the changelog starts again with the state (Restart)           *)
(*   write   the session keeps the state it was asked (Ask, unrecorded,    *)
(*           then Write)                                                   *)
(*   send    the client names every cursor it holds (Send)                 *)
(*   answer  the server's answer to what the request named is the model's  *)
(*           Reply, read at one version (Answer)                           *)
(*   take    the client takes the answer by its rules, or leaves it, and   *)
(*           holds the cursors and the rows it says (TakeIn)               *)
(*   drop    a held exchange owed nothing ends (Idle, Drop)                *)
(*   woken   a write made the held exchange due: it is owed something      *)
(*   stop    the client starts again from its store with the cursors and   *)
(*           the rows it says (Stop)                                       *)
(***************************************************************************)
EXTENDS Subscriptions

\* A state, the cursors, a value's rows and an answer as the model's functions, from the
\* sequences the run writes them as.
AsState(s) == [a \in Values |-> [k \in Keys |-> s[a][k]]]

AsCursors(q) == [a \in Values |-> q[a]]

AsRows(r) == [k \in Keys |-> r[k]]

AsResp(r) ==
    [kind |-> r.kind, a |-> r.a, g |-> r.g, to |-> r.to, f |-> r.f, k |-> r.k, row |-> r.row,
     parts |-> [a \in Values |->
                   [kind |-> r.parts[a].kind, from |-> r.parts[a].from,
                    rows |-> AsRows(r.parts[a].rows)]]]

\* What client c holds after the step: the cursors and the rows of each value the event says.
Holds(c, e) ==
    \A a \in Values :
        /\ Cursor(mem'[c][a]) = e.cursors[a]
        /\ mem'[c][a].val = AsRows(e.vals[a])

MapInit == Init

Recorded(e) ==
    \/ /\ e.event = "start"
       /\ Restart(AsState(e.state))
    \/ /\ e.event = "write"
       /\ pending = AsState(e.state)
       /\ Write
    \/ /\ e.event = "send"
       /\ CursorsOf(e.client) = AsCursors(e.cursors)
       /\ Send(e.client)
    \/ /\ e.event = "answer"
       /\ \E x \in ex[e.client] :
             /\ x.sent = AsCursors(e.sent)
             /\ x.resp.kind = "wait"
             /\ Reply(x.cur) = AsResp(e.resp)
             /\ Answer(e.client, x)
    \/ /\ e.event = "take"
       /\ \E x \in ex[e.client] :
             /\ x.resp = AsResp(e.resp)
             /\ TakeIn(e.client, x)
       /\ Holds(e.client, e)
    \/ /\ e.event = "drop"
       /\ \E x \in ex[e.client] :
             /\ x.sent = AsCursors(e.sent)
             /\ Idle(e.client, x)
             /\ Drop(e.client, x)
    \/ /\ e.event = "woken"
       /\ \E x \in ex[e.client] :
             /\ x.sent = AsCursors(e.sent)
             /\ x.resp.kind = "wait"
             /\ Owes(x.cur)
       /\ UNCHANGED vars
    \/ /\ e.event = "stop"
       /\ Stop(e.client)
       /\ Holds(e.client, e)

\* A write is two steps of the model, the asking and the writing, and the run records one event:
\* the asking is taken unrecorded before it.
Unrecorded(e) ==
    /\ e.event = "write"
    /\ Ask(AsState(e.state))
====
