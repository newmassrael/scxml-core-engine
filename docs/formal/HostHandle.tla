----------------------------- MODULE HostHandle -----------------------------
(***************************************************************************)
(* The door's table of the handles a host holds of what a machine keeps    *)
(* for it (docs/adr/0111, D3, "What the host holds, it ends by saying      *)
(* so"), beside the connectors of docs/adr/0115, D7.                       *)
(*                                                                         *)
(* Two kinds: a session, and a subscriber taken in a session (its scope),  *)
(* whose kind names delivery-ended. The host takes an entry before it      *)
(* tells the machine of the object; both then hold it. The host ends it by *)
(* Release, which posts released and ends its delivery, and a subscriber's *)
(* delivery by EndDelivery; the machine ends it by <sce:handle-end>        *)
(* (MachineEnd), after which the host's release answers ended and posts    *)
(* nothing. Ending a session ends every subscriber of it in the same step  *)
(* (EndScope), told by the session's one released, which counts them. An  *)
(* entry is free again only when both holders have let it go: the machine  *)
(* by taking its released or by its own end, the host by its release.      *)
(* The host's adapter runs an output for a handle only while its delivery  *)
(* has not ended (StartRun), the check and the latch one word. An end that *)
(* finds the inbox full is held in its entry and posted when there is      *)
(* room, before any later end of the entry. A host value dropped without   *)
(* its end ends the handle too, marked dropped (HostDropHandle). The run's *)
(* end (RunEnd) ends every handle the machine holds and posts nothing: the *)
(* machine lets go of every entry, each live value answers ended, and the  *)
(* ends in the inbox and those held are never taken.                       *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   HostEndsExplicitly: the host ends every handle by an explicit input;  *)
(*     a value of SCE's dropped without one is the host's violation of its *)
(*     contract (docs/adr/0115, D6), and a run whose trace reports one is  *)
(*     refused, since no behaviour here has it.                            *)
(*   LiveSpec: the machine takes what is in its inbox, and an end held is  *)
(*     posted when room comes again and again (strong fairness).           *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Cs,                 \* the session entries, 1..Cs
          Cb,                 \* the subscriber entries, Cs+1..Cs+Cb
          Q,                  \* the inbox's capacity
          OneWord,            \* a run's check and its latch are one word
          HoldWhenFull,       \* an end that finds the inbox full is held
          AnswerEnded,        \* a value whose end has happened answers ended
          ScopeEnds,          \* ending a scope ends every handle taken in it
          HostEndsExplicitly  \* the host's assumption, above

Sessions == 1..Cs
Subscribers == (Cs + 1)..(Cs + Cb)
Entries == Sessions \cup Subscribers

End(e, ev, how, n) == [h |-> e, ev |-> ev, how |-> how, scoped |-> n]

VARIABLES host,     \* the host's value: none, live, or ended (its end came another way)
          mach,     \* the machine holds the entry
          dlv,      \* the entry's delivery has ended
          scope,    \* the session a subscriber was taken in, 0 for a session
          runs,     \* the runs of an output for the entry in progress
          checked,  \* a run checked the delivery and has not yet latched
          inbox,    \* the ends posted to the machine, in order
          held,     \* the ends each entry holds while the inbox is full
          told,     \* the ends posted of the entry since it was taken
          late,     \* a run began after its delivery had ended
          lost,     \* an end was lost
          twice,    \* an end was posted twice
          dropped   \* an end was posted as dropped

vars == <<host, mach, dlv, scope, runs, checked, inbox, held, told, late, lost, twice, dropped>>

Init == /\ host = [e \in Entries |-> "none"]
        /\ mach = [e \in Entries |-> FALSE]
        /\ dlv = [e \in Entries |-> FALSE]
        /\ scope = [e \in Entries |-> 0]
        /\ runs = [e \in Entries |-> 0]
        /\ checked = [e \in Entries |-> FALSE]
        /\ inbox = <<>>
        /\ held = [e \in Entries |-> <<>>]
        /\ told = [e \in Entries |-> {}]
        /\ late = FALSE
        /\ lost = FALSE
        /\ twice = FALSE
        /\ dropped = FALSE

\* The subscribers taken in session s whose host value is live.
Scoped(s) == {e \in Subscribers : scope[e] = s /\ host[e] = "live"}

\* Ends of e, posted in order: into the inbox while it has room and e holds
\* none, held in e otherwise, or lost.
RECURSIVE Place(_, _, _, _)
Place(evs, q, h, l) ==
    IF evs = <<>> THEN [in |-> q, hd |-> h, lost |-> l]
    ELSE IF h = <<>> /\ Len(q) < Q THEN Place(Tail(evs), Append(q, Head(evs)), h, l)
    ELSE IF HoldWhenFull THEN Place(Tail(evs), q, Append(h, Head(evs)), l)
    ELSE Place(Tail(evs), q, h, TRUE)

Kinds(evs) == {evs[k].ev : k \in 1..Len(evs)}

\* The ends evs of entry e posted; an end of a kind already told of e since it
\* was taken is told twice.
Post(e, evs) ==
    LET placed == Place(evs, inbox, held[e], lost)
    IN /\ inbox' = placed.in
       /\ held' = [held EXCEPT ![e] = placed.hd]
       /\ lost' = placed.lost
       /\ twice' = (twice \/ Kinds(evs) \cap told[e] # {})
       /\ dropped' = (dropped \/ \E k \in 1..Len(evs) : evs[k].how = "dropped")

NoPost == UNCHANGED <<inbox, held, lost, twice, dropped>>

\* An entry no holder holds, no run uses and no end names.
Free(e) == /\ host[e] = "none" /\ ~mach[e] /\ runs[e] = 0 /\ ~checked[e]
           /\ held[e] = <<>> /\ \A k \in 1..Len(inbox) : inbox[k].h # e

\* The host takes a free entry, a subscriber's in a live session.
Take(e) ==
    /\ Free(e)
    /\ IF e \in Subscribers
       THEN \E s \in Sessions : /\ host[s] = "live" /\ mach[s]
                                /\ scope' = [scope EXCEPT ![e] = s]
       ELSE UNCHANGED scope
    /\ host' = [host EXCEPT ![e] = "live"]
    /\ mach' = [mach EXCEPT ![e] = TRUE]
    /\ dlv' = [dlv EXCEPT ![e] = FALSE]
    /\ told' = [told EXCEPT ![e] = {}]
    /\ UNCHANGED <<runs, checked, inbox, held, late, lost, twice, dropped>>

\* The end of the host's value of e, how: its delivery ended, and with it every
\* subscriber it scopes (EndScope); released posted, with a dropped value's
\* delivery-ended before it, unless the machine ended it first.
EndScope(e) == IF ScopeEnds /\ e \in Sessions THEN Scoped(e) ELSE {}

\* A handle ended with its scope, or by the machine, is told no end of its own:
\* its released counts as told.
HostEnd(e, how) ==
    LET ending == EndScope(e)
        first == IF how = "dropped" /\ e \in Subscribers /\ "delivery-ended" \notin told[e]
                 THEN <<End(e, "delivery-ended", how, 0)>> ELSE <<>>
        evs == first \o <<End(e, "released", how, Cardinality(ending))>>
    IN /\ host' = [x \in Entries |-> IF x = e THEN "none"
                                     ELSE IF x \in ending THEN "ended" ELSE host[x]]
       /\ dlv' = [x \in Entries |-> IF x = e \/ x \in ending THEN TRUE ELSE dlv[x]]
       /\ IF mach[e] THEN Post(e, evs) ELSE NoPost
       /\ told' = [x \in Entries |-> IF x = e /\ mach[e] THEN told[e] \cup Kinds(evs)
                                     ELSE IF x \in ending THEN told[x] \cup {"released"}
                                     ELSE told[x]]
       /\ UNCHANGED <<mach, scope, runs, checked, late>>

\* The host's release of a live value.
Release(e) == host[e] = "live" /\ HostEnd(e, "explicit")

\* The host lets go of a value whose end came another way: it answers ended and
\* posts nothing. Without AnswerEnded it is released again.
LetGo(e) ==
    /\ host[e] = "ended"
    /\ IF AnswerEnded
       THEN /\ host' = [host EXCEPT ![e] = "none"]
            /\ NoPost
            /\ UNCHANGED <<mach, dlv, scope, runs, checked, told, late>>
       ELSE HostEnd(e, "explicit")

\* A subscriber's delivery ended by the host while the handle may still be held.
EndDelivery(e) ==
    /\ e \in Subscribers /\ host[e] = "live" /\ ~dlv[e]
    /\ dlv' = [dlv EXCEPT ![e] = TRUE]
    /\ IF mach[e]
       THEN /\ Post(e, <<End(e, "delivery-ended", "explicit", 0)>>)
            /\ told' = [told EXCEPT ![e] = @ \cup {"delivery-ended"}]
       ELSE NoPost /\ UNCHANGED told
    /\ UNCHANGED <<host, mach, scope, runs, checked, late>>

\* <sce:handle-end>: the machine lets go of e, and of every subscriber it scopes;
\* their delivery ends, and the host's values of them answer ended.
MachineEnd(e) ==
    /\ mach[e]
    /\ LET ending == EndScope(e) \cup {e} IN
         /\ mach' = [x \in Entries |-> IF x \in ending THEN FALSE ELSE mach[x]]
         /\ dlv' = [x \in Entries |-> IF x \in ending THEN TRUE ELSE dlv[x]]
         /\ host' = [x \in Entries |-> IF x \in ending /\ host[x] = "live" THEN "ended" ELSE host[x]]
         /\ told' = [x \in Entries |-> IF x \in ending THEN told[x] \cup {"released"} ELSE told[x]]
    /\ NoPost
    /\ UNCHANGED <<scope, runs, checked, late>>

\* The machine takes the first end of its inbox; a released lets go of the entry
\* and of every subscriber the session scoped.
TakeEnd ==
    /\ inbox # <<>>
    /\ LET m == Head(inbox)
           ending == IF m.ev = "released"
                     THEN {m.h} \cup {x \in Subscribers : ScopeEnds /\ scope[x] = m.h /\ m.h \in Sessions}
                     ELSE {}
       IN mach' = [x \in Entries |-> IF x \in ending THEN FALSE ELSE mach[x]]
    /\ inbox' = Tail(inbox)
    /\ UNCHANGED <<host, dlv, scope, runs, checked, held, told, late, lost, twice, dropped>>

\* A held end posted once the inbox has room.
Flush(e) ==
    /\ held[e] # <<>> /\ Len(inbox) < Q
    /\ inbox' = Append(inbox, Head(held[e]))
    /\ held' = [held EXCEPT ![e] = Tail(@)]
    /\ UNCHANGED <<host, mach, dlv, scope, runs, checked, told, late, lost, twice, dropped>>

\* The adapter begins a run of an output for e: with OneWord, the check that the
\* delivery has not ended and the latch are one step; without it, two.
StartRun(e) ==
    /\ host[e] = "live" /\ ~dlv[e] /\ runs[e] = 0 /\ ~checked[e]
    /\ IF OneWord
       THEN /\ runs' = [runs EXCEPT ![e] = 1]
            /\ UNCHANGED checked
       ELSE /\ checked' = [checked EXCEPT ![e] = TRUE]
            /\ UNCHANGED runs
    /\ UNCHANGED <<host, mach, dlv, scope, inbox, held, told, late, lost, twice, dropped>>

Latch(e) ==
    /\ checked[e]
    /\ checked' = [checked EXCEPT ![e] = FALSE]
    /\ runs' = [runs EXCEPT ![e] = 1]
    /\ late' = (late \/ dlv[e])
    /\ UNCHANGED <<host, mach, dlv, scope, inbox, held, told, lost, twice, dropped>>

FinishRun(e) ==
    /\ runs[e] > 0
    /\ runs' = [runs EXCEPT ![e] = 0]
    /\ UNCHANGED <<host, mach, dlv, scope, checked, inbox, held, told, late, lost, twice, dropped>>

\* The host's value dropped without its end: the end is made and marked dropped.
HostDropHandle(e) == ~HostEndsExplicitly /\ host[e] = "live" /\ HostEnd(e, "dropped")

\* The run ends: the machine lets go of every entry and takes no end again, the
\* delivery of every entry a holder holds ends, every live value answers ended,
\* and what the inbox and the entries hold is never taken. A run of an output
\* in progress finishes as it would.
RunEnd ==
    /\ mach' = [x \in Entries |-> FALSE]
    /\ dlv' = [x \in Entries |-> dlv[x] \/ host[x] # "none" \/ mach[x]]
    /\ host' = [x \in Entries |-> IF host[x] = "live" THEN "ended" ELSE host[x]]
    /\ inbox' = <<>>
    /\ held' = [x \in Entries |-> <<>>]
    /\ UNCHANGED <<scope, runs, checked, told, late, lost, twice, dropped>>

Next == \/ TakeEnd
        \/ RunEnd
        \/ \E e \in Entries : \/ Take(e) \/ Release(e) \/ LetGo(e) \/ EndDelivery(e)
                              \/ MachineEnd(e) \/ Flush(e) \/ StartRun(e) \/ Latch(e)
                              \/ FinishRun(e) \/ HostDropHandle(e)

Spec == Init /\ [][Next]_vars

LiveSpec == Spec /\ WF_vars(TakeEnd) /\ \A e \in Entries : SF_vars(Flush(e))

\* No run of an output for a handle begins after its delivery ended: by
\* EndDelivery, by Release, or by the end of its scope.
NoRunAfterDeliveryEnded == ~late

\* No end is lost to a full inbox.
NoLostEnd == ~lost

\* Each end of a handle is posted at most once.
EndsOnce == ~twice

\* A subscriber is live only while the session it was taken in is.
ScopedEndWithScope == \A e \in Subscribers : host[e] = "live" => host[scope[e]] = "live"

\* Under HostEndsExplicitly no end is posted as dropped.
NoDroppedEnd == ~dropped

\* An end an entry holds reaches the inbox.
HeldPosted == \A e \in Entries : held[e] # <<>> ~> held[e] = <<>>

=============================================================================
