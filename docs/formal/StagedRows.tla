------------------------------ MODULE StagedRows ------------------------------
(***************************************************************************)
(* How a table too large for one transaction is written whole              *)
(* (docs/adr/0249, D5 and "Decided on acceptance", 2). SessionTables       *)
(* writes every row of a table at once; here the rows are put under a      *)
(* number of their own that no session names, a piece to a transaction,    *)
(* and the write that keeps the session's record names the number. Until   *)
(* then a restore finds the session as it was, and a write of another      *)
(* session waits for one piece and not for the table.                      *)
(*                                                                         *)
(* The machine is held from the first piece to the answer of the last      *)
(* write, so nothing moves meanwhile. The number a session named before,   *)
(* and one whose staging was given up, by a stop, a write that failed or a *)
(* second process that took the session over, are let go of: marked first, *)
(* then emptied a row at a time. That may happen at any moment here, to a  *)
(* number still being staged too: its next piece is then refused, and the  *)
(* write begins again.                                                     *)
(*                                                                         *)
(* The promise is WholeSession: what a restore gives is the last state     *)
(* written, whole. Each part can be switched off, and TLC must then find a *)
(* violation.                                                              *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A transaction is atomic, and its version is judged inside it; a       *)
(*   version and a number are given once. A piece is no promise by itself: *)
(*   what the last write names is durable with it, since the medium syncs  *)
(*   what stands in its log before it. The lease and its fence, which      *)
(*   refuse a piece of a process that lost the session sooner than this    *)
(*   does, are EventJournal's.                                             *)
(*                                                                         *)
(* Not modelled: the places of the rows, the rows that moved apart from    *)
(* the others (Write puts the table at once), and the digests of the       *)
(* sealed store. SessionTables has all three, and writes in one step the   *)
(* table whose pieces are told apart here.                                 *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS
    \* processes, the keys and the values of the table
    NProc,
    NKey,
    NVal,
    \* the changes of one state, writes kept, writes not answered or not made, numbers
    MaxRun,
    MaxWrite,
    MaxFail,
    MaxNumber,
    \* a staging takes a number no other had
    NewNumber,
    \* a piece is refused once its number was let go of
    PieceJudged,
    \* so is the write that would name it
    SwitchJudged,
    \* the number is named by the transaction that keeps the session's record
    OneSwitch,
    \* a number the session names is never let go of
    UnnamedOnly

Procs == 1..NProc
Keys == 1..NKey
Numbers == 1..MaxNumber
\* A value of 0 is no row.
Empty == [k \in Keys |-> 0]
In(t) == {k \in Keys : t[k] # 0}
State(n, t) == [n |-> n, rows |-> {<<k, t[k]>> : k \in In(t)}]
NoState == [n |-> 0 - 1, rows |-> {}]

VARIABLES
    \* the session's record: its version, the changes made, the number its table is found by, 0 for
    \* none, the count of the rows there, and the table itself where it is kept whole
    record,
    \* the rows under each number, and what became of the number
    rows,
    standing,
    \* each process: what it does, and the machine it runs with the number it stages under and the
    \* keys it has put there
    pc,
    mem,
    \* the states written, in order; what the last restore gave, and how many were written then
    written,
    gave,
    \* the writes not answered or not made, and whether a session was refused for what is held
    fails,
    refused

vars == <<record, rows, standing, pc, mem, written, gave, fails, refused>>

Table == IF record.num = 0 THEN record.whole ELSE rows[record.num]
Machine == [tab |-> Table, n |-> record.n, ver |-> record.ver, dirty |-> FALSE, num |-> 0,
            put |-> {}]
NoMachine == [tab |-> Empty, n |-> 0, ver |-> 0, dirty |-> FALSE, num |-> 0, put |-> {}]

Init ==
    /\ record = [ver |-> 1, n |-> 0, num |-> 0, cnt |-> 0, whole |-> Empty]
    /\ rows = [i \in Numbers |-> Empty] /\ standing = [i \in Numbers |-> "unused"]
    /\ pc = [p \in Procs |-> "off"] /\ mem = [p \in Procs |-> NoMachine]
    /\ written = <<State(0, Empty)>> /\ gave = [at |-> 0, st |-> NoState]
    /\ fails = 0 /\ refused = FALSE

-----------------------------------------------------------------------------
\* A restore gives the session, or refuses it where the count is not the rows', and starts nothing.
Restore(p) ==
    /\ pc[p] = "off"
    /\ IF record.num = 0 \/ Cardinality(In(Table)) = record.cnt
       THEN /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = Machine]
            /\ gave' = [at |-> Len(written), st |-> State(record.n, Table)] /\ UNCHANGED refused
       ELSE refused' = TRUE /\ UNCHANGED <<pc, mem, gave>>
    /\ UNCHANGED <<record, rows, standing, written, fails>>

\* A process stops, or lets the session go, a staging half made included.
Stop(p) ==
    /\ pc[p] # "off" /\ pc' = [pc EXCEPT ![p] = "off"] /\ mem' = [mem EXCEPT ![p] = NoMachine]
    /\ UNCHANGED <<record, rows, standing, written, gave, fails, refused>>

Run(p, k, v) ==
    /\ pc[p] = "live" /\ mem[p].n < MaxRun /\ mem[p].tab[k] # v
    /\ mem' = [mem EXCEPT ![p].tab[k] = v, ![p].n = @ + 1, ![p].dirty = TRUE]
    /\ UNCHANGED <<record, rows, standing, pc, written, gave, fails, refused>>

-----------------------------------------------------------------------------
Owes(p) == mem[p].dirty /\ Len(written) <= MaxWrite
Stale(p) == mem[p].ver # record.ver

\* The session's record after p's write, its table under the number num.
Record(p, num) ==
    [ver |-> Len(written) + 1, n |-> mem[p].n, num |-> num,
     cnt |-> IF num = 0 THEN 0 ELSE Cardinality(In(mem[p].tab)),
     whole |-> IF num = 0 THEN mem[p].tab ELSE Empty]

\* What becomes of the numbers once the session names num: the one it named is let go of.
Named(num) ==
    [i \in Numbers |-> IF i = num THEN "named"
                       ELSE IF i = record.num THEN "left" ELSE standing[i]]

Settled(p) == [mem[p] EXCEPT !.ver = Len(written) + 1, !.dirty = FALSE, !.num = 0, !.put = {}]
GivenUp(p) == [mem[p] EXCEPT !.num = 0, !.put = {}]

\* The session's record is written over: it was another process's to write meanwhile.
Refused(p) ==
    /\ pc[p] \in {"live", "staging"} /\ Owes(p) /\ Stale(p)
    /\ pc' = [pc EXCEPT ![p] = "off"] /\ mem' = [mem EXCEPT ![p] = NoMachine]
    /\ UNCHANGED <<record, rows, standing, written, gave, fails, refused>>

\* A write in one transaction: the table whole beside the state, or its rows where the session is
\* found by a number, which stand for the ones that moved.
Write(p, num) ==
    /\ pc[p] = "live" /\ Owes(p) /\ ~Stale(p) /\ num \in {0, record.num}
    /\ record' = Record(p, num) /\ standing' = Named(num)
    /\ rows' = (IF num = 0 THEN rows ELSE [rows EXCEPT ![num] = mem[p].tab])
    /\ written' = Append(written, State(mem[p].n, mem[p].tab))
    /\ mem' = [mem EXCEPT ![p] = Settled(p)]
    /\ UNCHANGED <<pc, gave, fails, refused>>

\* A staging begins. Not NewNumber: under the number every one before it had, with what is there.
Begin(p) ==
    /\ pc[p] = "live" /\ Owes(p) /\ ~Stale(p)
    /\ \E i \in Numbers :
           /\ IF NewNumber THEN standing[i] = "unused" /\ \A j \in 1..(i - 1) : standing[j] # "unused"
                           ELSE i = 1
           /\ standing' = [standing EXCEPT ![i] = IF @ = "named" THEN @ ELSE "staged"]
           /\ mem' = [mem EXCEPT ![p].num = i, ![p].put = {}]
    /\ pc' = [pc EXCEPT ![p] = "staging"]
    /\ UNCHANGED <<record, rows, written, gave, fails, refused>>

Stands(p) == standing[mem[p].num] = "staged" \/ ~NewNumber

Piece(p, k) ==
    /\ pc[p] = "staging" /\ mem[p].tab[k] # 0 /\ k \notin mem[p].put
    /\ PieceJudged => Stands(p)
    /\ rows' = [rows EXCEPT ![mem[p].num][k] = mem[p].tab[k]]
    /\ mem' = [mem EXCEPT ![p].put = @ \cup {k}]
    /\ UNCHANGED <<record, standing, pc, written, gave, fails, refused>>

\* The number was let go of meanwhile: a piece or the last write is refused, and the write begins
\* again.
Again(p) ==
    /\ pc[p] = "staging" /\ ~Stands(p)
    /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = GivenUp(p)]
    /\ UNCHANGED <<record, rows, standing, written, gave, fails, refused>>

Whole(p) ==
    /\ pc[p] = "staging" /\ mem[p].put = In(mem[p].tab) /\ ~Stale(p) /\ Len(written) <= MaxWrite
    /\ SwitchJudged => Stands(p)

\* The last write: the session's record, which names the number.
Switch(p) ==
    /\ OneSwitch /\ Whole(p)
    /\ record' = Record(p, mem[p].num) /\ standing' = Named(mem[p].num)
    /\ written' = Append(written, State(mem[p].n, mem[p].tab))
    /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = Settled(p)]
    /\ UNCHANGED <<rows, gave, fails, refused>>

\* It is kept and the process is not told so, or it is not made.
SwitchUnanswered(p, made) ==
    /\ OneSwitch /\ Whole(p) /\ fails < MaxFail /\ fails' = fails + 1
    /\ IF made
       THEN /\ record' = Record(p, mem[p].num) /\ standing' = Named(mem[p].num)
            /\ written' = Append(written, State(mem[p].n, mem[p].tab))
       ELSE UNCHANGED <<record, standing, written>>
    /\ pc' = [pc EXCEPT ![p] = "live"] /\ mem' = [mem EXCEPT ![p] = GivenUp(p)]
    /\ UNCHANGED <<rows, gave, refused>>

\* Not OneSwitch: the record is kept, and the number named by a transaction of its own.
SwitchRecord(p) ==
    /\ ~OneSwitch /\ Whole(p)
    /\ record' = [Record(p, mem[p].num) EXCEPT !.num = record.num, !.whole = record.whole]
    /\ written' = Append(written, State(mem[p].n, mem[p].tab))
    /\ pc' = [pc EXCEPT ![p] = "half"]
    /\ UNCHANGED <<rows, standing, mem, gave, fails, refused>>

SwitchNumber(p) ==
    /\ pc[p] = "half" /\ record.ver = mem[p].ver + 1
    /\ record' = [record EXCEPT !.num = mem[p].num, !.whole = Empty]
    /\ standing' = Named(mem[p].num)
    /\ pc' = [pc EXCEPT ![p] = "live"]
    /\ mem' = [mem EXCEPT ![p] = [GivenUp(p) EXCEPT !.ver = record.ver, !.dirty = FALSE]]
    /\ UNCHANGED <<rows, written, gave, fails, refused>>

-----------------------------------------------------------------------------
\* A number is let go of: marked, emptied a row at a time, and then gone.
Mark(i) ==
    /\ standing[i] = "staged" \/ (~UnnamedOnly /\ standing[i] = "named")
    /\ standing' = [standing EXCEPT ![i] = "left"]
    /\ UNCHANGED <<record, rows, pc, mem, written, gave, fails, refused>>

Take(i, k) ==
    /\ standing[i] = "left" /\ rows[i][k] # 0 /\ rows' = [rows EXCEPT ![i][k] = 0]
    /\ UNCHANGED <<record, standing, pc, mem, written, gave, fails, refused>>

Gone(i) ==
    /\ standing[i] = "left" /\ rows[i] = Empty /\ standing' = [standing EXCEPT ![i] = "gone"]
    /\ UNCHANGED <<record, rows, pc, mem, written, gave, fails, refused>>

LetGo(i) == Mark(i) \/ Gone(i) \/ \E k \in Keys : Take(i, k)

Next ==
    \/ \E p \in Procs :
           \/ Restore(p) \/ Stop(p) \/ Refused(p) \/ Begin(p) \/ Again(p) \/ Switch(p)
           \/ SwitchRecord(p) \/ SwitchNumber(p)
           \/ \E k \in Keys : Piece(p, k) \/ \E v \in 0..NVal : Run(p, k, v)
           \/ \E num \in 0..MaxNumber : Write(p, num)
           \/ \E made \in BOOLEAN : SwitchUnanswered(p, made)
    \/ \E i \in Numbers : LetGo(i)

Spec == Init /\ [][Next]_vars

\* What is let go of is let go of to its end. Nothing says that a session is written.
LiveSpec == Spec /\ \A i \in Numbers : WF_vars(LetGo(i))

-----------------------------------------------------------------------------
\* What a restore gave is the last state written then, whole.
RestoredWhole == gave.at = 0 \/ written[gave.at] = gave.st

\* No session is refused for what is held.
Opens == ~refused

\* The number the session names is not one let go of.
NamedStands == record.num # 0 => standing[record.num] = "named"

\* A number that is gone has no row, so none is left that nothing would ever remove.
NothingBehind == \A i \in Numbers : standing[i] \in {"unused", "gone"} => rows[i] = Empty

\* A number no session names is in the end named or gone.
Emptied == \A i \in Numbers : (standing[i] \in {"staged", "left"}) ~> (standing[i] \in {"named", "gone"})

Service == INSTANCE WholeSession WITH
    Back <- FALSE,
    Nothing <- NoState,
    kept <- written,
    gave <- gave.st

Refines == Service!Spec

=============================================================================
