------------------------------ MODULE Compare ------------------------------
(***************************************************************************)
(* The one comparison of every value (ADR 0151, D2), as TLC reads it, and  *)
(* its laws over small domains (ADR 0165, D9 and C0): a total order, and   *)
(* two values equal exactly when they are one value.                       *)
(*                                                                         *)
(* An integer is compared by its number, FALSE is before TRUE, and every   *)
(* value of parts is compared by one combinator, Lex: the first part that  *)
(* differs decides. A record is Lex of its fields in the order its schema  *)
(* declares them; a value of several record shapes is Lex of its tag and   *)
(* then its record; an optional value is Lex of whether it is there and    *)
(* then its value, so an absent value is first; a list is Lex of its       *)
(* elements and then its length, so a prefix is before what extends it. A  *)
(* text is the list of its bytes, each an unsigned number, which orders it *)
(* by its code points.                                                     *)
(*                                                                         *)
(* The same comparison is written for Verus in                             *)
(* backends/rust/formal-spec/compare.rs, which proves it of every value;   *)
(* this module checks it of every value of each small domain below, three  *)
(* at a time. Each part a law stands on is a constant a run takes out.     *)
(*                                                                         *)
(* An optional value is the sequence of what it holds: <<>> when absent.   *)
(* A value of several shapes is <<tag, record>>.                           *)
(***************************************************************************)
EXTENDS Integers, Sequences

CONSTANTS Signed,               \* an integer is compared by its number, not its bits
          FirstComponentFirst,  \* the combinator reads its parts in the order declared
          LengthDecides,        \* of two lists equal as far as the shorter goes, it is first
          PresenceDecides       \* an absent value is before every value there

VARIABLES kind,   \* the type of the three values
          a, b, c

vars == <<kind, a, b, c>>

Less == "less"
Equal == "equal"
Greater == "greater"

Reversed(order) == CASE order = Less -> Greater
                     [] order = Equal -> Equal
                     [] order = Greater -> Less

\* The one combinator over the comparisons of a value's parts, in the order the
\* value declares them: the first that differs decides.
Differing(orders) == {i \in DOMAIN orders : orders[i] # Equal}
Lex(orders) ==
    IF Differing(orders) = {} THEN Equal
    ELSE LET first == CHOOSE i \in Differing(orders) : \A j \in Differing(orders) : i <= j
             last == CHOOSE i \in Differing(orders) : \A j \in Differing(orders) : i >= j
         IN orders[IF FirstComponentFirst THEN first ELSE last]

\* An integer of eight bits as its bits read unsigned.
Bits(n) == IF n < 0 THEN n + 256 ELSE n

CmpInt(x, y) ==
    LET u == IF Signed THEN x ELSE Bits(x)
        v == IF Signed THEN y ELSE Bits(y)
    IN IF u < v THEN Less ELSE IF u = v THEN Equal ELSE Greater

CmpBool(x, y) == CmpInt(IF x THEN 1 ELSE 0, IF y THEN 1 ELSE 0)

Shorter(x, y) == IF Len(x) <= Len(y) THEN Len(x) ELSE Len(y)

\* A list: its elements by Cmp, then its length.
CmpList(Cmp(_, _), x, y) ==
    Lex([i \in 1..Shorter(x, y) |-> Cmp(x[i], y[i])]
        \o (IF LengthDecides THEN <<CmpInt(Len(x), Len(y))>> ELSE <<>>))

CmpText(x, y) == CmpList(CmpInt, x, y)

\* A record of an integer field and then a truth field.
CmpRecord(x, y) == Lex(<<CmpInt(x[1], y[1]), CmpBool(x[2], y[2])>>)

\* An optional integer: whether it is there, then its value.
CmpOptional(x, y) ==
    Lex((IF PresenceDecides THEN <<CmpBool(x # <<>>, y # <<>>)>> ELSE <<>>)
        \o <<IF x # <<>> /\ y # <<>> THEN CmpInt(x[1], y[1]) ELSE Equal>>)

\* A value of two record shapes, each of one field: its tag, then its record.
CmpUnion(x, y) == Lex(<<CmpInt(x[1], y[1]), IF x[1] = y[1] THEN CmpInt(x[2], y[2]) ELSE Equal>>)

Kinds == {"integer", "truth", "text", "record", "optional", "union"}

Bytes == {0, 1}

Values(k) ==
    CASE k = "integer" -> -2..2
      [] k = "truth" -> BOOLEAN
      [] k = "text" -> {<<>>} \cup {<<x>> : x \in Bytes} \cup {<<x, y>> : x \in Bytes, y \in Bytes}
      [] k = "record" -> (-1..1) \X BOOLEAN
      [] k = "optional" -> {<<>>} \cup {<<i>> : i \in -1..1}
      [] k = "union" -> {0, 1} \X {0, 1}

Cmp(k, x, y) ==
    CASE k = "integer" -> CmpInt(x, y)
      [] k = "truth" -> CmpBool(x, y)
      [] k = "text" -> CmpText(x, y)
      [] k = "record" -> CmpRecord(x, y)
      [] k = "optional" -> CmpOptional(x, y)
      [] k = "union" -> CmpUnion(x, y)

Init == /\ kind \in Kinds
        /\ a \in Values(kind)
        /\ b \in Values(kind)
        /\ c \in Values(kind)

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* The laws. A total order: each pair compares as its reverse reversed, and a
\* value at or below one at or below a third is at or below the third.
TotalOrder ==
    /\ Cmp(kind, a, b) = Reversed(Cmp(kind, b, a))
    /\ (Cmp(kind, a, b) # Greater /\ Cmp(kind, b, c) # Greater) => Cmp(kind, a, c) # Greater

\* Two values compare equal exactly when they are one value.
EqualIsOne == (Cmp(kind, a, b) = Equal) <=> (a = b)

\* What the comparison is, of each case a test of the Rust lane names
\* (every_key_compares_by_one_total_order.rs).
SignedAcrossZero == kind = "integer" => ((Cmp(kind, a, b) = Less) <=> (a < b))

PrefixBeforeExtension ==
    (kind = "text" /\ Len(a) < Len(b) /\ a = SubSeq(b, 1, Len(a))) => Cmp(kind, a, b) = Less

FirstDifferingFieldDecides ==
    (kind = "record" /\ a[1] # b[1]) => Cmp(kind, a, b) = CmpInt(a[1], b[1])

AbsentFirst == (kind = "optional" /\ a = <<>> /\ b # <<>>) => Cmp(kind, a, b) = Less

=============================================================================
