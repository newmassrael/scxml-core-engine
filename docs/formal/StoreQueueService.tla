------------------------- MODULE StoreQueueService -------------------------
(***************************************************************************)
(* What the sessions of two pools of one store may rely on of the store    *)
(* binding between them (docs/adr/0182, D9), with no mechanism: no queue,  *)
(* position, lease, fence, reader, mark or window is in it.                *)
(*                                                                         *)
(* A stream is one sending session, a (machine, key), and one receiving    *)
(* key. Of each stream the sending and the receiving session may rely on   *)
(* durable receipt (ReceiptService) and on a durable stream taken in order *)
(* (OrderService with Durable), over one numbering: the envelopes a        *)
(* stream's sender committed are numbered 1, 2, 3, ... in the order it     *)
(* committed them, and what the receiving session keeps is what the order  *)
(* promise delivers. It states no promise of its own: it is the two, for   *)
(* every stream at once, which is what one module that refines it can      *)
(* state in one property.                                                  *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   Nothing: it is what a user may rely on, and names no mechanism.       *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS
    \* the sending sessions and the receiving keys
    \* @type: Set(Int);
    Senders,
    \* @type: Set(Int);
    Keys,
    \* the most envelopes of one stream
    \* @type: Int;
    MaxNumber

Streams == Senders \X Keys

VARIABLES
    \* what ReceiptService holds of each stream: what its sender committed, what its receiving
    \* session took in and keeps, each as <<sending session, number>>, and what the sender is
    \* released from
    \* @type: <<Int, Int>> -> Seq(<<Int, Int>>);
    history,
    \* @type: <<Int, Int>> -> Seq(<<Int, Int>>);
    taken,
    \* @type: <<Int, Int>> -> Seq(<<Int, Int>>);
    kept,
    \* @type: <<Int, Int>> -> Set(<<Int, Int>>);
    receipted

vars == <<history, taken, kept, receipted>>

\* The numbers of what a stream's receiving session keeps, in the order it keeps them.
\* @type: (Seq(<<Int, Int>>)) => Seq(Int);
Numbers(s) == [i \in 1..Len(s) |-> s[i][2]]

\* @type: (Seq(Int)) => Set(Int);
NumberSet(s) == {s[i] : i \in 1..Len(s)}

Receipt(st) == INSTANCE ReceiptService WITH
    Envelopes <- {st[1]} \X (1..MaxNumber),
    history <- history[st],
    taken <- taken[st],
    kept <- kept[st],
    receipted <- receipted[st]

\* A stream is durable: nothing of it is told lost. What reached the receiving session, for the
\* order promise, is what it keeps.
Order(st) == INSTANCE OrderService WITH
    MaxNumber <- MaxNumber,
    Durable <- TRUE,
    sent <- Len(history[st]),
    arrived <- NumberSet(Numbers(kept[st])),
    delivered <- Numbers(kept[st]),
    told <- {}

\* The envelopes of a stream are numbered in the order its sender committed them.
Numbered == \A st \in Streams : \A i \in 1..Len(history[st]) : history[st][i] = <<st[1], i>>

Init ==
    /\ history = [st \in Streams |-> <<>>]
    /\ taken = [st \in Streams |-> <<>>]
    /\ kept = [st \in Streams |-> <<>>]
    /\ receipted = [st \in Streams |-> {}]
    /\ \A st \in Streams : Receipt(st)!Init /\ Order(st)!Init

\* Every stream moves as both promises allow it, or stays: one step of a deployment may move several
\* streams at once (a receiving session keeps what several senders sent it in one checkpoint).
Next ==
    /\ \A st \in Streams :
           /\ Receipt(st)!Next \/ UNCHANGED Receipt(st)!vars
           /\ Order(st)!Next \/ UNCHANGED Order(st)!vars
    /\ Numbered'

Spec == Init /\ [][Next]_vars

=============================================================================
