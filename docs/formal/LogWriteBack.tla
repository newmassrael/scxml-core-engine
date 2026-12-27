----------------------------- MODULE LogWriteBack -----------------------------
(***************************************************************************)
(* How the processes of one store write SQLite's log back into its file    *)
(* (docs/adr/0248, D8). A commit appends to the log. A pass copies the     *)
(* log's pages into the file and records how far it came, and a write that *)
(* begins once all of it is there starts the log again from its beginning. *)
(*                                                                         *)
(* A pass reads how long the log is, and after that how far the one before *)
(* it came. A log started again between the two makes it copy what the     *)
(* file has already and record the length of the log that was: SQLite      *)
(* before 3.51.3 does not see that, and calls it the WAL-reset bug. What   *)
(* was committed since then counts as copied, and is lost once the log is  *)
(* as long again (ReadsLast). Only a connection that has the database's    *)
(* write lock starts the log again, so a process makes a pass with the     *)
(* lock held, on a connection beside the one that has it.                  *)
(*                                                                         *)
(* The parts, each a constant TRUE in the store, and each taken out by a   *)
(* run that must find what it breaks:                                      *)
(*   PassHoldsLock  a pass is made under the write lock, and not by a      *)
(*                  process that has just let go of it                     *)
(*   BeginAgain     the transaction the pass was made under ends, and the  *)
(*                  write is made in one begun after it: one begun before  *)
(*                  reads the log, and starts it again never               *)
(*   Spaced         the pass after one is due Mark pages later, and not at *)
(*                  the next write, which a reader may keep from copying   *)
(*                  anything too                                           *)
(*   StopsAtReader  a pass copies nothing a standing reader does not see,  *)
(*                  and nothing at all beside one that reads the file      *)
(*                  alone. It is SQLite's part and not the store's         *)
(*                                                                         *)
(* A reader stands as long as it will. No pass goes past where it reads,   *)
(* and while it reads the log nobody starts that again. held is the        *)
(* longest the log was as a reader kept a pass from its end or a write     *)
(* from the beginning: Bounded says how much longer it gets.               *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   SQLite's locks: one connection has the write lock and one makes a     *)
(*     pass; a process that stops has neither any more, and may leave a    *)
(*     part of a pass's pages in the file.                                 *)
(*   A page is one frame, and a commit one page.                           *)
(*   The log is synced before its pages are copied, and the file before    *)
(*     the log is started again. A loss of power, and the reading of the   *)
(*     log when nobody has the file open, are SQLite's to show.            *)
(*   The pass and the transaction after it are made in one turn (D7). A    *)
(*     process that waited half its bound for the turn and went on without *)
(*     it may write between the two: the log then gets longer by that      *)
(*     write, and nothing is lost.                                         *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS
    \* processes, pages of the file, the commits and the stops of a run
    NProc,
    NPage,
    MaxCommit,
    MaxStop,
    \* how long the log is when a process makes a pass
    Mark,
    PassHoldsLock,
    BeginAgain,
    Spaced,
    StopsAtReader

Procs == 1..NProc
Pages == 1..NPage

VARIABLES
    \* the frames of the log, how many of them a pass recorded as copied, and the file
    log,
    copied,
    file,
    \* each page as the last commit left it
    last,
    \* who has the write lock and who makes a pass, 0 for nobody
    lock,
    passes,
    \* each process: what it does, whether its transaction began with the whole log in the file, the
    \* log its pass read the length of, and from where to where it copies
    pc,
    whole,
    saw,
    range,
    \* each process: how long the log was at its last commit or pass, 0 after a pass that copied all of
    \* it; how long it is when a pass is due; and how long the log was that a pass copied whole for the
    \* write that is being made, 0 where none did
    length,
    due,
    passed,
    \* a reader: whether one stands, how much of the log it reads, 0 for the file alone, and the pages
    \* as they were when it began
    reader,
    \* the longest the log was as a reader kept it from starting again
    held,
    commits,
    stops,
    \* the commits since each process's last pass, no further than Mark, and whether a pass was
    \* made before there were as many
    since,
    early

vars == <<log, copied, file, last, lock, passes, pc, whole, saw, range, length, due, passed, reader,
          held, commits, stops, since, early>>

Min(a, b) == IF a < b THEN a ELSE b
Max(a, b) == IF a < b THEN b ELSE a
Highest(S) == CHOOSE x \in S : \A y \in S : y <= x

\* The page g by the frames from + 1 to to of the log l, and by the file where none of them has it.
By(l, from, to, g) ==
    LET at == {i \in (from + 1)..to : l[i].page = g}
    IN IF at = {} THEN file[g] ELSE l[Highest(at)].value

NoReader == [stands |-> FALSE, upto |-> 0, sees |-> [g \in Pages |-> 0]]
InLog == reader.stands /\ reader.upto > 0
InFile == reader.stands /\ reader.upto = 0

Init ==
    /\ log = <<>> /\ copied = 0
    /\ file = [g \in Pages |-> 0] /\ last = [g \in Pages |-> 0]
    /\ lock = 0 /\ passes = 0
    /\ pc = [p \in Procs |-> "idle"] /\ whole = [p \in Procs |-> FALSE]
    /\ saw = [p \in Procs |-> <<>>] /\ range = [p \in Procs |-> <<0, 0>>]
    /\ length = [p \in Procs |-> 0] /\ due = [p \in Procs |-> Mark]
    /\ passed = [p \in Procs |-> 0] /\ reader = NoReader /\ held = 0
    /\ commits = 0 /\ stops = 0
    /\ since = [p \in Procs |-> 0] /\ early = FALSE

-----------------------------------------------------------------------------
Copying == \E p \in Procs : pc[p] = "copies"
IsDue(p) == length[p] >= due[p]

\* A transaction has the write lock from its start.
Begin(p) ==
    /\ pc[p] = "idle" /\ lock = 0 /\ commits < MaxCommit /\ lock' = p
    /\ whole' = [whole EXCEPT ![p] = copied = Len(log) /\ ~Copying]
    /\ pc' = [pc EXCEPT ![p] = IF PassHoldsLock /\ IsDue(p) THEN "due" ELSE "writes"]
    /\ UNCHANGED <<log, copied, file, last, passes, saw, range, length, due, passed, reader, held,
                   commits, stops, since, early>>

\* A pass begins: it reads how long the log is.
Pass(p) ==
    /\ IF PassHoldsLock THEN pc[p] = "due" ELSE pc[p] = "idle" /\ IsDue(p)
    /\ passes = 0 /\ passes' = p
    /\ pc' = [pc EXCEPT ![p] = "passes"] /\ saw' = [saw EXCEPT ![p] = log]
    /\ early' = (early \/ since[p] < Mark) /\ since' = [since EXCEPT ![p] = 0]
    /\ UNCHANGED <<log, copied, file, last, lock, whole, range, length, due, passed, reader, held,
                   commits, stops>>

\* A pass is over, with as much of the log copied as now says. One that was kept from the end is made
\* again Mark pages later; after one that was not the log starts again.
Over(p, now) ==
    LET all == now = Len(saw[p]) IN
    /\ passes' = 0
    /\ due' = (IF Spaced THEN [due EXCEPT ![p] = IF all THEN Mark ELSE Len(saw[p]) + Mark] ELSE due)
    /\ length' = [length EXCEPT ![p] = IF all THEN 0 ELSE Len(saw[p])]
    /\ passed' = [passed EXCEPT ![p] = IF all /\ PassHoldsLock THEN now ELSE 0]
    /\ held' = (IF all THEN held ELSE Max(held, Len(log)))
    /\ pc' = [pc EXCEPT ![p] = IF PassHoldsLock THEN "writes" ELSE "idle"]
    /\ whole' = (IF BeginAgain THEN [whole EXCEPT ![p] = now = Len(log)] ELSE whole)
    /\ saw' = [saw EXCEPT ![p] = <<>>] /\ range' = [range EXCEPT ![p] = <<0, 0>>]

\* It reads how far the one before it came, and copies from there to where the reader stands. A
\* connection that reads the file alone keeps it from copying at all.
Judge(p) ==
    /\ pc[p] = "passes"
    /\ LET to == IF StopsAtReader /\ InLog THEN Min(reader.upto, Len(saw[p])) ELSE Len(saw[p])
           free == ~(StopsAtReader /\ InFile) /\ ~\E q \in Procs : pc[q] = "writes" /\ whole[q]
       IN IF copied < to /\ free
          THEN /\ pc' = [pc EXCEPT ![p] = "copies"] /\ range' = [range EXCEPT ![p] = <<copied, to>>]
               /\ UNCHANGED <<passes, due, length, passed, held, whole, saw>>
          ELSE Over(p, copied)
    /\ UNCHANGED <<log, copied, file, last, lock, reader, commits, stops, since, early>>

\* The file with the pages S of what p copies.
Put(p, S) ==
    [g \in Pages |-> IF g \in S THEN By(saw[p], range[p][1], range[p][2], g) ELSE file[g]]

Copy(p) ==
    /\ pc[p] = "copies" /\ file' = Put(p, Pages) /\ copied' = range[p][2] /\ Over(p, range[p][2])
    /\ UNCHANGED <<log, last, lock, reader, commits, stops, since, early>>

\* A write of the page g. It starts the log again where its transaction began with the whole of it in
\* the file and nobody reads it. A log no longer after p's commit than p knew it was started again
\* meanwhile, and a pass is due as of a new one. One longer than p's own pass just copied whole was
\* not, for a reader, and the next pass is due Mark pages later.
Commit(p, g) ==
    /\ pc[p] = "writes" /\ commits < MaxCommit
    /\ LET frame == [page |-> g, value |-> commits + 1]
           again == whole[p] /\ ~InLog
           now == IF again THEN <<frame>> ELSE Append(log, frame)
       IN /\ log' = now /\ copied' = (IF again THEN 0 ELSE copied)
          /\ last' = [last EXCEPT ![g] = commits + 1]
          /\ length' = [length EXCEPT ![p] = Len(now)]
          /\ due' = (IF ~Spaced THEN due
                     ELSE IF passed[p] > 0 /\ Len(now) > passed[p]
                          THEN [due EXCEPT ![p] = Len(now) + Mark]
                     ELSE IF Len(now) <= length[p] THEN [due EXCEPT ![p] = Mark] ELSE due)
          /\ held' = (IF whole[p] /\ ~again THEN Max(held, Len(now)) ELSE held)
          /\ passed' = [passed EXCEPT ![p] = 0]
    /\ commits' = commits + 1 /\ since' = [q \in Procs |-> Min(since[q] + 1, Mark)]
    /\ lock' = 0 /\ pc' = [pc EXCEPT ![p] = "idle"] /\ whole' = [whole EXCEPT ![p] = FALSE]
    /\ UNCHANGED <<file, passes, saw, range, reader, stops, early>>

\* A write that is refused keeps nothing. One a pass was made for leaves p not knowing whether the log
\* will start again, so its next pass may come sooner.
Refused(p) ==
    /\ pc[p] = "writes" /\ lock' = 0
    /\ passed' = [passed EXCEPT ![p] = 0]
    /\ since' = (IF passed[p] > 0 THEN [since EXCEPT ![p] = Mark] ELSE since)
    /\ pc' = [pc EXCEPT ![p] = "idle"] /\ whole' = [whole EXCEPT ![p] = FALSE]
    /\ UNCHANGED <<log, copied, file, last, passes, saw, range, length, due, reader, held, commits,
                   stops, early>>

\* A process stops at any moment, in the middle of a pass too, and another begins in its place.
Stop(p) ==
    /\ stops < MaxStop /\ stops' = stops + 1
    /\ \E S \in SUBSET Pages :
           /\ pc[p] # "copies" => S = {}
           /\ file' = Put(p, S)
    /\ lock' = (IF lock = p THEN 0 ELSE lock) /\ passes' = (IF passes = p THEN 0 ELSE passes)
    /\ pc' = [pc EXCEPT ![p] = "idle"] /\ whole' = [whole EXCEPT ![p] = FALSE]
    /\ saw' = [saw EXCEPT ![p] = <<>>] /\ range' = [range EXCEPT ![p] = <<0, 0>>]
    /\ length' = [length EXCEPT ![p] = 0] /\ due' = [due EXCEPT ![p] = Mark]
    /\ passed' = [passed EXCEPT ![p] = 0] /\ since' = [since EXCEPT ![p] = Mark]
    /\ UNCHANGED <<log, copied, last, reader, held, commits, early>>

\* A reader begins, at the last commit: by the file alone where the whole log is in it.
Read ==
    /\ ~reader.stands /\ ~(copied = Len(log) /\ Copying)
    /\ reader' = [stands |-> TRUE, upto |-> IF copied = Len(log) THEN 0 ELSE Len(log), sees |-> last]
    /\ UNCHANGED <<log, copied, file, last, lock, passes, pc, whole, saw, range, length, due, passed,
                   held, commits, stops, since, early>>

Done ==
    /\ reader.stands /\ reader' = NoReader
    /\ UNCHANGED <<log, copied, file, last, lock, passes, pc, whole, saw, range, length, due, passed,
                   held, commits, stops, since, early>>

Next ==
    \/ \E p \in Procs :
           \/ Begin(p) \/ Pass(p) \/ Judge(p) \/ Copy(p) \/ Refused(p) \/ Stop(p)
           \/ \E g \in Pages : Commit(p, g)
    \/ Read \/ Done

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
\* A read that begins now is given what was committed last.
ReadsLast ==
    \A g \in Pages : last[g] = IF copied = Len(log) THEN file[g] ELSE By(log, 0, Len(log), g)

\* A reader is given what was committed when it began, for as long as it stands.
ReaderKeeps == reader.stands => \A g \in Pages : reader.sees[g] = By(log, 0, reader.upto, g)

\* The log is no longer than Mark pages and one commit of each process past where a reader last kept
\* it: a process finds that a pass is due by its own commit, and makes it with its next.
Bounded == Len(log) <= held + Mark - 1 + NProc + stops

\* No process makes a pass before as many commits as Mark were made since its last one, whatever a
\* reader keeps it from.
NotEarly == ~early

=============================================================================
