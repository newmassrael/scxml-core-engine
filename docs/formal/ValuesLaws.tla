----------------------------- MODULE ValuesLaws -----------------------------
(***************************************************************************)
(* The laws of Values.tla over a small domain (docs/adr/0156, D17), as     *)
(* Compare.tla states its own: a text's bound counts its UTF-8 bytes, each *)
(* scalar value of one to four bytes (RFC 3629, section 3: U+0024, U+00A2, *)
(* U+20AC and U+10348 are the examples it gives of each), so a text is of  *)
(* string[n] exactly when its bytes are at most n.                         *)
(***************************************************************************)
EXTENDS Values

VARIABLES t,   \* a text of at most two scalar values
          n    \* a bound

vars == <<t, n>>

\* A scalar value of each UTF-8 length, and its bytes as RFC 3629 counts them.
Points == {36, 162, 8364, 66376}
BytesOf(c) == CASE c = 36 -> 1 [] c = 162 -> 2 [] c = 8364 -> 3 [] c = 66376 -> 4

Texts == {<<>>} \cup {<<x>> : x \in Points} \cup {<<x, y>> : x \in Points, y \in Points}

Init == t \in Texts /\ n \in 0..8

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* A text is of string[n] exactly when its bytes are at most n.
BoundCountsBytes ==
    IsText(t, n) <=> (ApaFoldSeqLeft(LAMBDA total, c : total + BytesOf(c), 0, t) <= n)

=============================================================================
