-------------------------- MODULE EventJournalLemmas --------------------------
(***************************************************************************)
(* The lemmas the proof of the follower's invariant cites (docs/adr/0179,  *)
(* D2): the least of a set of positions, the horizon below every           *)
(* transaction under way, the first entry a follower can read, what an     *)
(* answer as of a position keeps while the journal grows, and the two      *)
(* steps whose argument is longer than a cell. Each assumes the facts of   *)
(* type it reads by their names, and no other (docs/adr/0221, D2), and is  *)
(* proved here.                                                            *)
(***************************************************************************)
EXTENDS EventJournalAssumptions, NaturalsInduction, TLAPS

LEMMA MaxPosNat == MaxPos \in Nat
  BY JournalAssumptions DEF MaxPos

\* A set of naturals that is not empty has a least element.
LEMMA SmallestPosition ==
  ASSUME NEW S \in SUBSET Nat, S # {}
  PROVE  \E m \in S : \A x \in S : m <= x
<1>1. PICK n \in S : TRUE
  OBVIOUS
<1> DEFINE InS(k) == k \in S
<1>2. n \in Nat /\ InS(n)
  BY <1>1
<1> HIDE DEF InS
<1>3. \E m \in Nat : InS(m) /\ \A k \in 0 .. m-1 : ~ InS(k)
  BY <1>2, SmallestNatural, Isa
<1>4. PICK m \in Nat : InS(m) /\ \A k \in 0 .. m-1 : ~ InS(k)
  BY <1>3
<1> USE DEF InS
<1>5. \A x \in S : m <= x
  BY <1>4
<1>6. QED
  BY <1>4, <1>5

\* The horizon is a number below the next position and below every transaction under way.
LEMMA LimitFacts ==
  ASSUME OpenTyped, NextposTyped, PositionsBelowNext
  PROVE  /\ Limit \in Int
         /\ Limit < nextpos
         /\ \A t \in open : Limit < t.pos
<1> USE JournalAssumptions
<1>1. CASE open = {}
  BY <1>1 DEF Limit, NextposTyped
<1>2. CASE open # {}
  <2> DEFINE OpenPositions == {t.pos : t \in open}
  <2>1. OpenPositions \in SUBSET Nat /\ OpenPositions # {}
    BY <1>2 DEF OpenTyped, Transactions
  <2> HIDE DEF OpenPositions
  <2>2. \E m \in OpenPositions : \A x \in OpenPositions : m <= x
    BY <2>1, SmallestPosition
  <2> USE DEF OpenPositions
  <2> DEFINE Least == CHOOSE q \in {t.pos : t \in open} : \A r \in {t.pos : t \in open} : q <= r
  <2>3. Least \in OpenPositions /\ \A x \in OpenPositions : Least <= x
    BY <2>2
  <2>4. Limit = Least - 1
    BY <1>2 DEF Limit
  <2>5. Least < nextpos
    BY <2>3 DEF PositionsBelowNext
  <2>6. QED
    BY <2>1, <2>3, <2>4, <2>5 DEF OpenTyped, NextposTyped, Transactions
<1>3. QED
  BY <1>1, <1>2

\* The entry a follower reads next is one it can read, at the least position of them.
LEMMA FirstFacts ==
  ASSUME LogTyped, Readable # {}
  PROVE  /\ First \in Readable
         /\ \A o \in Readable : First.pos <= o.pos
<1> DEFINE ReadablePositions == {e.pos : e \in Readable}
<1>1. ReadablePositions \in SUBSET Nat /\ ReadablePositions # {}
  BY DEF Readable, LogTyped, EntryRecords
<1> HIDE DEF ReadablePositions
<1>2. \E m \in ReadablePositions : \A x \in ReadablePositions : m <= x
  BY <1>1, SmallestPosition
<1> USE DEF ReadablePositions
<1>3. PICK m \in ReadablePositions : \A x \in ReadablePositions : m <= x
  BY <1>2
<1>4. PICK e \in Readable : e.pos = m
  BY <1>3
<1>5. \E f \in Readable : \A o \in Readable : f.pos <= o.pos
  BY <1>3, <1>4
<1>6. QED
  BY <1>5 DEF First

\* What the journal held as of a moment is the same while the journal is.
LEMMA AsOfKeptWhileLogIs ==
  ASSUME log' = log
  PROVE  \A q : AsOf(q)' = AsOf(q)
  BY DEF AsOf

\* The answers given are of their type after a step that changes neither them nor the journal.
LEMMA AskedKeptWhileLogIs ==
  ASSUME AskedTyped, log' = log, asked' = asked
  PROVE  AskedTyped'
<1>1. \A q : AsOf(q)' = AsOf(q)
  BY AsOfKeptWhileLogIs
<1>2. QED
  BY <1>1 DEF AskedTyped

\* An answer as of a position is kept when a transaction commits: its entry is above the position.
LEMMA CommitKeepsAsked ==
  ASSUME OpenTyped, AskedTyped, AskedBelow, NEW t \in open, Commit(t)
  PROVE  AskedTyped'
<1> USE JournalAssumptions
<1>1. asked' = asked
  BY DEF Commit
<1>2. log' = log \/ log' = log \cup {Entry(t)}
  BY DEF Commit
<1>3. t.pos \in Nat
  BY DEF OpenTyped, Transactions
