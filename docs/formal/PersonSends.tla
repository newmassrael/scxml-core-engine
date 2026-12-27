---------------------------- MODULE PersonSends ----------------------------
(***************************************************************************)
(* What an instance on a native host sends for the person behind it (ADR   *)
(* 0117, the invariant of its amendment of 2026-12-27): what waits belongs *)
(* to whoever it was sent for, and is carried under no other.              *)
(*                                                                         *)
(* A page's store takes an event under the incarnation it holds and lets   *)
(* go of it with that incarnation, in one transaction; BrowserNode and     *)
(* BrowserPerson have it. A native host has no such store. Its machine's   *)
(* endpoint and its client run beside each other: the endpoint sends as    *)
(* whoever it last heard acts, and hears of a change later than the client *)
(* made it. An envelope waits at the endpoint for the link, for its        *)
(* backoff or for a checkpoint, and at the client for an exchange. The     *)
(* endpoint names whom it acts for as it hands one over, by then, and the  *)
(* client carries what it holds under the incarnation it holds.            *)
(*                                                                         *)
(* Each constant that is a part of the protocol can be switched off, and   *)
(* TLC must then find a violation.                                         *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A person is the incarnation a proof of theirs confirmed: the client   *)
(*     is not told who a person is, so one who comes back is another.      *)
(*   The endpoint hears what the client tells it in the order it was told. *)
(*   What the client takes and what changes who acts there are one step    *)
(*     each, under its lock.                                               *)
(*   The link comes back, and the endpoint and the client go on (LiveSpec):*)
(*     while a link is away for good, what waits for it waits.             *)
(*   What an exchange carried and was not acknowledged is the fence's to   *)
(*     tell, which OpenInstances has.                                      *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS Ks,                 \* the envelopes the machine sends
          MaxInc,             \* the persons confirmed
          LetGoAtEndpoint,    \* the endpoint lets go of what waits as it hears that another acts
          JudgedAsTaken,      \* the client takes an envelope only of whoever acts there by then
          LetGoAtClient,      \* the client lets go of what waits as another acts
          NobodyIsAnother,    \* what was sent for nobody is not of the person who signs in after it
          EachTold            \* what is let go of or refused is handed on to be told, and not forgotten

Nobody == 0

VARIABLES holds, drawn,       \* the client: whose incarnation it holds, and how many were confirmed
          heard, told,        \* the endpoint: who it heard acts, and what it was told and has not heard
          place,              \* each envelope: new, at the endpoint, at the client, carried, undone, told
                              \* the machine as undone, or forgotten
          sentfor, under      \* whom it was sent for, and under whose incarnation it was carried

vars == <<holds, drawn, heard, told, place, sentfor, under>>

Init ==
    /\ holds = Nobody /\ drawn = 0 /\ heard = Nobody /\ told = <<>>
    /\ place = [k \in Ks |-> "new"] /\ sentfor = [k \in Ks |-> Nobody] /\ under = [k \in Ks |-> Nobody]

\* Whether b is another than a, as the protocol judges it.
Other(a, b) == a # b /\ (NobodyIsAnother \/ a # Nobody)

\* Where an envelope is that is carried no more.
Undone == IF EachTold THEN "undone" ELSE "forgotten"

LetGo(where, lets) ==
    place' = [k \in Ks |-> IF lets /\ place[k] = where THEN Undone ELSE place[k]]

\* The client confirms the next person, over whoever stood, whose end is told first.
Confirm ==
    /\ drawn < MaxInc /\ drawn' = drawn + 1 /\ holds' = drawn + 1
    /\ told' = told \o (IF holds = Nobody THEN <<>> ELSE <<Nobody>>) \o <<drawn + 1>>
    /\ LetGo("client", LetGoAtClient /\ Other(holds, drawn + 1))
    /\ UNCHANGED <<heard, sentfor, under>>

\* The person's time ends: the server fenced it, the host had the instance leave, or the client stops.
End ==
    /\ holds # Nobody /\ holds' = Nobody /\ told' = Append(told, Nobody)
    /\ LetGo("client", LetGoAtClient)
    /\ UNCHANGED <<drawn, heard, sentfor, under>>

Hear ==
    /\ told # <<>> /\ heard' = Head(told) /\ told' = Tail(told)
    /\ LetGo("endpoint", LetGoAtEndpoint /\ Other(heard, Head(told)))
    /\ UNCHANGED <<holds, drawn, sentfor, under>>

Send(k) ==
    /\ place[k] = "new" /\ place' = [place EXCEPT ![k] = "endpoint"]
    /\ sentfor' = [sentfor EXCEPT ![k] = heard]
    /\ UNCHANGED <<holds, drawn, heard, told, under>>

\* What waited at the endpoint is handed to the client, as sent for whoever the endpoint heard acts now.
Hand(k) ==
    /\ place[k] = "endpoint"
    /\ place' = [place EXCEPT ![k] = IF JudgedAsTaken /\ Other(heard, holds) THEN Undone ELSE "client"]
    /\ UNCHANGED <<holds, drawn, heard, told, sentfor, under>>

Carry(k) ==
    /\ place[k] = "client" /\ place' = [place EXCEPT ![k] = "carried"]
    /\ under' = [under EXCEPT ![k] = holds]
    /\ UNCHANGED <<holds, drawn, heard, told, sentfor>>

\* The machine is told that an envelope of its own was carried for nobody.
Tell(k) ==
    /\ place[k] = "undone" /\ place' = [place EXCEPT ![k] = "told"]
    /\ UNCHANGED <<holds, drawn, heard, told, sentfor, under>>

Next == Confirm \/ End \/ Hear \/ \E k \in Ks : Send(k) \/ Hand(k) \/ Carry(k) \/ Tell(k)

Spec == Init /\ [][Next]_vars

\* The link comes back, the client carries what it holds and what is undone is told. Nothing says that a
\* person signs in or leaves, nor that the machine sends.
Fair == \A k \in Ks : WF_vars(Hand(k)) /\ WF_vars(Carry(k)) /\ WF_vars(Tell(k))

LiveSpec == Spec /\ Fair

-----------------------------------------------------------------------------
\* What is carried is carried for whoever it was sent for.
CarriedForItsSender == \A k \in Ks : place[k] = "carried" => under[k] = sentfor[k]

\* What the machine sent is in the end carried, or the machine is told it was not. It rests on EachTold and
\* on the fairness, and on none of the four parts above: without one of those an envelope still ends
\* carried, for the wrong person, which CarriedForItsSender sees.
Ended == \A k \in Ks : (place[k] = "endpoint") ~> (place[k] \in {"carried", "told"})

=============================================================================
