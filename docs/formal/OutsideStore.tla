------------------------------ MODULE OutsideStore ------------------------------
(***************************************************************************)
(* An outside store kept in step both ways (docs/adr/0243, D9): a pulled   *)
(* change appended once with its cursor in one write, and a fact carried   *)
(* out once under a key drawn from its position.                           *)
(*                                                                         *)
(* The source holds items that change; each change is an item and its      *)
(* version, with a place in the source's order, and a change may become    *)
(* visible after one placed above it. The observing session pulls: a read  *)
(* of the visible changes past its cursor, answered with the source's      *)
(* horizon as the next cursor, and a write that appends each change whose  *)
(* identity the stream does not hold, with the cursor, judged by the       *)
(* session's fence. The deciding session says facts; the follower takes    *)
(* one only where its configuration takes it, calls the outside server for *)
(* it under a key, keeps the request until the call is answered, and says  *)
(* the answer in the write that ends the call. The server applies a        *)
(* request once per key and answers a repeat from its record. Two          *)
(* processes take over each other's sessions, a process may stop between  *)
(* any two steps, and a session may be made again under a new incarnation. *)
(* Each part can be switched off, and TLC must then find a violation.      *)
(*                                                                         *)
(* Taken as given (docs/adr/0243, D7):                                     *)
(*   The store of EventJournal: a write is atomic and durable, judged by   *)
(*   the lease's fence inside it; a position is given once.                *)
(*   The source's cursor is its horizon: every change placed at or below   *)
(*   it is visible when it is answered.                                    *)
(*   The server keeps a key for as long as the run lasts (its window).     *)
(*   The seam's body keeps its contract.                                   *)
(*   LiveSpec: a change becomes visible, a lease is taken where none is    *)
(*   held, a session's steps go on, and the network fails a bounded number *)
(*   of times.                                                             *)
(*                                                                         *)
(* Not modelled: a cursor the source no longer serves (D2), the valid      *)
(* time (D4), and the store's identity in the key, which is argued: the    *)
(* model holds one store, which never gives a position twice.              *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS
    \* processes, items of the source, versions of an item, facts said
    NProc,
    NItem,
    NVer,
    NFact,
    \* takes of a lease past the first, stops of a process, sessions made again,
    \* calls the network fails
    MaxTake,
    MaxCrash,
    MaxRemake,
    MaxLost,
    \* the cursor is kept by the write that appends the page
    CursorInWrite,
    \* the identity of an observed entry holds the source's version
    Version,
    \* the store appends a change whose identity the stream does not hold, and only that
    Identity,
    \* the next cursor is the source's horizon, not the newest change read
    SourceHorizon,
    \* a follower is handed an entry only where its configuration takes it
    Readiness,
    \* the call's key is drawn from the fact, not from the invocation's start
    FactKey,
    \* the fact's key holds no incarnation of the session
    KeyOutlivesSession,
    \* the request is kept until the fact's call is answered
    KeptUntilAnswered,
    \* the answer is said by the write that ends the call
    AnswerInWrite

Procs == 1..NProc
Items == 1..NItem
Vers == 1..NVer
Changes == Items \X Vers
Facts == 1..NFact
Bodies == 1..2
Watch == "watch"
Carry == "carry"
Sess == {Watch, Carry}

Min(a, b) == IF a <= b THEN a ELSE b
Max(S) == CHOOSE m \in S : \A x \in S : x <= m

NoPage == [on |-> FALSE, changes |-> {}, next |-> 0]
NoRun == [on |-> FALSE, f |-> 0, k |-> <<0, 0, 0>>, b |-> 0, srv |-> "none"]

VARIABLES
    \* the lease of each session, and each process's copy of it
    fence,
    hold,
    \* the source: the changes made, in its order, and the places visible
    made,
    vis,
    \* the observing session's cursor, kept in its checkpoint
    cursor,
    \* how many entries the stream holds of each change
    count,
    \* a page a process read and has not written; one appended apart from its cursor
    page,
    staged,
    \* the facts the deciding session said, at positions 1..said
    said,
    \* the follower's checkpoint: the position taken, the fact whose call runs, whether it
    \* waits to start again, the starts made, the delivered mark
    pos,
    call,
    waiting,
    starts,
    mark,
    \* the follower session's incarnation
    inc,
    \* the requests the host keeps, each a key and a body
    kept,
    \* each process's call in flight, and an answer said whose call is not yet ended
    runner,
    ended,
    \* the server: the keys it applied, how often each fact was applied, what was sent
    srvkeys,
    applied,
    sent,
    \* how often each fact's answer was said in the follower's journal
    told,
    crashes,
    remade,
    lost

vars == <<fence, hold, made, vis, cursor, count, page, staged, said, pos, call, waiting,
          starts, mark, inc, kept, runner, ended, srvkeys, applied, sent, told, crashes,
          remade, lost>>

Init ==
    /\ fence = [s \in Sess |-> 0]
    /\ hold = [p \in Procs |-> [s \in Sess |-> 0]]
    /\ made = << >>
    /\ vis = {}
    /\ cursor = 0
    /\ count = [c \in Changes |-> 0]
    /\ page = [p \in Procs |-> NoPage]
    /\ staged = [p \in Procs |-> {}]
    /\ said = 0
    /\ pos = 0
    /\ call = 0
    /\ waiting = FALSE
    /\ starts = 0
    /\ mark = 0
    /\ inc = 1
    /\ kept = {}
    /\ runner = [p \in Procs |-> NoRun]
    /\ ended = [p \in Procs |-> FALSE]
    /\ srvkeys = {}
    /\ applied = [f \in Facts |-> 0]
    /\ sent = {}
    /\ told = [f \in Facts |-> 0]
    /\ crashes = 0
    /\ remade = 0
    /\ lost = 0

Holder(p, s) == hold[p][s] # 0 /\ hold[p][s] = fence[s]

\* A process takes a session's lease, and loads it: what it held of it before is gone.
Take(p, s) ==
    /\ fence[s] < 1 + MaxTake + crashes + remade
    /\ fence[s] = 0 \/ hold[p][s] # fence[s]
    /\ fence' = [fence EXCEPT ![s] = @ + 1]
    /\ hold' = [hold EXCEPT ![p][s] = fence[s] + 1]
    /\ IF s = Watch
       THEN /\ page' = [page EXCEPT ![p] = NoPage]
            /\ staged' = [staged EXCEPT ![p] = {}]
            /\ UNCHANGED <<runner, ended>>
       ELSE /\ runner' = [runner EXCEPT ![p] = NoRun]
            /\ ended' = [ended EXCEPT ![p] = FALSE]
            /\ UNCHANGED <<page, staged>>
    /\ UNCHANGED <<made, vis, cursor, count, said, pos, call, waiting, starts, mark, inc, kept,
                   srvkeys, applied, sent, told, crashes, remade, lost>>

\* A process stops: what it held in memory is gone, and the store keeps what it wrote.
Crash(p) ==
    /\ crashes < MaxCrash
    /\ crashes' = crashes + 1
    /\ hold' = [hold EXCEPT ![p] = [s \in Sess |-> 0]]
    /\ page' = [page EXCEPT ![p] = NoPage]
    /\ staged' = [staged EXCEPT ![p] = {}]
    /\ runner' = [runner EXCEPT ![p] = NoRun]
    /\ ended' = [ended EXCEPT ![p] = FALSE]
    /\ UNCHANGED <<fence, made, vis, cursor, count, said, pos, call, waiting, starts, mark, inc,
                   kept, srvkeys, applied, sent, told, remade, lost>>

-----------------------------------------------------------------------------
\* The source.

\* An item changes: its next version, placed after every change made before it.
Make(i) ==
    LET v == Cardinality({k \in 1..Len(made) : made[k][1] = i}) + 1
    IN /\ v <= NVer
       /\ made' = Append(made, <<i, v>>)
       /\ UNCHANGED <<fence, hold, vis, cursor, count, page, staged, said, pos, call, waiting,
                      starts, mark, inc, kept, runner, ended, srvkeys, applied, sent, told,
                      crashes, remade, lost>>

\* A change becomes visible, perhaps after one placed above it.
Show(k) ==
    /\ k \notin vis
    /\ vis' = vis \cup {k}
    /\ UNCHANGED <<fence, hold, made, cursor, count, page, staged, said, pos, call, waiting,
                   starts, mark, inc, kept, runner, ended, srvkeys, applied, sent, told,
                   crashes, remade, lost>>

\* The source's horizon: the last place at or below which every change is visible.
Shown(n) == \A j \in 1..n : j \in vis
Settled == CHOOSE n \in 0..Len(made) : Shown(n) /\ (n = Len(made) \/ ~Shown(n + 1))

-----------------------------------------------------------------------------
\* The pull (D2, D3).

\* Whether the stream holds the identity of change c.
Held(c) ==
    /\ Identity
    /\ IF Version THEN count[c] >= 1 ELSE \E v \in Vers : count[<<c[1], v>>] >= 1

Appended(cs) == [c \in Changes |-> IF c \in cs /\ ~Held(c) THEN Min(count[c] + 1, 2) ELSE count[c]]

\* A waiting call answers the visible changes past the cursor, and the next cursor.
PullRead(p) ==
    /\ Holder(p, Watch)
    /\ ~page[p].on
    /\ staged[p] = {}
    /\ LET read == {k \in vis : k > cursor}
       IN page' = [page EXCEPT ![p] =
                     [on |-> TRUE,
                      changes |-> {made[k] : k \in read},
                      next |-> IF SourceHorizon THEN Settled ELSE Max(read \cup {cursor})]]
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, staged, said, pos, call, waiting,
                   starts, mark, inc, kept, runner, ended, srvkeys, applied, sent, told,
                   crashes, remade, lost>>

\* The write that keeps the checkpoint of the macrostep that took the completion: its page's
\* changes and the cursor, judged by the fence. Without CursorInWrite the cursor is written
\* first, by a write of its own.
PullWrite(p) ==
    /\ Holder(p, Watch)
    /\ page[p].on
    /\ page' = [page EXCEPT ![p] = NoPage]
    /\ cursor' = page[p].next
    /\ IF CursorInWrite
       THEN /\ count' = Appended(page[p].changes)
            /\ UNCHANGED staged
       ELSE /\ staged' = [staged EXCEPT ![p] = page[p].changes]
            /\ UNCHANGED count
    /\ UNCHANGED <<fence, hold, made, vis, said, pos, call, waiting, starts, mark, inc, kept,
                   runner, ended, srvkeys, applied, sent, told, crashes, remade, lost>>

PullAppend(p) ==
    /\ Holder(p, Watch)
    /\ staged[p] # {}
    /\ count' = Appended(staged[p])
    /\ staged' = [staged EXCEPT ![p] = {}]
    /\ UNCHANGED <<fence, hold, made, vis, cursor, page, said, pos, call, waiting, starts, mark,
                   inc, kept, runner, ended, srvkeys, applied, sent, told, crashes, remade,
                   lost>>

-----------------------------------------------------------------------------
\* The outbox (D1, D5, D6).

\* The deciding session says a fact at the next position of its journal.
Say ==
    /\ said < NFact
    /\ said' = said + 1
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, pos, call, waiting,
                   starts, mark, inc, kept, runner, ended, srvkeys, applied, sent, told,
                   crashes, remade, lost>>

\* The key of a call made for fact f: from the fact (with or without the incarnation), or
\* from the invocation's incarnation and start (ADR 0150 D6).
Key(f) ==
    IF FactKey
    THEN <<IF KeyOutlivesSession THEN 0 ELSE inc, f, 0>>
    ELSE <<inc, f, starts>>

\* The follower is handed the next fact. Where its configuration takes the journal it enters
\* the state that calls; elsewhere the reader holds the fact, and without Readiness the fact
\* is handed anyway, enables no transition and is discarded, its position passed. The write
\* that takes a later entry drops the kept request of the fact the follower left.
TakeFact(p) ==
    /\ Holder(p, Carry)
    /\ ~ended[p]
    /\ pos < said
    /\ IF call = 0 /\ ~waiting
       THEN /\ call' = pos + 1
            /\ kept' = {r \in kept : r[1][2] > pos}
       ELSE /\ ~Readiness
            /\ UNCHANGED <<call, kept>>
    /\ pos' = pos + 1
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, waiting, starts,
                   mark, inc, runner, ended, srvkeys, applied, sent, told, crashes, remade,
                   lost>>

\* The host's runner starts the running call, at the state's entry or at a restore: under its
\* key, with the request kept under that key, or one made and kept now.
Start(p) ==
    /\ Holder(p, Carry)
    /\ call # 0
    /\ ~runner[p].on
    /\ ~ended[p]
    /\ LET k == Key(call)
       IN IF \E r \in kept : r[1] = k
          THEN /\ runner' = [runner EXCEPT ![p] =
                               [on |-> TRUE, f |-> call, k |-> k,
                                b |-> (CHOOSE r \in kept : r[1] = k)[2], srv |-> "unsent"]]
               /\ UNCHANGED kept
          ELSE \E b \in Bodies :
                 /\ runner' = [runner EXCEPT ![p] =
                                 [on |-> TRUE, f |-> call, k |-> k, b |-> b, srv |-> "unsent"]]
                 /\ kept' = kept \cup {<<k, b>>}
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, call, waiting,
                   starts, mark, inc, ended, srvkeys, applied, sent, told, crashes, remade,
                   lost>>

\* The request reaches the server, which applies it once per key and answers a repeat from
\* its record. A runner of a process that lost the lease still sends.
Send(p) ==
    /\ runner[p].on
    /\ runner[p].srv = "unsent"
    /\ sent' = sent \cup {<<runner[p].k, runner[p].b>>}
    /\ IF runner[p].k \in srvkeys
       THEN UNCHANGED <<srvkeys, applied>>
       ELSE /\ srvkeys' = srvkeys \cup {runner[p].k}
            /\ applied' = [applied EXCEPT ![runner[p].f] = Min(@ + 1, 2)]
    /\ runner' = [runner EXCEPT ![p].srv = "answered"]
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, call, waiting,
                   starts, mark, inc, kept, ended, told, crashes, remade, lost>>

\* The exchange ends transient: no answer came, before or after the server applied it.
Lost(p) ==
    /\ runner[p].on
    /\ runner[p].srv \in {"unsent", "answered"}
    /\ lost < MaxLost
    /\ lost' = lost + 1
    /\ runner' = [runner EXCEPT ![p].srv = "transient"]
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, call, waiting,
                   starts, mark, inc, kept, ended, srvkeys, applied, sent, told, crashes,
                   remade>>

\* The completion is taken by the holder. An answer is said in the follower's journal by the
\* write that ends the call and moves the delivered mark; without AnswerInWrite it is said by
\* a write of its own, before the one that ends the call. A transient end leads the document
\* to wait and start again; without KeptUntilAnswered the kept request is dropped there.
Complete(p) ==
    /\ Holder(p, Carry)
    /\ runner[p].on
    /\ runner[p].srv \in {"answered", "transient"}
    /\ runner[p].f = call
    /\ runner' = [runner EXCEPT ![p] = NoRun]
    /\ IF runner[p].srv = "answered"
       THEN /\ told' = [told EXCEPT ![call] = Min(@ + 1, 2)]
            /\ IF AnswerInWrite
               THEN /\ call' = 0
                    /\ mark' = pos
                    /\ UNCHANGED ended
               ELSE /\ ended' = [ended EXCEPT ![p] = TRUE]
                    /\ UNCHANGED <<call, mark>>
            /\ UNCHANGED <<waiting, kept>>
       ELSE /\ call' = 0
            /\ waiting' = TRUE
            /\ kept' = IF KeptUntilAnswered THEN kept ELSE {r \in kept : r[1] # runner[p].k}
            /\ UNCHANGED <<told, mark, ended>>
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, starts, inc,
                   srvkeys, applied, sent, crashes, remade, lost>>

\* Without AnswerInWrite: the write that ends a call whose answer was said.
EndCall(p) ==
    /\ Holder(p, Carry)
    /\ ended[p]
    /\ ended' = [ended EXCEPT ![p] = FALSE]
    /\ call' = 0
    /\ mark' = pos
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, waiting,
                   starts, inc, kept, runner, srvkeys, applied, sent, told, crashes, remade,
                   lost>>

\* The document's next start of the call for the fact it holds: a new start of the invocation.
Again(p) ==
    /\ Holder(p, Carry)
    /\ waiting
    /\ waiting' = FALSE
    /\ call' = pos
    /\ starts' = IF FactKey THEN starts ELSE starts + 1
    /\ UNCHANGED <<fence, hold, made, vis, cursor, count, page, staged, said, pos, mark, inc,
                   kept, runner, ended, srvkeys, applied, sent, told, crashes, remade, lost>>

\* The follower session is made again from its checkpoint, under a new incarnation: its lease
\* and the calls of the one before end.
Remake ==
    /\ remade < MaxRemake
    /\ remade' = remade + 1
    /\ inc' = inc + 1
    /\ hold' = [p \in Procs |-> [hold[p] EXCEPT ![Carry] = 0]]
    /\ runner' = [p \in Procs |-> NoRun]
    /\ ended' = [p \in Procs |-> FALSE]
    /\ UNCHANGED <<fence, made, vis, cursor, count, page, staged, said, pos, call, waiting,
                   starts, mark, kept, srvkeys, applied, sent, told, crashes, lost>>

-----------------------------------------------------------------------------
Next ==
    \/ \E p \in Procs, s \in Sess : Take(p, s)
    \/ \E p \in Procs :
          \/ Crash(p)
          \/ PullRead(p) \/ PullWrite(p) \/ PullAppend(p)
          \/ TakeFact(p) \/ Start(p) \/ Send(p) \/ Lost(p) \/ Complete(p) \/ EndCall(p)
          \/ Again(p)
    \/ \E i \in Items : Make(i)
    \/ \E k \in 1..Len(made) : Show(k)
    \/ Say
    \/ Remake

Spec == Init /\ [][Next]_vars

\* A change becomes visible, a lease is taken where none is held, and each session's steps go
\* on: what the progress of the pull and of the outbox stands on. The network's failures, the
\* stops and the sessions made again are bounded by the constants.
Fair ==
    /\ \A s \in Sess : WF_vars(\E p \in Procs : Take(p, s))
    /\ WF_vars(\E k \in 1..Len(made) : Show(k))
    /\ WF_vars(\E p \in Procs : PullRead(p))
    /\ WF_vars(\E p \in Procs : PullWrite(p))
    /\ WF_vars(\E p \in Procs : PullAppend(p))
    /\ WF_vars(\E p \in Procs : TakeFact(p))
    /\ WF_vars(\E p \in Procs : Start(p))
    /\ WF_vars(\E p \in Procs : Send(p))
    /\ WF_vars(\E p \in Procs : Complete(p))
    /\ WF_vars(\E p \in Procs : EndCall(p))
    /\ WF_vars(\E p \in Procs : Again(p))

LiveSpec == Spec /\ Fair

-----------------------------------------------------------------------------
\* No (origin, version) is two entries of the stream.
PulledOnce == \A c \in Changes : count[c] <= 1

\* Every change placed at or below the kept cursor is an entry.
NoChangeMissed == \A k \in 1..Len(made) : k <= cursor => count[made[k]] >= 1

\* The server applies each fact's call at most once (within its window, which here is the run).
AppliedOnce == \A f \in Facts : applied[f] <= 1

\* Every request sent under one key has one body.
SameBytes == \A r, q \in sent : r[1] = q[1] => r[2] = q[2]

\* Each fact's answer is said once in the follower's journal.
AnsweredOnce == \A f \in Facts : told[f] <= 1

\* The delivered mark passes no fact whose call is unanswered.
NonePassed == \A f \in Facts : f <= mark => told[f] >= 1

\* Each change made is in the end an entry of the stream.
EveryChangeObserved ==
    \A c \in Changes : (\E k \in 1..Len(made) : made[k] = c) ~> (count[c] >= 1)

\* Each fact said is in the end answered in the follower's journal.
EveryFactAnswered == \A f \in Facts : (f <= said) ~> (told[f] >= 1)

=============================================================================
