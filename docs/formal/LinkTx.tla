---- MODULE LinkTx ----
\* The contract module of the seam `link_tx` (docs/adr/0170, D4), written by
\* `sce-codegen contract-module stdlib/link/link_tx.scxml`, never by hand. Its
\* states are the abstract states and world states the contract reaches,
\* each operation an action of its precondition that chooses its result and
\* the fields its postcondition names and leaves every other field unchanged.
EXTENDS Integers, Sequences

CONSTANTS ByteValues, MaxBytesLength, IntValues

\* The bounds the configuration binds the constants to, by name: a
\* configuration of TLC holds no negative integer.
ExploredByteValues == {0, 1}
ExploredMaxBytesLength == 2
ExploredIntValues == {-1, 0, 1}

VARIABLES state, world

vars == <<state, world>>

\* The byte strings of at most n bytes and of at most MaxBytesLength,
\* each byte of ByteValues.
BytesUpTo(n) ==
    UNION {[1..k -> ByteValues] : k \in 0..(IF n < MaxBytesLength THEN n ELSE MaxBytesLength)}

TxResultValues == {"sent", "dropped"}

Uint64Values == {v \in IntValues : 0 =< v}

Bytes64 == BytesUpTo(64)

StateInitial == [open |-> TRUE]

WorldInitial == [sent |-> <<>>, frames |-> 0]

\* The declared initial values, and the init's contract on its success.
Init ==
    /\ state = StateInitial
    /\ world = WorldInitial

\* The operation `tx`.
Tx ==
    \E frame \in Bytes64 :
        /\ state.open
        /\ \E result \in TxResultValues :
               /\ UNCHANGED state
               /\ world' \in [sent : Bytes64, frames : Uint64Values]
               /\ IF (result = "sent") THEN (world'.sent = frame) ELSE (world'.sent = world.sent)
               /\ IF (result = "sent") THEN (world'.frames = (world.frames + 1)) ELSE (world'.frames = world.frames)

Next == Tx

Spec == Init /\ [][Next]_vars
====
