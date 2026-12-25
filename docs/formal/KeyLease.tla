------------------------------ MODULE KeyLease ------------------------------
(***************************************************************************)
(* The lease of one key as its holder counts it, beside the lease as the   *)
(* store records it (docs/adr/0248, D2 and D3). A process renews its lease *)
(* while it goes on with its work: it reads its clock, asks the store,     *)
(* waits its turn there, and hears later what came of it, or hears that    *)
(* the store failed. Between the two the store may have moved the end it   *)
(* records, and the process may have given the key up and been granted it  *)
(* again.                                                                  *)
(*                                                                         *)
(* What a holder judges by its own clock, whether it may still answer from *)
(* the state it holds, is right only while it counts its lease to no later *)
(* than the end the store records (NotLonger): another process waits for   *)
(* that end, so the key passes to nobody before the holder's own count is  *)
(* over (TakenWhenDue). And a process ends its session where the store     *)
(* refuses a renewal, so a refusal must be of the lease it holds and of no *)
(* other (LostWhenOver).                                                   *)
(*                                                                         *)
(* CheckpointWrite.tla has the lease beside the write it fences, and       *)
(* renews it in one step. Its clocks count two moments and its lease lasts *)
(* one of them, so a renewal by the holder moves no end there; here it     *)
(* does.                                                                   *)
(*                                                                         *)
(* now is the time. Each process's clock lags it, by as much as it will,   *)
(* and never runs back. The store records the lease it granted last: its   *)
(* fence, the process it names, 0 when it was given up, and its end by the *)
(* clock of the process that took or renewed it. A process holds the lease *)
(* of a fence, or none, and counts it from the moment it read for its      *)
(* grant or for the last renewal it was told of.                           *)
(*                                                                         *)
(* The parts, each a constant TRUE in the protocol, and each taken out by  *)
(* a run that must find what it breaks:                                    *)
(*   FromAsked            a renewal counts from the moment read before the *)
(*                        store was asked, not from when its answer came   *)
(*   FailureMovesNothing  a renewal that failed leaves the holder's count  *)
(*                        as it was, though the store may have kept it     *)
(*   OfTheFenceAsked      an answer is about the lease it was asked for,   *)
(*                        and about none granted since                     *)
(*   OneAtATime           a process asks for no renewal while one is out   *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A call of the store is one transaction: a grant, a renewal and a      *)
(*     release are each a step, judged by the fence and the end recorded   *)
(*     (the store's rules/lease.rs, proved by Verus).                      *)
(*   A call that failed is made by nobody later: what the store did not    *)
(*     keep by then, it does not keep.                                     *)
(*   A clock lags time and never runs back for one process.                *)
(*   A process that stops and starts again under its own name is           *)
(*     CheckpointWrite's to show.                                          *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    \* the last moment the time counts to
    \* @type: Int;
    MaxTime,
    \* how long a lease lasts
    \* @type: Int;
    Term,
    \* the leases granted on the key
    \* @type: Int;
    MaxFence,
    \* @type: Bool;
    FromAsked,
    \* @type: Bool;
    FailureMovesNothing,
    \* @type: Bool;
    OfTheFenceAsked,
    \* @type: Bool;
    OneAtATime

VARIABLES
    \* the time, and the clock of each process
    \* @type: Int;
    now,
    \* @type: Int -> Int;
    clock,
    \* the lease the store recorded last: its fence, the process it names and its end, both 0 once
    \* it was given up
    \* @type: Int;
    fence,
    \* @type: Int;
    lessee,
    \* @type: Int;
    until,
    \* the fence of the lease each process holds, 0 for none, and the moment it counts it from
    \* @type: Int -> Int;
    held,
    \* @type: Int -> Int;
    from,
    \* the renewals each process asked for and heard nothing of: the fence each is asked for, the
    \* moment read before it was asked, and what the store has done of it so far
    \* @type: Int -> Set({f: Int, at: Int, store: Str});
    asks

vars == <<now, clock, fence, lessee, until, held, from, asks>>

\* Two processes: one that holds the key and one that would take it, each in turn.
Procs == 1..2

Init ==
    /\ now = 1 /\ clock = [p \in Procs |-> 1]
    /\ fence = 0 /\ lessee = 0 /\ until = 0
    /\ held = [p \in Procs |-> 0] /\ from = [p \in Procs |-> 0]
    /\ asks = [p \in Procs |-> {}]

-----------------------------------------------------------------------------
Time ==
    /\ now < MaxTime /\ now' = now + 1
    /\ UNCHANGED <<clock, fence, lessee, until, held, from, asks>>

Clock(p) ==
    /\ clock[p] < now /\ clock' = [clock EXCEPT ![p] = @ + 1]
    /\ UNCHANGED <<now, fence, lessee, until, held, from, asks>>

\* p takes the key: the store holds no lease of it, or one that ended by p's clock, or one that
\* names p itself, which p holds no more. A renewal p asked for an earlier lease may still be out.
Take(p) ==
    /\ held[p] = 0 /\ fence < MaxFence
    /\ lessee \in {0, p} \/ clock[p] >= until
    /\ fence' = fence + 1 /\ lessee' = p /\ until' = clock[p] + Term
    /\ held' = [held EXCEPT ![p] = fence + 1] /\ from' = [from EXCEPT ![p] = clock[p]]
    /\ UNCHANGED <<now, clock, asks>>

\* p gives up the lease it holds, whatever it is waiting to hear of it.
GiveUp(p) ==
    /\ held[p] # 0
    /\ held' = [held EXCEPT ![p] = 0] /\ from' = [from EXCEPT ![p] = 0]
    /\ IF held[p] = fence THEN lessee' = 0 /\ until' = 0 ELSE UNCHANGED <<lessee, until>>
    /\ UNCHANGED <<now, clock, fence, asks>>

\* The store refuses a write of p by its fence: the key was granted again since.
Fenced(p) ==
    /\ held[p] # 0 /\ held[p] # fence
    /\ held' = [held EXCEPT ![p] = 0] /\ from' = [from EXCEPT ![p] = 0]
    /\ UNCHANGED <<now, clock, fence, lessee, until, asks>>

\* p reads its clock and asks for its lease to be renewed.
Ask(p) ==
    /\ held[p] # 0
    /\ Cardinality(asks[p]) < (IF OneAtATime THEN 1 ELSE 2)
    /\ asks' = [asks EXCEPT ![p] = @ \cup {[f |-> held[p], at |-> clock[p], store |-> "waits"]}]
    /\ UNCHANGED <<now, clock, fence, lessee, until, held, from>>

\* The store's transaction: it renews the lease it holds, for its fence and before its end, to
\* Term from the moment p read; and refuses any other.
Judge(p, a) ==
    /\ a.store = "waits"
    /\ LET renews == a.f = fence /\ lessee = p /\ a.at < until IN
       /\ asks' = [asks EXCEPT ![p] =
              (@ \ {a}) \cup {[a EXCEPT !.store = IF renews THEN "kept" ELSE "refused"]}]
       /\ until' = IF renews THEN a.at + Term ELSE until
    /\ UNCHANGED <<now, clock, fence, lessee, held, from>>

\* Whether an answer to a is of the lease p holds.
\* @type: (Int, {f: Int, at: Int, store: Str}) => Bool;
OfHeld(p, a) == held[p] # 0 /\ (OfTheFenceAsked => held[p] = a.f)

\* p hears what the store answered.
Hear(p, a) ==
    /\ a.store # "waits"
    /\ asks' = [asks EXCEPT ![p] = @ \ {a}]
    /\ IF ~OfHeld(p, a) THEN UNCHANGED <<held, from>>
       ELSE IF a.store = "kept"
       THEN from' = [from EXCEPT ![p] = IF FromAsked THEN a.at ELSE clock[p]] /\ UNCHANGED held
       ELSE held' = [held EXCEPT ![p] = 0] /\ from' = [from EXCEPT ![p] = 0]
    /\ UNCHANGED <<now, clock, fence, lessee, until>>

\* p hears that the store failed: it never came to the renewal, or it kept it and failed as it made
\* that durable, which p cannot tell apart.
Fail(p, a) ==
    /\ asks' = [asks EXCEPT ![p] = @ \ {a}]
    /\ from' = IF FailureMovesNothing \/ ~OfHeld(p, a) THEN from ELSE [from EXCEPT ![p] = a.at]
    /\ UNCHANGED <<now, clock, fence, lessee, until, held>>

Next ==
    \/ Time
    \/ \E p \in Procs :
         \/ Clock(p) \/ Take(p) \/ GiveUp(p) \/ Fenced(p) \/ Ask(p)
         \/ \E a \in asks[p] : Judge(p, a) \/ Hear(p, a) \/ Fail(p, a)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* The holder of the lease the store records counts it to no later than the end recorded.
NotLonger == \A p \in Procs : (held[p] # 0 /\ held[p] = fence) => from[p] + Term <= until

\* The key is granted again only once its holder's count of the lease is over in time, or once the
\* holder holds it no more.
TakenWhenDue == [][fence' # fence =>
    \A p \in Procs : (held[p] # 0 /\ held[p] = fence) => now >= from[p] + Term]_vars

\* A process holds the lease the store has in its name until that ended by its clock: nothing it
\* hears of another lease takes it away.
LostWhenOver == [][\A p \in Procs :
    (held[p] # 0 /\ held'[p] = 0) => (fence' # held[p] \/ lessee' # p \/ clock[p] >= until)]_vars

=============================================================================
