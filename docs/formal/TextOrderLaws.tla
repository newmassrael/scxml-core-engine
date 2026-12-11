---------------------------- MODULE TextOrderLaws ----------------------------
(***************************************************************************)
(* The laws of Values.tla's TextOrder (docs/adr/0151, D2; docs/adr/0156,   *)
(* D17, amended 2026-12-09) over every text of at most two code points of  *)
(* U+0061, U+00E9, U+E000 and U+10000, one of each length of UTF-8 (RFC    *)
(* 3629, section 3), the last two ordered the other way round by their     *)
(* UTF-16 code units: a total order (of each text against itself one, of   *)
(* two the one reversed of the other, one text where they are equal,       *)
(* transitive, and every two ordered); a text before every text it begins; *)
(* the first code point that differs deciding, with the pairs of texts it  *)
(* orders written out; and the order of the texts' UTF-8 bytes, which      *)
(* every lane that orders a text by its bytes compares.                    *)
(*                                                                         *)
(* Values.tla's TextOrder takes no part as a parameter, so each part is a  *)
(* constant of this module, TRUE in what Values.tla formalises and FALSE   *)
(* in the defect a run of this module puts in its place:                   *)
(*   LengthDecides   where one text begins the other, the shorter is       *)
(*                   first, else the two are one text, as a comparison of  *)
(*                   the code points both hold and not of their lengths    *)
(*   PrefixBefore    a text is before every text it begins, else after it  *)
(*   ByCodePoint     two texts are ordered by their code points, else by   *)
(*                   their UTF-16 code units (Unicode, section 3.9, D91),  *)
(*                   as Java's and Kotlin's String.compareTo and           *)
(*                   ECMAScript's < order two strings                      *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    LengthDecides,
    \* @type: Bool;
    PrefixBefore,
    \* @type: Bool;
    ByCodePoint

VARIABLES
    \* @type: Seq(Int);
    a,
    \* @type: Seq(Int);
    b,
    \* @type: Seq(Int);
    c

vars == <<a, b, c>>

\* A code point of each length of UTF-8: U+0061, U+00E9, U+E000, U+10000.
\* @type: Set(Int);
Points == {97, 233, 57344, 65536}

\* @type: Set(Seq(Int));
Texts == {<<>>} \cup {<<x>> : x \in Points} \cup {<<x, y>> : x \in Points, y \in Points}

Init == a \in Texts /\ b \in Texts /\ c \in Texts

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* Whether the text x begins the text y.
\* @type: (Seq(Int), Seq(Int)) => Bool;
IsPrefix(x, y) == Len(x) <= Len(y) /\ SubSeq(y, 1, Len(x)) = x

\* The UTF-16 code units of the text x (Unicode, section 3.9, D91): a code
\* point past U+FFFF as its two surrogates.
\* @type: Seq(Int) => Seq(Int);
Utf16(x) ==
    LET \* @type: (Seq(Int), Int) => Seq(Int);
        Utf16Unit(units, point) ==
            units \o (IF point < 65536 THEN <<point>>
                      ELSE <<55296 + (point - 65536) \div 1024, 56320 + ((point - 65536) % 1024)>>)
    IN ApaFoldSeqLeft(Utf16Unit, <<>>, x)

\* The UTF-8 bytes of the text x (RFC 3629, section 3).
\* @type: Seq(Int) => Seq(Int);
Utf8(x) ==
    LET \* @type: (Seq(Int), Int) => Seq(Int);
        Utf8Bytes(bytes, point) ==
            bytes \o (CASE point < 128 -> <<point>>
                        [] point < 2048 -> <<192 + point \div 64, 128 + (point % 64)>>
                        [] point < 65536 -> <<224 + point \div 4096, 128 + ((point \div 64) % 64),
                                              128 + (point % 64)>>
                        [] OTHER -> <<240 + point \div 262144, 128 + ((point \div 4096) % 64),
                                      128 + ((point \div 64) % 64), 128 + (point % 64)>>)
    IN ApaFoldSeqLeft(Utf8Bytes, <<>>, x)

\* The order of the texts x and y as this run reads it: TextOrder, or the
\* defect a part taken out puts in its place.
\* @type: (Seq(Int), Seq(Int)) => Int;
Ordered(x, y) ==
    IF ~ByCodePoint THEN TextOrder(Utf16(x), Utf16(y))
    ELSE IF ~LengthDecides /\ (IsPrefix(x, y) \/ IsPrefix(y, x)) THEN 0
    ELSE IF ~PrefixBefore /\ x # y /\ (IsPrefix(x, y) \/ IsPrefix(y, x)) THEN -TextOrder(x, y)
    ELSE TextOrder(x, y)

\* A total order: each text one with itself, two texts the one reversed of
\* the other, one text only where equal, transitive, and every two ordered.
TotalOrder ==
    /\ Ordered(a, b) \in {-1, 0, 1}
    /\ Ordered(a, a) = 0
    /\ Ordered(a, b) = -Ordered(b, a)
    /\ Ordered(a, b) = 0 => a = b
    /\ (Ordered(a, b) <= 0 /\ Ordered(b, c) <= 0) => Ordered(a, c) <= 0
    /\ Ordered(a, b) <= 0 \/ Ordered(b, a) <= 0

\* A text is before every text it begins.
PrefixFirst == (IsPrefix(a, b) /\ a # b) => Ordered(a, b) = -1

\* Pairs of texts, the first before the second: "A" before "a" and "Z"
\* before "a" (U+0041 and U+005A before U+0061), the empty text first, "a"
\* before "ab", "ab" before "b", "10" before "9" (an order of versions by
\* their code points and not by their numbers), "z" before U+00E9, and
\* U+E000 and U+FFFF before U+10000, which UTF-16 orders after both.
\* @type: Seq({before: Seq(Int), after: Seq(Int)});
Pairs == <<
    [before |-> <<65>>, after |-> <<97>>],
    [before |-> <<90>>, after |-> <<97>>],
    [before |-> <<>>, after |-> <<97>>],
    [before |-> <<97>>, after |-> <<97, 98>>],
    [before |-> <<97, 98>>, after |-> <<98>>],
    [before |-> <<49, 48>>, after |-> <<57>>],
    [before |-> <<122>>, after |-> <<233>>],
    [before |-> <<57344>>, after |-> <<65536>>],
    [before |-> <<65535>>, after |-> <<65536>>]
>>

\* The first code point that differs decides, and the pairs are ordered.
FirstCodePointDecides ==
    /\ \A i \in DOMAIN a :
          (/\ i <= Len(b)
           /\ a[i] # b[i]
           /\ \A j \in 1..(i - 1) : a[j] = b[j])
              => Ordered(a, b) = (IF a[i] < b[i] THEN -1 ELSE 1)
    /\ \A p \in DOMAIN Pairs :
          /\ Ordered(Pairs[p].before, Pairs[p].after) = -1
          /\ Ordered(Pairs[p].after, Pairs[p].before) = 1

\* The order of two texts is the order of their UTF-8 bytes (RFC 3629,
\* section 1), each byte a number of 0..255 TextOrder orders as it orders a
\* code point.
OrderOfUtf8Bytes == Ordered(a, b) = TextOrder(Utf8(a), Utf8(b))

=============================================================================
