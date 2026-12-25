----------------------------- MODULE SessionTables -----------------------------
(***************************************************************************)
(* A session whose table is kept by its rows (docs/adr/0249, D9): a write  *)
(* carries the rows its runs moved, in the transaction of the checkpoint,  *)
(* and a restore puts the rows and the checkpoint together into the state. *)
(*                                                                         *)
(* A process restores the session, runs it, and writes it. The machine     *)
(* keeps what moved since the last write known to be kept: the keys put,   *)
(* the keys of rows the store holds that were removed, and the place each  *)
(* entry has in the order of its table. A write may be kept, or kept and   *)
(* not answered, or not made; what moved is settled by an answer alone. A  *)
(* process may stop at any moment, and another may restore the session     *)
(* while the first still runs it: the store refuses a write made over      *)
(* another version. A process whose build keeps the session whole writes   *)
(* it whole and drops the rows, and one whose build keeps it by rows takes *)
(* it over by writing every row (D5).                                      *)
(*                                                                         *)
(* With Sealed the store is the sealed one (D7) and a hand writes its      *)
(* medium: it puts back a record the medium once held, of a row or of the  *)
(* session, takes a row out, moves a row to another place, or puts back    *)
(* all of an earlier version. The store holds a digest of the rows beside  *)
(* the checkpoint, reads the records a write replaces or removes before    *)
(* the transaction (Fetch), and moves the digest by them. A digest is here *)
(* the bag of the items it was made of, each with how often it was counted *)
(* (below zero where a record was taken away that was not in it).          *)
(*                                                                         *)
(* The promise is WholeSession: what a restore gives is a state that was   *)
(* written, whole, and the last one where no hand writes the medium. Each  *)
(* part can be switched off, and TLC must then find a violation.           *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A transaction is atomic and durable, and its version is judged inside *)
(*   it; a version is given once (docs/adr/0107, D5). The lease and its    *)
(*   fence, which refuse more than the version does, are EventJournal's.   *)
(*   A sealed record opens for the row or the session it was sealed for    *)
(*   and for no other, and no two records are equal (its nonce).           *)
(*   Two digests are equal only where they were made of the same items as  *)
(*   often: the assumption of docs/adr/0249, D7.                           *)
(*                                                                         *)
(* Not modelled: a table in the order of a comparison, whose places are    *)
(* not used; more tables than one, each with a digest of its own; and the  *)
(* pass that seals a session again, which moves an item from the digest of *)
(* one key to that of another in the transaction that writes its row, so   *)
(* that the two together are the one digest here.                          *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS
    \* processes, and those whose build keeps the session by its rows
    NProc,
    ByRows,
    \* the keys and the values of the table
    NKey,
    NVal,
    \* the changes of one state, writes kept, writes not answered or not made, acts of a hand
    MaxRun,
    MaxWrite,
    MaxFail,
    MaxHand,
    \* the store seals what it keeps
    Sealed,
    \* the rows are written in the transaction of the checkpoint
    OneTransaction,
    \* what moved is settled only by a write that was answered as kept
    SettleKnown,
    \* a write removes the rows of the keys removed
    Removals,
    \* a key removed and put again has a new place
    PlaceNew,
    \* a restore reads the checkpoint and the rows of one version
    OneRead,
    \* a write is refused unless it is made over the version the store holds
    Versioned,
    \* a restore compares the digest of the rows with the one the session's record holds
    Digest,
    \* the item of a row is of its record, and not of its value
    RecordItem,
    \* the item of a row holds its place
    PlaceInItem,
    \* a write moves the digest the process holds, and reads none from the medium
    DigestHeld,
    \* the rows are counted by the machine too, and the two counts are compared
    MachineCounts

Procs == 1..NProc
Keys == 1..NKey
Vals == 1..NVal
Hand == MaxHand > 0

\* An entry of the table is a value and its place; a row is an entry and the write that made its
\* record. A value of 0 is no entry.
Gone == [v |-> 0, pl |-> 0]
NoRow == [v |-> 0, pl |-> 0, w |-> 0]
Empty == [k \in Keys |-> Gone]
NoRows == [k \in Keys |-> NoRow]
In(t) == {k \in Keys : t[k].v # 0}

\* The state of the session as its document reads it: the changes made, the entries, and which
\* comes before which. The places themselves are nothing a document sees.
State(n, t) == [n |-> n,
                rows |-> {<<k, t[k].v>> : k \in In(t)},
                order |-> {jk \in In(t) \X In(t) : t[jk[1]].pl < t[jk[2]].pl}]
NoState == [n |-> 0 - 1, rows |-> {}, order |-> {}]

-----------------------------------------------------------------------------
\* The digest of a table's rows (docs/adr/0249, D7).
Item(k, r) == <<k, r.v, IF PlaceInItem THEN r.pl ELSE 0, IF RecordItem THEN r.w ELSE 0>>

NoDigest == [n |-> 0, sum |-> {}]

Times(sum, i) == IF \E c \in sum : c[1] = i THEN (CHOOSE c \in sum : c[1] = i)[2] ELSE 0

\* dig with the items olds taken away and the items news added, each of a key of its own.
Moved(dig, olds, news) ==
    LET Count(i) == Times(dig.sum, i) - (IF i \in olds THEN 1 ELSE 0)
                                      + (IF i \in news THEN 1 ELSE 0)
        items == {c[1] : c \in dig.sum} \cup olds \cup news
    IN [n |-> dig.n - Cardinality(olds) + Cardinality(news),
        sum |-> {<<i, Count(i)>> : i \in {j \in items : Count(j) # 0}}]

DigestOf(rows) == Moved(NoDigest, {}, {Item(k, rows[k]) : k \in In(rows)})

-----------------------------------------------------------------------------
VARIABLES
    \* the medium: the session's version and the form it is kept in; its record, which holds the
    \* changes made, the machine's count of the rows, their digest and, kept whole, the table; and
    \* the rows
    disk,
    \* what the medium held after each write, which a hand can put back
    past,
    \* each process: what it does, the machine it runs, what it read of a session it restores
    pc,
    mem,
    look,
    \* the states written, in order; what the last restore gave, and how many were written then
    written,
    gave,
    \* the acts of a hand, the writes not answered or not made, and whether a session was refused
    \* for what the medium holds
    hands,
    fails,
    refused

vars == <<disk, past, pc, mem, look, written, gave, hands, fails, refused>>

First == [ver |-> 1, form |-> IF ByRows = Procs THEN "rows" ELSE "whole", n |-> 0, cnt |-> 0,
          dig |-> NoDigest, whole |-> Empty, rows |-> NoRows]

Table(d) == IF d.form = "whole" THEN d.whole
            ELSE [k \in Keys |-> [v |-> d.rows[k].v, pl |-> d.rows[k].pl]]

\* The place above every place of t.
Next1(t) == IF In(t) = {} THEN 1
            ELSE 1 + (CHOOSE q \in {t[k].pl : k \in In(t)} : \A k \in In(t) : t[k].pl <= q)

\* The machine of a session restored from d: its table, settled; for each key the place of the row
\* the store holds of it, 0 for none; and what a write of it carries.
Loaded(d) ==
    LET t == Table(d)
    IN [tab |-> t, n |-> d.n, next |-> Next1(t), ver |-> d.ver, form |-> d.form,
        kept |-> [k \in Keys |-> IF d.form = "rows" THEN t[k].pl ELSE 0],
        moved |-> {}, removed |-> {}, dig |-> d.dig, old |-> NoRows, dirty |-> FALSE]
NoMachine == Loaded(First)
NoLook == [d |-> First, at |-> 0]

\* The rows of d are the ones its record says.
Opens(d) ==
    \/ d.form = "whole"
    \/ /\ MachineCounts => Cardinality(In(d.rows)) = d.cnt
       /\ (Sealed /\ Digest) => DigestOf(d.rows) = d.dig

Init ==
    /\ disk = First /\ past = (IF Hand THEN {First} ELSE {})
    /\ pc = [p \in Procs |-> "off"] /\ mem = [p \in Procs |-> NoMachine]
    /\ look = [p \in Procs |-> NoLook]
    /\ written = <<State(0, Empty)>> /\ gave = [at |-> 0, st |-> NoState]
    /\ hands = 0 /\ fails = 0 /\ refused = FALSE

-----------------------------------------------------------------------------
\* A restore gives d, or refuses it and starts nothing.
Give(p, d, at) ==
    IF Opens(d)
    THEN /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = Loaded(d)]
         /\ gave' = [at |-> at, st |-> State(d.n, Table(d))] /\ UNCHANGED refused
    ELSE /\ pc' = [pc EXCEPT ![p] = "off"] /\ refused' = TRUE /\ UNCHANGED <<mem, gave>>

Restore(p) ==
    /\ OneRead /\ pc[p] = "off" /\ Give(p, disk, Len(written))
    /\ UNCHANGED <<disk, past, look, written, hands, fails>>

\* Not OneRead: the checkpoint is read, and the rows by a read of their own.
Look(p) ==
    /\ ~OneRead /\ pc[p] = "off" /\ pc' = [pc EXCEPT ![p] = "look"]
    /\ look' = [look EXCEPT ![p] = [d |-> disk, at |-> Len(written)]]
    /\ UNCHANGED <<disk, past, mem, written, gave, hands, fails, refused>>

ReadRows(p) ==
    /\ pc[p] = "look" /\ Give(p, [look[p].d EXCEPT !.rows = disk.rows], look[p].at)
    /\ look' = [look EXCEPT ![p] = NoLook]
    /\ UNCHANGED <<disk, past, written, hands, fails>>

\* A process stops, or lets the session go.
Stop(p) ==
    /\ pc[p] # "off" /\ pc' = [pc EXCEPT ![p] = "off"]
    /\ mem' = [mem EXCEPT ![p] = NoMachine] /\ look' = [look EXCEPT ![p] = NoLook]
    /\ UNCHANGED <<disk, past, written, gave, hands, fails, refused>>

-----------------------------------------------------------------------------
\* The machine changes its table: a key put, at a place above every other unless the table holds
\* it, or a key removed. A removed key is told of only where the store holds its row.
Put(p, k, v) ==
    LET m == mem[p]
        here == m.tab[k].v # 0
    IN /\ pc[p] = "live" /\ m.n < MaxRun /\ m.tab[k].v # v
       /\ mem' = [mem EXCEPT ![p] =
              [m EXCEPT !.tab[k] = [v |-> v, pl |-> IF here THEN m.tab[k].pl ELSE m.next],
                        !.n = @ + 1, !.next = IF here THEN @ ELSE @ + 1,
                        !.moved = @ \cup {k}, !.removed = @ \ {k}, !.dirty = TRUE]]
       /\ UNCHANGED <<disk, past, pc, look, written, gave, hands, fails, refused>>

Remove(p, k) ==
    LET m == mem[p]
    IN /\ pc[p] = "live" /\ m.n < MaxRun /\ m.tab[k].v # 0
       /\ mem' = [mem EXCEPT ![p] =
              [m EXCEPT !.tab[k] = Gone, !.n = @ + 1, !.moved = @ \ {k},
                        !.removed = IF m.kept[k] # 0 THEN @ \cup {k} ELSE @, !.dirty = TRUE]]
       /\ UNCHANGED <<disk, past, pc, look, written, gave, hands, fails, refused>>

-----------------------------------------------------------------------------
\* What the write w of p carries: every row where the store holds the session whole, and otherwise
\* the rows that moved and the keys whose rows go.
Anew(p) == p \in ByRows /\ mem[p].form = "whole"
PutKeys(p) == IF Anew(p) THEN In(mem[p].tab) ELSE mem[p].moved
GoneKeys(p) == IF Anew(p) THEN {} ELSE mem[p].removed

Record(p, k, w) ==
    [v |-> mem[p].tab[k].v,
     pl |-> IF PlaceNew \/ mem[p].kept[k] = 0 THEN mem[p].tab[k].pl ELSE mem[p].kept[k],
     w |-> w]

RowsAfter(p, w, rows) ==
    [k \in Keys |-> IF k \in PutKeys(p) THEN Record(p, k, w)
                    ELSE IF Anew(p) \/ (Removals /\ k \in GoneKeys(p)) THEN NoRow ELSE rows[k]]

\* The digest after the write: the one the process holds, less the records it replaces or removes,
\* as the medium showed them, and with the records it puts.
DigestAfter(p, w) ==
    LET m == mem[p]
        news == {Item(k, Record(p, k, w)) : k \in PutKeys(p)}
        olds == {Item(k, m.old[k]) : k \in {j \in PutKeys(p) \cup GoneKeys(p) : m.old[j].v # 0}}
    IN IF ~Sealed \/ p \notin ByRows THEN NoDigest
       ELSE IF Anew(p) THEN Moved(NoDigest, {}, news)
       ELSE Moved(m.dig, olds, news)

DiskAfter(p, w) ==
    LET m == mem[p]
    IN IF p \in ByRows
       THEN [ver |-> w, form |-> "rows", n |-> m.n, cnt |-> Cardinality(In(m.tab)),
             dig |-> DigestAfter(p, w), whole |-> Empty, rows |-> RowsAfter(p, w, disk.rows)]
       ELSE [ver |-> w, form |-> "whole", n |-> m.n, cnt |-> 0, dig |-> NoDigest,
             whole |-> m.tab, rows |-> NoRows]

\* The machine once its write w was answered as kept.
Settled(p, w) ==
    [mem[p] EXCEPT !.ver = w, !.form = IF p \in ByRows THEN "rows" ELSE "whole",
                   !.kept = [k \in Keys |-> IF p \in ByRows THEN mem[p].tab[k].pl ELSE 0],
                   !.moved = {}, !.removed = {}, !.dig = DigestAfter(p, w), !.old = NoRows,
                   !.dirty = FALSE]

Keeps(d) == past' = (IF Hand THEN past \cup {d} ELSE past)

\* The sealed store reads the records of the rows a write replaces or removes.
Fetch(p) ==
    /\ Sealed /\ pc[p] = "live" /\ mem[p].dirty /\ Len(written) <= MaxWrite
    /\ pc' = [pc EXCEPT ![p] = "fetched"]
    /\ mem' = [mem EXCEPT ![p].old = [k \in Keys |-> IF k \in mem[p].moved \cup mem[p].removed
                                                    THEN disk.rows[k] ELSE NoRow],
                          ![p].dig = IF DigestHeld THEN @ ELSE disk.dig]
    /\ UNCHANGED <<disk, past, look, written, gave, hands, fails, refused>>

Asked(p) ==
    /\ pc[p] = (IF Sealed THEN "fetched" ELSE "live") /\ mem[p].dirty /\ Len(written) <= MaxWrite
Stale(p) == Versioned /\ mem[p].ver # disk.ver
Miscounted(p) ==
    /\ Sealed /\ Digest /\ MachineCounts /\ p \in ByRows
    /\ DigestAfter(p, 0).n # Cardinality(In(mem[p].tab))

\* The store refuses the write, and the process lets the session go.
Refused(p) ==
    /\ Asked(p) /\ (Stale(p) \/ Miscounted(p))
    /\ pc' = [pc EXCEPT ![p] = "off"] /\ mem' = [mem EXCEPT ![p] = NoMachine]
    /\ refused' = (refused \/ ~Stale(p))
    /\ UNCHANGED <<disk, past, look, written, gave, hands, fails>>

Taken(p) == Asked(p) /\ ~Stale(p) /\ ~Miscounted(p)

Keep(p) ==
    LET w == Len(written) + 1
    IN /\ OneTransaction /\ Taken(p)
       /\ disk' = DiskAfter(p, w) /\ Keeps(DiskAfter(p, w))
       /\ written' = Append(written, State(mem[p].n, mem[p].tab))
       /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = Settled(p, w)]
       /\ UNCHANGED <<look, gave, hands, fails, refused>>

\* The write is kept, and the process is not told so.
KeepUnanswered(p) ==
    LET w == Len(written) + 1
    IN /\ OneTransaction /\ Taken(p) /\ fails < MaxFail /\ fails' = fails + 1
       /\ disk' = DiskAfter(p, w) /\ Keeps(DiskAfter(p, w))
       /\ written' = Append(written, State(mem[p].n, mem[p].tab))
       /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p].old = NoRows]
       /\ UNCHANGED <<look, gave, hands, refused>>

\* The write is not made. Not SettleKnown: the machine takes it for kept.
Fail(p) ==
    /\ Taken(p) /\ fails < MaxFail /\ fails' = fails + 1
    /\ pc' = [pc EXCEPT ![p] = "live"]
    /\ mem' = [mem EXCEPT ![p] =
           IF SettleKnown THEN [mem[p] EXCEPT !.old = NoRows]
           ELSE [mem[p] EXCEPT !.old = NoRows, !.moved = {}, !.removed = {}, !.dirty = FALSE,
                     !.kept = [k \in Keys |-> IF p \in ByRows THEN mem[p].tab[k].pl ELSE 0]]]
    /\ UNCHANGED <<disk, past, look, written, gave, hands, refused>>

\* Not OneTransaction: the session's record is written, and its rows by a write of their own.
KeepRecord(p) ==
    LET w == Len(written) + 1
        d == [DiskAfter(p, w) EXCEPT !.rows = disk.rows]
    IN /\ ~OneTransaction /\ Taken(p) /\ disk' = d /\ Keeps(d)
       /\ written' = Append(written, State(mem[p].n, mem[p].tab))
       /\ pc' = [pc EXCEPT ![p] = "half"]
       /\ UNCHANGED <<mem, look, gave, hands, fails, refused>>

KeepRows(p) ==
    LET d == [disk EXCEPT !.rows = IF p \in ByRows THEN RowsAfter(p, disk.ver, @) ELSE NoRows]
    IN /\ pc[p] = "half" /\ disk.ver = Len(written) /\ disk' = d /\ Keeps(d)
       /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = Settled(p, disk.ver)]
       /\ UNCHANGED <<look, written, gave, hands, fails, refused>>

