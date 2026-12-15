------------------------------ MODULE LentSlot ------------------------------
\* The book of a pool whose slots are lent on (docs/adr/0111, D7), as a host
\* hands a frame from the wire to a second machine without a byte copied.
\*
\* A pool holds slots, each free or lent at a generation, and a book that
\* counts the holds of each. A holder holds no slot or the handle of one, the
\* slot's index and its generation: the delivery a frame is lent to, the
\* events of the machines, the hosts. A free slot is lent to the delivery at
\* its next generation, with the delivery's hold. A holder takes a hold of a
\* handle another holds or once held, which the book takes only where the slot
\* is lent at the handle's generation (HoldAtGen); a refused hold is no step.
\* A holder reads the slot it holds, and releases its hold when it reads it no
\* longer; the release that leaves no hold frees the slot (FreeAtLast).
\*
\* Reused: every handle held names a slot lent at its generation, so a slot is
\* never lent again while a hold of it is left. ReadHeld: a holder reads only
\* a slot it holds, so a released slot is never read. BookCounts: the book
\* counts exactly the holders of each slot, and a slot is lent exactly while
\* it counts one. Taken out, FreeAtLast frees a slot another still holds and
\* HoldAtGen takes a hold of a stale handle.
EXTENDS Naturals, FiniteSets

CONSTANTS N,          \* the slots of the pool, 1..N
          Holders,    \* who may hold a slot
          Delivery,   \* the holder a free slot is lent to
          MaxGen,     \* the last generation a slot is lent at
          FreeAtLast, \* a release frees the slot only where it leaves no hold
          HoldAtGen   \* the book takes a hold only of a slot lent at its generation

ASSUME Delivery \in Holders

Slots == 1..N
None == <<0, 0>>
Handles == Slots \X (1..MaxGen)

VARIABLES gen,   \* the generation each slot was last lent at, 0 before its first
          lent,  \* the slot is lent, not free
          count, \* the holds of each slot the book counts
          hold,  \* the handle each holder holds, or None
          read   \* the handle whose slot each holder reads, or None

vars == <<gen, lent, count, hold, read>>

\* The handle names a slot lent at its generation.
Names(x) == lent[x[1]] /\ gen[x[1]] = x[2]

Init == /\ gen = [s \in Slots |-> 0]
        /\ lent = [s \in Slots |-> FALSE]
        /\ count = [s \in Slots |-> 0]
        /\ hold = [h \in Holders |-> None]
        /\ read = [h \in Holders |-> None]

\* A free slot is lent to the delivery at its next generation.
Lend(s) == /\ ~lent[s]
           /\ gen[s] < MaxGen
           /\ hold[Delivery] = None
           /\ gen' = [gen EXCEPT ![s] = @ + 1]
           /\ lent' = [lent EXCEPT ![s] = TRUE]
           /\ count' = [count EXCEPT ![s] = @ + 1]
           /\ hold' = [hold EXCEPT ![Delivery] = <<s, gen[s] + 1>>]
           /\ UNCHANGED read

\* A holder takes a hold of a handle once lent, which the book takes.
Take(h, x) == /\ h # Delivery
              /\ hold[h] = None
              /\ x[2] <= gen[x[1]]
              /\ HoldAtGen => Names(x)
              /\ count' = [count EXCEPT ![x[1]] = @ + 1]
              /\ hold' = [hold EXCEPT ![h] = x]
              /\ UNCHANGED <<gen, lent, read>>

\* A holder reads the slot it holds.
Read(h) == /\ hold[h] # None
           /\ read[h] = None
           /\ read' = [read EXCEPT ![h] = hold[h]]
           /\ UNCHANGED <<gen, lent, count, hold>>

Done(h) == /\ read[h] # None
           /\ read' = [read EXCEPT ![h] = None]
           /\ UNCHANGED <<gen, lent, count, hold>>

\* A holder that reads no longer releases its hold.
Release(h) == LET s == hold[h][1]
              IN /\ hold[h] # None
                 /\ read[h] = None
                 /\ count' = [count EXCEPT ![s] = @ - 1]
                 /\ lent' = [lent EXCEPT ![s] = IF FreeAtLast THEN lent[s] /\ count[s] > 1
                                                             ELSE FALSE]
                 /\ hold' = [hold EXCEPT ![h] = None]
                 /\ UNCHANGED <<gen, read>>

Next == \/ \E s \in Slots : Lend(s)
        \/ \E h \in Holders : \/ \E x \in Handles : Take(h, x)
                              \/ Read(h)
                              \/ Done(h)
                              \/ Release(h)

Spec == Init /\ [][Next]_vars

\* An unreleased slot is never reused.
Reused == \A h \in Holders : hold[h] # None => Names(hold[h])

\* A released slot is never read.
ReadHeld == \A h \in Holders : read[h] # None => read[h] = hold[h] /\ Names(read[h])

\* The book counts exactly the holders of each slot.
BookCounts == \A s \in Slots :
                /\ count[s] = Cardinality({h \in Holders : hold[h] # None /\ hold[h][1] = s})
                /\ lent[s] <=> count[s] > 0

=============================================================================
