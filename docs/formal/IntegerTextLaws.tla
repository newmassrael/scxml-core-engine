--------------------------- MODULE IntegerTextLaws ---------------------------
(***************************************************************************)
(* The laws of Values.tla's IntegerText (docs/adr/0156, D17, amended       *)
(* 2026-12-09): the text of an integer, as every lane joins one to a text, *)
(* over a sample of integers, the small ones, those either side of a power *)
(* of ten and the least and the greatest TLC holds. The text is a minus    *)
(* sign below zero and then decimal digits with no zero before the first   *)
(* that is not, as many as the integer has, read back as the integer; no   *)
(* two integers have one text; and the joins the lanes run spell what this *)
(* one does.                                                               *)
(*                                                                         *)
(* Values.tla's IntegerText takes no part as a parameter, so each part is  *)
(* a constant of this module, TRUE in what Values.tla formalises and FALSE *)
(* in the defect a run of this module puts in its place:                   *)
(*   SignWritten   an integer below zero is written with its minus sign,   *)
(*                 else with its digits alone                              *)
(*   HighOmitted   an integer from -9 to -1 is written with its one digit, *)
(*                 else with the zero DecimalText spells of the digits     *)
(*                 above it first                                          *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    SignWritten,
    \* @type: Bool;
    HighOmitted

VARIABLES
    \* @type: Int;
    n,
    \* @type: Int;
    m

vars == <<n, m>>

\* The integers the laws are held over: every one from -11 to 11, those
\* either side of 100 and of -100, and the two least and the two greatest
\* TLC holds.
\* @type: Set(Int);
Sample ==
    (-11..11) \cup {-101, -100, -99, 99, 100, 101}
        \cup {TLCMin, TLCMin + 1, TLCMax - 1, TLCMax}

Init == n \in Sample /\ m \in Sample

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* The text of the integer x as this run spells it: IntegerText, or the
\* defect a part taken out puts in its place.
\* @type: Int => Seq(Int);
Spelled(x) ==
    LET spelledText == IntegerText(x)
    IN IF ~SignWritten /\ x < 0 THEN Tail(spelledText)
       ELSE IF ~HighOmitted /\ -9 <= x /\ x <= -1 THEN <<45, 48>> \o Tail(spelledText)
       ELSE spelledText

\* The integer a text of decimal digits spells, after a minus sign or none.
\* One below zero is read downwards, digit by digit, so the least integer
\* TLC holds is read without forming the integer it is the negation of.
\* @type: Seq(Int) => Int;
ReadBack(x) ==
    LET \* @type: (Int, Int) => Int;
        ReadBackUp(acc, digit) == acc * 10 + (digit - 48)
        \* @type: (Int, Int) => Int;
        ReadBackDown(acc, digit) == acc * 10 - (digit - 48)
    IN IF Len(x) > 0 /\ x[1] = 45 THEN ApaFoldSeqLeft(ReadBackDown, 0, Tail(x))
       ELSE ApaFoldSeqLeft(ReadBackUp, 0, x)

\* The text of n is a minus sign exactly where n is below zero, and then
\* decimal digits: at least one, no zero first but in the text of 0, as
\* many as n has (d digits where 10^(d-1) is at most its magnitude and
\* 10^d is past it, 10^d formed only where TLC holds it), read back as n.
SpelledAsDecimal ==
    LET text == Spelled(n)
        negative == Len(text) > 0 /\ text[1] = 45
        digits == IF negative THEN Tail(text) ELSE text
        d == Len(digits)
    IN /\ negative <=> n < 0
       /\ d >= 1
       /\ \A i \in DOMAIN digits : 48 <= digits[i] /\ digits[i] <= 57
       /\ digits[1] = 48 => d = 1
       /\ IF n >= 0
          THEN /\ d = 1 \/ n >= 10 ^ (d - 1)
               /\ d = 10 \/ n < 10 ^ d
          ELSE /\ d = 1 \/ n <= -(10 ^ (d - 1))
               /\ d = 10 \/ n > -(10 ^ d)
       /\ ReadBack(text) = n

\* No two integers have one text.
Injective == Spelled(n) = Spelled(m) => n = m

\* Integers joined after a text as the lanes join them (forge::expr's
\* concat_operand): Rust's format!, Go's strconv.FormatInt, C++'s
\* std::to_string, Kotlin's toString, Swift's String and Python's str, each
\* an integer's decimal digits after a minus sign below zero, the text
\* ECMA-262 13.15.3 gives one. The first two are 'E' + (7300 + n) of
\* sce-build/tests/a_string_and_a_number_concatenate_in_every_backend.rs at
\* n = 1 and n = 66, as the lanes run it; then zero, an integer below zero of
\* one digit and of two after a text, and the limits of an int32.
\* @type: Seq({prefix: Seq(Int), value: Int, text: Seq(Int)});
Joins == <<
    [prefix |-> <<69>>, value |-> 7301, text |-> <<69, 55, 51, 48, 49>>],
    [prefix |-> <<69>>, value |-> 7366, text |-> <<69, 55, 51, 54, 54>>],
    [prefix |-> <<>>, value |-> 0, text |-> <<48>>],
    [prefix |-> <<>>, value |-> -7, text |-> <<45, 55>>],
    [prefix |-> <<118, 61>>, value |-> -10, text |-> <<118, 61, 45, 49, 48>>],
    [prefix |-> <<>>, value |-> TLCMax, text |-> <<50, 49, 52, 55, 52, 56, 51, 54, 52, 55>>],
    [prefix |-> <<>>, value |-> TLCMin, text |-> <<45, 50, 49, 52, 55, 52, 56, 51, 54, 52, 56>>]
>>

\* Each join spells what the lanes spell.
SpelledAsLanes ==
    \A i \in DOMAIN Joins : Joins[i].prefix \o Spelled(Joins[i].value) = Joins[i].text

=============================================================================
