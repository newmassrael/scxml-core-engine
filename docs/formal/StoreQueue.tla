------------------------------ MODULE StoreQueue ------------------------------
(***************************************************************************)
(* The store binding of ADR 0182: the sessions of two pools of one store   *)
(* send to each other through it.                                          *)
(*                                                                         *)
(* The sending sessions are keys of one machine, the receiving sessions    *)
(* keys of another, and each session is run by the process that holds its  *)
(* lease; another process may take a lease over at any time, and a process *)
(* may stop at any moment, losing all it holds in memory (its leases, its  *)
(* sessions, its reader and its window). The store and every checkpoint in *)
(* it are durable.                                                         *)
(*                                                                         *)
(* A sending session sends in a macrostep: the send is admitted against    *)
(* the window (D6), a transaction begins and the store gives the row the   *)
(* queue's next position, and the write that keeps the session's           *)
(* checkpoint appends the row in the same transaction, judged whole by the *)
(* lease's fence (D2). The row carries the sending session and the         *)
(* receiving key the sender's process wrote. Transactions commit in        *)
(* another order than their positions, so a reader reads only up to the    *)
(* HORIZON, the position below which nothing can still appear (ADR 0114    *)
(* D3).                                                                    *)
(*                                                                         *)
(* The reader of each process hands every key it holds the rows of that    *)
(* key in the order of their positions (D3). A receiving session takes a   *)
(* row in, dropping one at or below the position it keeps, and the write   *)
(* of its checkpoint keeps that position with what the row did. A session  *)
(* the pool drops before a durable checkpoint held what it took in is      *)
(* loaded again from its checkpoint, and is handed again from the reader's *)
(* MARK: the position through which every row was taken in by a durable    *)
(* checkpoint of its key. A reader that starts reads on from the mark, and *)
(* the rows at or below it are deleted.                                    *)
(*                                                                         *)
(* A process admits a send while the depth it last read and the places its *)
(* own sessions hold are below the window. A place is held from the admit  *)
(* until the mark passes the row, and given back when the write is         *)
(* refused. A queue then holds at most the window times the processes, the *)
(* bound D6 states.                                                        *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in the protocol, and each taken *)
(* out by a run that must find what it breaks:                             *)
(*   SameTransaction     the row is appended by the write that keeps the   *)
(*                       sender's checkpoint, not by a write of its own    *)
(*   Fence               a write, a sender's or a receiver's, is judged    *)
(*                       by the lease's fence                              *)
(*   PositionWithEffect  a receiving session's position is written with    *)
(*                       what the row did, not by a later write            *)
(*   DropRepeat          a receiving session drops a row at or below its   *)
(*                       position                                          *)
(*   Horizon             a reader reads up to the horizon, and the mark    *)
(*                       never passes it                                   *)
(*   DurableMark         the mark passes only what a durable checkpoint    *)
(*                       took in, not what was handed                      *)
(*   DeleteBelowMark     a row is deleted only below the mark, not once a  *)
(*                       session took it in                                *)
(*   InOrder             a session dropped is handed again from the mark,  *)
(*                       before any later row of its key                   *)
(*   StorePosition       a repeat is told by the position the store gave   *)
(*                       the row, not by a number its sending session      *)
(*                       gave it under its machine's name (below)          *)
(*   WindowBound         a send is refused while the window is full        *)
(*   PlacesToMark        a place is held until the mark passes the row,    *)
(*                       not given back once the row is appended           *)
(*                                                                         *)
(* Without StorePosition each sending session numbers its own sends, and a *)
(* receiving session keeps one number for the sending machine, as a router *)
(* keeps durable receipt per peer name: two sessions' rows are one stream, *)
(* the second session's first row is dropped as a repeat of the first's,   *)
(* and the mark passes it as an acknowledgement would. It is the failure   *)
(* ADR 0182 step 1 refused (the test of two senders under one name in      *)
(* backends/rust/mesh/src/checkpoint.rs). With it, the rows of every       *)
(* sending session are one sequence of positions, and the sender's         *)
(* (machine, key), which the store writes from the write's own session     *)
(* (D4), is what names a stream of the promise.                            *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A write is atomic and durable, and its fence is judged inside it.     *)
(*   A position is given once, above every one before, as a transaction    *)
(*     begins.                                                             *)
(*   A process that stops ends the transactions it had under way           *)
(*     (EventJournal's Release).                                           *)
(*   The store writes a row's sending session from the session its write   *)
(*     was judged under (D4); no session writes another's row.             *)
(*   One process runs one macrostep of a session at a time.                *)
(*   LiveSpec: a transaction under way ends, a key whose lease nobody      *)
(*     holds is taken, and a reader, a session's checkpoint, the mark,     *)
(*     the deletion and a process's reading of the depth go on.            *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    \* processes, sending sessions, receiving keys
    \* @type: Int;
    NProc,
    \* @type: Int;
    NSend,
    \* @type: Int;
    NKeys,
    \* the sends of one sending session
    \* @type: Int;
    MaxSend,
    \* the processes that stop, the fence a lease is taken over below, the sessions dropped
    \* @type: Int;
    MaxCrash,
    \* @type: Int;
    MaxFence,
    \* @type: Int;
    MaxDrop,
    \* the window of one process (D6)
    \* @type: Int;
    Window,
    \* the parts
    \* @type: Bool;
    SameTransaction,
    \* @type: Bool;
    Fence,
    \* @type: Bool;
    PositionWithEffect,
    \* @type: Bool;
    DropRepeat,
    \* @type: Bool;
    Horizon,
    \* @type: Bool;
    DurableMark,
    \* @type: Bool;
    DeleteBelowMark,
    \* @type: Bool;
    InOrder,
    \* two_senders_under_one_name_share_one_durable_stream_and_one_loses_its_envelope, without it
    \* @type: Bool;
    StorePosition,
    \* @type: Bool;
    WindowBound,
    \* @type: Bool;
    PlacesToMark

ASSUME NProc >= 1 /\ Window >= 1 /\ MaxFence >= 1

Procs == 1..NProc
Snd == 1..NSend
Keys == 1..NKeys
Streams == Snd \X Keys
MaxPos == NSend * MaxSend * 2

\* The process that holds a lease at the start: the sending and the receiving sessions are spread
\* over the processes so that a send crosses from one process to another.
SOwner(s) == ((s - 1) % NProc) + 1
ROwner(k) == (k % NProc) + 1

\* A receiving session that took nothing in, and the checkpoint of one.
NoMem == [seq |-> <<>>, pos |-> 0]

VARIABLES
    \* a sending session's lease, each process's copy of it (0: not held), and the session as a
    \* process has it: the key each of its sends went to, in order
    \* @type: Int -> Int;
    fS,
    \* @type: Int -> (Int -> Int);
    hS,
    \* @type: Int -> (Int -> Seq(Int));
    sm,
    \* the sending session's checkpoint
    \* @type: Int -> Seq(Int);
    sck,
    \* the transactions under way, each with the row it appends, and the queue's next position
    \* @type: Set({p: Int, s: Int, k: Int, m: Int, num: Int, pos: Int, f: Int});
    open,
    \* @type: Int;
    nextpos,
    \* the rows in the queue: a row is of the sending session s, to the receiving key k, the m-th
    \* of that stream and the num-th the session sent
    \* @type: Set({pos: Int, s: Int, k: Int, m: Int, num: Int});
    queue,
    \* every row ever appended (a history variable)
    \* @type: Set({pos: Int, s: Int, k: Int, m: Int, num: Int});
    made,
    \* rows whose checkpoint was written and that are not appended yet, by the process that owes the
    \* append (not SameTransaction)
    \* @type: Int -> Set({pos: Int, s: Int, k: Int, m: Int, num: Int});
    pend,
    \* a receiving key's lease and each process's copy of it
    \* @type: Int -> Int;
    fR,
    \* @type: Int -> (Int -> Int);
    hR,
    \* the receiving session as a process has it, and its checkpoint: what it took in, each as
    \* <<sending session, number in the stream>>, and the position it keeps
    \* @type: Int -> (Int -> {seq: Seq(<<Int, Int>>), pos: Int});
    rm,
    \* @type: Int -> {seq: Seq(<<Int, Int>>), pos: Int};
    ck,
    \* a position to be written after the checkpoint (not PositionWithEffect), 0 for none
    \* @type: Int -> (Int -> Int);
    staged,
    \* the reader: the last position each process handed each key, and the mark
    \* @type: Int -> (Int -> Int);
    handed,
    \* @type: Int;
    mark,
    \* the window: the positions whose places a process holds, and the depth it last read
    \* @type: Int -> Set(Int);
    own,
    \* @type: Int -> Int;
    seen,
    \* the processes stopped and the sessions dropped so far
    \* @type: Int;
    crashes,
    \* @type: Int;
    drops

vars == <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, rm, ck, staged, handed, mark,
          own, seen, crashes, drops>>

-----------------------------------------------------------------------------
\* @type: (Seq(<<Int, Int>>)) => Set(<<Int, Int>>);
SeqSet(q) == {q[i] : i \in DOMAIN q}

\* @type: (Seq(<<Int, Int>>)) => Bool;
Distinct(q) == \A i, j \in DOMAIN q : i # j => q[i] # q[j]

\* What a receiving session took in from the sending session s, in the order it took it.
\* @type: (Seq(<<Int, Int>>), Int) => Seq(<<Int, Int>>);
Proj(q, s) == LET Of(e) == e[1] = s IN SelectSeq(q, Of)

\* How many of a sending session's sends, given as the keys they went to, went to the key k.
\* @type: (Seq(Int), Int) => Int;
Count(q, k) == Cardinality({i \in DOMAIN q : q[i] = k})

\* What a repeat is told by: the position the store gave the row, or the number its sending
\* session gave it.
Key(r) == IF StorePosition THEN r.pos ELSE r.num

Row(t) == [pos |-> t.pos, s |-> t.s, k |-> t.k, m |-> t.m, num |-> t.num]

\* The rows the store holds or a process owes, which no one has deleted.
Present == queue \cup UNION {pend[p] : p \in Procs}

\* The position below which nothing can still appear.
Limit == IF Horizon /\ open # {}
         THEN (CHOOSE q \in {t.pos : t \in open} : \A o \in {t.pos : t \in open} : q <= o) - 1
         ELSE nextpos - 1

\* What the queue holds that is not taken in: the rows above the mark.
Depth == Cardinality({r \in queue : r.pos > mark})

\* A process admits a send while the depth it last read and its places are below the window.
Admits(p) == ~WindowBound \/ seen[p] + Cardinality(own[p]) < Window

NoHolderS(s) == \A p \in Procs : hS[p][s] # fS[s]
NoHolderR(k) == \A p \in Procs : hR[p][k] # fR[k]

Init ==
    /\ fS = [s \in Snd |-> 1]
    /\ hS = [p \in Procs |-> [s \in Snd |-> IF SOwner(s) = p THEN 1 ELSE 0]]
    /\ sm = [p \in Procs |-> [s \in Snd |-> <<>>]]
    /\ sck = [s \in Snd |-> <<>>]
    /\ open = {}
    /\ nextpos = 1
    /\ queue = {}
    /\ made = {}
    /\ pend = [p \in Procs |-> {}]
    /\ fR = [k \in Keys |-> 1]
    /\ hR = [p \in Procs |-> [k \in Keys |-> IF ROwner(k) = p THEN 1 ELSE 0]]
    /\ rm = [p \in Procs |-> [k \in Keys |-> NoMem]]
    /\ ck = [k \in Keys |-> NoMem]
    /\ staged = [p \in Procs |-> [k \in Keys |-> 0]]
    /\ handed = [p \in Procs |-> [k \in Keys |-> 0]]
    /\ mark = 0
    /\ own = [p \in Procs |-> {}]
    /\ seen = [p \in Procs |-> 0]
    /\ crashes = 0
    /\ drops = 0

-----------------------------------------------------------------------------
\* The sending side (D2).

\* A process takes a sending session's lease, over from the process that holds it or as nobody
\* holds it since its process stopped, and reads the session's checkpoint.
TakeS(p, s) ==
    /\ hS[p][s] # fS[s]
    /\ fS[s] < MaxFence \/ NoHolderS(s)
    /\ fS' = [fS EXCEPT ![s] = @ + 1]
    /\ hS' = [hS EXCEPT ![p][s] = fS[s] + 1]
    /\ sm' = [sm EXCEPT ![p][s] = sck[s]]
    /\ UNCHANGED <<sck, open, nextpos, queue, made, pend, fR, hR, rm, ck, staged, handed, mark,
                   own, seen, crashes, drops>>

\* A session's macrostep sends to the key k: the send is admitted, a place taken, and a transaction
\* begins at the queue's next position.
Begin(p, s, k) ==
    /\ hS[p][s] # 0
    /\ Len(sm[p][s]) < MaxSend
    /\ nextpos <= MaxPos
    /\ ~ \E t \in open : t.p = p /\ t.s = s
    /\ Admits(p)
    /\ open' = open \cup {[p |-> p, s |-> s, k |-> k, m |-> Count(sm[p][s], k) + 1,
                           num |-> Len(sm[p][s]) + 1, pos |-> nextpos, f |-> hS[p][s]]}
    /\ nextpos' = nextpos + 1
    /\ own' = [own EXCEPT ![p] = @ \cup {nextpos}]
    /\ UNCHANGED <<fS, hS, sm, sck, queue, made, pend, fR, hR, rm, ck, staged, handed, mark,
                   seen, crashes, drops>>

\* The write that keeps the sender's checkpoint commits, and appends the row; or, its fence being
\* another's now, writes nothing, and the process learns that it lost the session and gives its
\* place back.
Commit(t) ==
    /\ t \in open
    /\ open' = open \ {t}
    /\ IF Fence /\ t.f # fS[t.s]
         THEN /\ hS' = [hS EXCEPT ![t.p][t.s] = 0]
              /\ sm' = [sm EXCEPT ![t.p][t.s] = <<>>]
              /\ own' = [own EXCEPT ![t.p] = @ \ {t.pos}]
              /\ UNCHANGED <<sck, queue, made, pend>>
         ELSE /\ sck' = [sck EXCEPT ![t.s] = Append(sm[t.p][t.s], t.k)]
              /\ sm' = [sm EXCEPT ![t.p][t.s] = Append(@, t.k)]
              /\ IF SameTransaction
                   THEN /\ queue' = queue \cup {Row(t)}
                        /\ made' = made \cup {Row(t)}
                        /\ UNCHANGED pend
                   ELSE /\ pend' = [pend EXCEPT ![t.p] = @ \cup {Row(t)}]
                        /\ UNCHANGED <<queue, made>>
              /\ own' = IF PlacesToMark THEN own ELSE [own EXCEPT ![t.p] = @ \ {t.pos}]
              /\ UNCHANGED hS
    /\ UNCHANGED <<fS, nextpos, fR, hR, rm, ck, staged, handed, mark, seen, crashes, drops>>

\* Not SameTransaction: the row is appended by a write of its own.
AppendPending(p, r) ==
    /\ r \in pend[p]
    /\ pend' = [pend EXCEPT ![p] = @ \ {r}]
    /\ queue' = queue \cup {r}
    /\ made' = made \cup {r}
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, fR, hR, rm, ck, staged, handed, mark, own,
                   seen, crashes, drops>>

-----------------------------------------------------------------------------
\* The receiving side (D3).

\* A process takes a receiving key's lease, over from the process that holds it or as nobody holds
\* it, loads the session from its checkpoint, and its reader hands the key from the mark.
TakeR(p, k) ==
    /\ hR[p][k] # fR[k]
    /\ fR[k] < MaxFence \/ NoHolderR(k)
    /\ fR' = [fR EXCEPT ![k] = @ + 1]
    /\ hR' = [hR EXCEPT ![p][k] = fR[k] + 1]
    /\ rm' = [rm EXCEPT ![p][k] = ck[k]]
    /\ staged' = [staged EXCEPT ![p][k] = 0]
    /\ handed' = [handed EXCEPT ![p][k] = mark]
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, ck, mark, own, seen,
                   crashes, drops>>

\* The rows of the key k the reader of p may hand next: above what it handed, at or below the
\* horizon.
Ahead(p, k) == {r \in queue : r.k = k /\ r.pos > handed[p][k] /\ r.pos <= Limit}

\* The reader hands the key k its next row, and the session takes it in, or drops it as a repeat.
Deliver(p, k) ==
    /\ hR[p][k] # 0
    /\ Ahead(p, k) # {}
    /\ LET r == CHOOSE x \in Ahead(p, k) : \A y \in Ahead(p, k) : x.pos <= y.pos
           mem == rm[p][k]
       IN /\ handed' = [handed EXCEPT ![p][k] = r.pos]
          /\ IF DropRepeat /\ Key(r) <= mem.pos
               THEN UNCHANGED rm
               ELSE rm' = [rm EXCEPT ![p][k] =
                              [seq |-> Append(mem.seq, <<r.s, r.m>>),
                               pos |-> IF Key(r) > mem.pos THEN Key(r) ELSE mem.pos]]
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, ck, staged, mark,
                   own, seen, crashes, drops>>

\* The write that keeps the receiving session's checkpoint: what it took in and, with it, its
\* position. A write whose fence is another's now writes nothing, and the process drops the session.
CommitR(p, k) ==
    /\ hR[p][k] # 0
    /\ staged[p][k] = 0
    /\ rm[p][k] # ck[k]
    /\ IF Fence /\ hR[p][k] # fR[k]
         THEN /\ hR' = [hR EXCEPT ![p][k] = 0]
              /\ rm' = [rm EXCEPT ![p][k] = NoMem]
              /\ handed' = [handed EXCEPT ![p][k] = 0]
              /\ UNCHANGED <<ck, staged>>
         ELSE /\ IF PositionWithEffect
                   THEN /\ ck' = [ck EXCEPT ![k] = rm[p][k]]
                        /\ UNCHANGED staged
                   ELSE /\ ck' = [ck EXCEPT ![k] = [seq |-> rm[p][k].seq, pos |-> ck[k].pos]]
                        /\ staged' = [staged EXCEPT ![p][k] = rm[p][k].pos]
              /\ UNCHANGED <<hR, rm, handed>>
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, mark, own, seen,
                   crashes, drops>>

\* Not PositionWithEffect: the position is written by a later write of its own.
KeepPos(p, k) ==
    /\ staged[p][k] # 0
    /\ staged' = [staged EXCEPT ![p][k] = 0]
    /\ IF Fence /\ hR[p][k] # fR[k]
         THEN UNCHANGED ck
         ELSE ck' = [ck EXCEPT ![k].pos = staged[p][k]]
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, rm, handed, mark,
                   own, seen, crashes, drops>>

\* The pool drops a session before a durable checkpoint held what it took in (an eviction, a run
\* that failed). It is loaded again from its checkpoint, and its key is handed again from the mark.
Drop(p, k) ==
    /\ drops < MaxDrop
    /\ hR[p][k] # 0
    /\ staged[p][k] = 0
    /\ rm[p][k] # ck[k]
    /\ drops' = drops + 1
    /\ rm' = [rm EXCEPT ![p][k] = ck[k]]
    /\ handed' = IF InOrder THEN [handed EXCEPT ![p][k] = mark] ELSE handed
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, ck, staged, mark,
                   own, seen, crashes>>

-----------------------------------------------------------------------------
\* The reader's mark, the deletion and the window (D3, D6).

\* A row is taken in for the mark: by a durable checkpoint of its key, or, without the part, once a
\* reader handed it.
Passed(r) == IF DurableMark THEN Key(r) <= ck[r.k].pos
             ELSE \E p \in Procs : r.pos <= handed[p][r.k]

\* The mark may stand at q: at or below the horizon, every row at or below it taken in.
MarkOk(q) == q <= Limit /\ \A r \in Present : r.pos <= q => Passed(r)

\* The mark moves to the highest position it may stand at.
AdvanceMark ==
    /\ \E q \in (mark + 1)..MaxPos : MarkOk(q)
    /\ mark' = CHOOSE q \in (mark + 1)..MaxPos :
                   MarkOk(q) /\ \A o \in (mark + 1)..MaxPos : MarkOk(o) => o <= q
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, rm, ck, staged,
                   handed, own, seen, crashes, drops>>

\* The rows the store deletes: at or below the mark, or, without the part, those a session took in.
Gone == IF DeleteBelowMark
        THEN {r \in queue : r.pos <= mark}
        ELSE {r \in queue : \E p \in Procs :
                  hR[p][r.k] # 0 /\ <<r.s, r.m>> \in SeqSet(rm[p][r.k].seq)}

Delete ==
    /\ Gone # {}
    /\ queue' = queue \ Gone
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, made, pend, fR, hR, rm, ck, staged, handed,
                   mark, own, seen, crashes, drops>>

\* A process reads the queue's depth and the mark, and gives back the places the mark passed.
Read(p) ==
    /\ seen[p] # Depth \/ \E q \in own[p] : q <= mark
    /\ seen' = [seen EXCEPT ![p] = Depth]
    /\ own' = [own EXCEPT ![p] = {q \in own[p] : q > mark}]
    /\ UNCHANGED <<fS, hS, sm, sck, open, nextpos, queue, made, pend, fR, hR, rm, ck, staged,
                   handed, mark, crashes, drops>>

\* A process stops and starts again: what it held in memory is gone, the transactions it had under
\* way end, and it reads the depth before it admits a send.
Crash(p) ==
    /\ crashes < MaxCrash
    /\ crashes' = crashes + 1
    /\ hS' = [hS EXCEPT ![p] = [s \in Snd |-> 0]]
    /\ sm' = [sm EXCEPT ![p] = [s \in Snd |-> <<>>]]
    /\ open' = {t \in open : t.p # p}
    /\ pend' = [pend EXCEPT ![p] = {}]
    /\ hR' = [hR EXCEPT ![p] = [k \in Keys |-> 0]]
    /\ rm' = [rm EXCEPT ![p] = [k \in Keys |-> NoMem]]
    /\ staged' = [staged EXCEPT ![p] = [k \in Keys |-> 0]]
    /\ handed' = [handed EXCEPT ![p] = [k \in Keys |-> 0]]
    /\ own' = [own EXCEPT ![p] = {}]
    /\ seen' = [seen EXCEPT ![p] = Depth]
    /\ UNCHANGED <<fS, sck, nextpos, queue, made, fR, ck, mark, drops>>

Next ==
    \/ \E p \in Procs, s \in Snd : TakeS(p, s) \/ \E k \in Keys : Begin(p, s, k)
    \/ \E t \in open : Commit(t)
    \/ \E p \in Procs : \E r \in pend[p] : AppendPending(p, r)
    \/ \E p \in Procs, k \in Keys :
           TakeR(p, k) \/ Deliver(p, k) \/ CommitR(p, k) \/ KeepPos(p, k) \/ Drop(p, k)
    \/ AdvanceMark
    \/ Delete
    \/ \E p \in Procs : Read(p) \/ Crash(p)

Spec == Init /\ [][Next]_vars

\* What a row's progress stands on: a transaction under way ends, a key nobody holds is taken, and
\* the readers, the receiving sessions' checkpoints, the mark, the deletion and the reading of the
\* depth go on.
Fair ==
    /\ WF_vars(\E t \in open : Commit(t))
    /\ \A p \in Procs : WF_vars(\E r \in pend[p] : AppendPending(p, r))
    /\ \A k \in Keys : WF_vars(\E p \in Procs : NoHolderR(k) /\ TakeR(p, k))
    /\ \A p \in Procs, k \in Keys :
           WF_vars(Deliver(p, k)) /\ WF_vars(CommitR(p, k)) /\ WF_vars(KeepPos(p, k))
    /\ WF_vars(AdvanceMark)
    /\ WF_vars(Delete)
    /\ \A p \in Procs : WF_vars(Read(p))

LiveSpec == Spec /\ Fair

-----------------------------------------------------------------------------
\* A send makes one row.
AppendOnce == \A r, x \in made : (r.s = x.s /\ r.num = x.num) => r = x

\* A row takes effect once in its receiving session: no checkpoint and no session in memory holds it
\* twice.
TakenOnce ==
    \A k \in Keys : Distinct(ck[k].seq) /\ \A p \in Procs : Distinct(rm[p][k].seq)

\* No stop, takeover, drop or deletion loses a send a durable checkpoint of its sender wrote: its
\* row is in the store or owed by a process, or a durable checkpoint of its receiving key took it
\* in.
NothingLost ==
    \A s \in Snd, k \in Keys : \A m \in 1..Count(sck[s], k) :
        \/ \E r \in Present : r.s = s /\ r.k = k /\ r.m = m
        \/ <<s, m>> \in SeqSet(ck[k].seq)

\* The rows one sending session sent one receiving key are taken in by its durable checkpoints in
\* the order they were sent, none passed over (D8).
FifoPerPair ==
    \A s \in Snd, k \in Keys :
        LET q == Proj(ck[k].seq, s) IN \A i \in 1..Len(q) : q[i][2] = i

\* The queue holds no more than the window times the processes that send on it (D6).
Bounded == Depth <= Window * NProc

\* Every send a durable checkpoint of its sender wrote is taken in by a durable checkpoint of its
\* receiving key in the end.
Delivered ==
    \A s \in Snd, k \in Keys, m \in 1..MaxSend :
        (m <= Count(sck[s], k)) ~> (<<s, m>> \in SeqSet(ck[k].seq))

-----------------------------------------------------------------------------
\* What the protocol implements (docs/adr/0115, D2), stream by stream: what the sender committed is
\* what its durable checkpoints wrote, the m-th send to a key numbered m; the receiving session took
\* in what the process that holds its lease has of it, or, held by none, what its checkpoint keeps;
\* it keeps what its checkpoint keeps; and the sender is released from a send once the store holds
\* its row no more.

\* @type: (Int, Int) => Seq(<<Int, Int>>);
Hist(s, k) == [i \in 1..Count(sck[s], k) |-> <<s, i>>]

Holder(k) == {p \in Procs : hR[p][k] = fR[k]}

\* @type: (Int, Int) => Seq(<<Int, Int>>);
Taken(s, k) ==
    IF Holder(k) # {}
    THEN Proj(rm[CHOOSE p \in Holder(k) : TRUE][k].seq, s)
    ELSE Proj(ck[k].seq, s)

\* @type: (Int, Int) => Set(<<Int, Int>>);
Receipted(s, k) ==
    {<<s, m>> : m \in 1..Count(sck[s], k)}
        \ {<<r.s, r.m>> : r \in {x \in Present : x.s = s /\ x.k = k}}

Service == INSTANCE StoreQueueService WITH
    Senders <- Snd,
    Keys <- Keys,
    MaxNumber <- MaxSend,
    history <- [st \in Streams |-> Hist(st[1], st[2])],
    taken <- [st \in Streams |-> Taken(st[1], st[2])],
    kept <- [st \in Streams |-> Proj(ck[st[2]].seq, st[1])],
    receipted <- [st \in Streams |-> Receipted(st[1], st[2])]

Refines == Service!Spec

=============================================================================