-----------------------------------------------------------------------------
\* A hand writes the medium: d in place of what it holds.
Writes(d) ==
    /\ hands < MaxHand /\ d # disk /\ disk' = d /\ hands' = hands + 1
    /\ UNCHANGED <<past, pc, mem, look, written, gave, fails, refused>>

\* The record a row once had, or none, where it had none; the session's record, its version left as
\* the store wrote it; a row at another place; an earlier version whole.
PutBackRow(k, d) ==
    /\ disk.form = "rows" /\ d.form = "rows"
    /\ Writes([disk EXCEPT !.rows[k] = d.rows[k]])
PutBackRecord(d) ==
    /\ disk.form = "rows" /\ d.form = "rows"
    /\ Writes([disk EXCEPT !.n = d.n, !.cnt = d.cnt, !.dig = d.dig])
MovePlace(k, q) == k \in In(disk.rows) /\ Writes([disk EXCEPT !.rows[k].pl = q])
PutBackAll(d) == Writes(d)

Next ==
    \/ \E p \in Procs :
           \/ Restore(p) \/ Look(p) \/ ReadRows(p) \/ Stop(p)
           \/ \E k \in Keys : Remove(p, k) \/ \E v \in Vals : Put(p, k, v)
           \/ Fetch(p) \/ Refused(p) \/ Keep(p) \/ KeepUnanswered(p) \/ Fail(p)
           \/ KeepRecord(p) \/ KeepRows(p)
    \/ \E d \in past : PutBackRecord(d) \/ PutBackAll(d) \/ \E k \in Keys : PutBackRow(k, d)
    \/ \E k \in Keys, q \in 1..MaxRun : MovePlace(k, q)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* What a restore gave was written, whole: the last state written then, or, where a hand writes the
\* medium, one of those written.
RestoredWhole ==
    gave.at = 0 \/ IF Hand THEN \E i \in 1..gave.at : written[i] = gave.st
                   ELSE written[gave.at] = gave.st

\* No session is refused for what the medium holds unless a hand wrote it.
OpensUntouched == refused => hands > 0

Service == INSTANCE WholeSession WITH
    Back <- Hand,
    Nothing <- NoState,
    kept <- written,
    gave <- gave.st

Refines == Service!Spec

=============================================================================