<1>4. SUFFICES ASSUME NEW a \in asked
               PROVE  a \in {[r |-> q, held |-> AsOf(q)'] : q \in 1..MaxPos}
  BY <1>1 DEF AskedTyped
<1>5. PICK q \in 1..MaxPos : a = [r |-> q, held |-> AsOf(q)]
  BY DEF AskedTyped
<1>6. q < t.pos
  BY <1>5 DEF AskedBelow
<1>7. AsOf(q)' = AsOf(q)
  BY <1>2, <1>3, <1>6 DEF AsOf, Entry
<1>8. QED
  BY <1>5, <1>7

\* A commit keeps each entry at or below the cursor done once and none above: the entry it writes
\* is above the cursor, and its input was done by no one, for no entry of it was written before.
LEMMA CommitKeepsApplied ==
  ASSUME OpenTyped, LogTyped, StTyped, CursorTyped, AppliedTyped, OpenFenced, EntriesWritten,
         CursorBelowOpen, AppliedOnlyLogged, AppliedByCursor, NEW t \in open, Commit(t)
  PROVE  AppliedByCursor'
<1> USE JournalAssumptions
<1>1. applied' = applied /\ cursor' = cursor
  BY DEF Commit
<1>2. CASE t.f # fence[t.s]
  <2>1. log' = log
    BY <1>2 DEF Commit
  <2>2. QED
    BY <1>1, <2>1 DEF AppliedByCursor
<1>3. CASE t.f = fence[t.s]
  <2>1. log' = log \cup {Entry(t)}
    BY <1>3 DEF Commit
  <2>2. t.n = st[t.s] + 1
    BY <1>3 DEF OpenFenced
  <2>3. /\ t.s \in Sess
        /\ t.n \in 1..MaxInput
        /\ t.pos \in Nat
        /\ cursor \in Nat
        /\ st[t.s] \in Nat
        /\ applied \in [Sess \X (1..MaxInput) -> 0..2]
    BY DEF OpenTyped, StTyped, CursorTyped, AppliedTyped, Transactions
  <2>4. \A e \in log : <<e.s, e.n>> # <<t.s, t.n>>
    BY <2>2, <2>3 DEF EntriesWritten, LogTyped, EntryRecords
  <2>5. applied[<<t.s, t.n>>] = 0
    BY <2>3, <2>4 DEF AppliedOnlyLogged
  <2>6. cursor < t.pos
    BY DEF CursorBelowOpen
  <2>7. Entry(t).pos = t.pos /\ Entry(t).s = t.s /\ Entry(t).n = t.n
    BY DEF Entry
  <2>8. QED
    BY <1>1, <2>1, <2>3, <2>5, <2>6, <2>7 DEF AppliedByCursor
<1>4. QED
  BY <1>2, <1>3

\* A follower that reads the first entry it can read keeps each entry at or below its cursor done
\* once and none above: no entry it can read lies below the first.
LEMMA FollowKeepsApplied ==
  ASSUME LogTyped, OpenTyped, NextposTyped, CursorTyped, AppliedTyped, PositionsBelowNext,
         PositionsOnce, AppendOnce, AppliedByCursor, Follow
  PROVE  AppliedByCursor'
<1> USE JournalAssumptions
<1>1. Readable # {}
  BY DEF Follow
<1>2. /\ First \in Readable
      /\ \A o \in Readable : First.pos <= o.pos
  BY <1>1, FirstFacts
<1>3. /\ First \in log
      /\ cursor < First.pos
      /\ First.pos <= Limit
  BY <1>2 DEF Readable
<1>4. /\ applied' = [applied EXCEPT ![<<First.s, First.n>>] = @ + 1]
      /\ cursor' = First.pos
      /\ log' = log
  BY DEF Follow
<1>5. /\ First.pos \in Nat
      /\ First.s \in Sess
      /\ First.n \in 1..MaxInput
      /\ cursor \in Nat
      /\ applied \in [Sess \X (1..MaxInput) -> 0..2]
  BY <1>3 DEF LogTyped, CursorTyped, AppliedTyped, EntryRecords
<1>6. applied[<<First.s, First.n>>] = 0
  BY <1>3, <1>5 DEF AppliedByCursor
<1>7. Limit \in Int
  BY LimitFacts
<1>8. SUFFICES ASSUME NEW d \in log'
               PROVE  applied'[<<d.s, d.n>>] = IF d.pos <= cursor' THEN 1 ELSE 0
  BY DEF AppliedByCursor
<1>9. /\ d \in log
      /\ d.pos \in Nat
      /\ d.s \in Sess
      /\ d.n \in 1..MaxInput
  BY <1>4 DEF LogTyped, EntryRecords
<1>10. CASE d = First
  BY <1>4, <1>5, <1>6, <1>10
<1>11. CASE d # First
  <2>1. <<d.s, d.n>> # <<First.s, First.n>>
    BY <1>3, <1>9, <1>11 DEF AppendOnce
  <2>2. applied'[<<d.s, d.n>>] = applied[<<d.s, d.n>>]
    BY <1>4, <1>5, <1>9, <2>1
  <2>3. applied[<<d.s, d.n>>] = IF d.pos <= cursor THEN 1 ELSE 0
    BY <1>9 DEF AppliedByCursor
  <2>4. d.pos # First.pos
    BY <1>3, <1>9, <1>11 DEF PositionsOnce
  <2>5. ~ (cursor < d.pos /\ d.pos < First.pos)
    <3> SUFFICES ASSUME cursor < d.pos, d.pos < First.pos
                 PROVE  FALSE
      OBVIOUS
    <3>1. d \in Readable
      BY <1>3, <1>5, <1>7, <1>9 DEF Readable
    <3>2. QED
      BY <1>2, <1>5, <1>9, <3>1
  <2>6. (d.pos <= cursor) <=> (d.pos <= First.pos)
    BY <1>3, <1>5, <1>9, <2>4, <2>5
  <2>7. QED
    BY <1>4, <2>2, <2>3, <2>6
<1>12. QED
  BY <1>10, <1>11

=============================================================================