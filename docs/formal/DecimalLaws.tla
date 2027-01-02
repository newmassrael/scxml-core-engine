---------------------------- MODULE DecimalLaws ----------------------------
(***************************************************************************)
(* The laws of Decimal.tla over small domains (docs/adr/0162, D13): every  *)
(* operation on coefficients at and near the ties of a rounding, at scales *)
(* up to two digits apart and results of up to three digits, where no      *)
(* bound of TLC's is reached, each held to the exact number computed       *)
(* another way: a rounding to what the mode says of its distance from the  *)
(* exact quotient, an order to the two numbers at one scale, and a text to *)
(* the number its digits spell. The cut is held to numbers at the bounds.  *)
(***************************************************************************)
EXTENDS Decimal

VARIABLES p,         \* the digits of a result
          upA, upB,  \* powers of ten
          a, b,      \* two coefficients
          mode       \* a rounding's mode

vars == <<p, upA, upB, a, b, mode>>

Modes == {"ties_to_even", "ties_to_away", "toward_positive", "toward_negative", "toward_zero"}

Coefficients == (-6..6) \cup {-150, -99, -50, -25, -15, 15, 25, 50, 99, 150}

Init == /\ p \in 1..3
        /\ upA \in 0..2
        /\ upB \in 0..2
        /\ a \in Coefficients
        /\ b \in Coefficients
        /\ mode \in Modes

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* What a run replaces an operator of Decimal.tla by, one a run: InDecimal by a
\* predicate every integer meets, DecimalRaised by one that answers overflow for
\* what leaves TLC's integers, DecimalRaisedOrder by the order of the two
\* coefficients with no scale, and CoefficientText by the text of the integer.
EveryInteger(digits, c) == TRUE

OverflowPastTLC(up, c) ==
    IF c = 0 \/ up = 0 THEN Ok(c)
    ELSE IF up > TensTLCHolds \/ ProductLeavesTLC(c, 10 ^ up) THEN Fail(Overflow)
    ELSE Ok(c * 10 ^ up)

CoefficientOrder(up, x, y) == IF x < y THEN -1 ELSE IF x > y THEN 1 ELSE 0

UnscaledText(s, c) == IntegerText(c)

Distance(x) == IF x < 0 THEN -x ELSE x

\* An exact coefficient held to p digits, counted by the greatest of them.
Greatest == CASE p = 1 -> 9 [] p = 2 -> 99 [] p = 3 -> 999

Exactly(e, r) == IF Distance(e) <= Greatest THEN r = Ok(e) ELSE r = Fail(Overflow)

\* Whether the integer e is n / d, d positive, rounded once by the mode, told
\* by its distance from n / d (docs/adr/0162, D4; IEEE 754-2019, 4.3).
RoundsTo(n, d, e) ==
    CASE mode = "ties_to_even" ->
             /\ 2 * Distance(e * d - n) <= d
             /\ 2 * Distance(e * d - n) = d => e % 2 = 0
      [] mode = "ties_to_away" ->
             /\ 2 * Distance(e * d - n) <= d
             /\ 2 * Distance(e * d - n) = d => Distance(e * d) > Distance(n)
      [] mode = "toward_positive" -> e * d >= n /\ e * d - n < d
      [] mode = "toward_negative" -> e * d <= n /\ n - e * d < d
      [] mode = "toward_zero" ->
             /\ Distance(e * d) <= Distance(n)
             /\ Distance(n) - Distance(e * d) < d
             /\ e * n >= 0

\* Whether r is what a rounding of n / d answers of p digits.
Rounds(n, d, r) ==
    \E e \in {n \div d, (n \div d) + 1} : RoundsTo(n, d, e) /\ Exactly(e, r)

\* The exact operations answer the exact number, or overflow.
ExactContract ==
    /\ InDecimal(p, a * b) = (Distance(a * b) <= Greatest)
    /\ upA <= p => Exactly(a * 10 ^ upA, DecimalStore(p, upA, a))
    /\ DecimalNegate(a) = Ok(-a)
    /\ Exactly(a * 10 ^ upA + b * 10 ^ upB, DecimalSum(p, upA, upB, a, b))
    /\ Exactly(a * 10 ^ upA - b * 10 ^ upB, DecimalDifference(p, upA, upB, a, b))
    /\ Exactly(a * b, DecimalProduct(p, a, b))

\* A rounding answers the one integer its mode names, rounded once.
RoundingContract ==
    /\ upA <= p => Exactly(a * 10 ^ upA, DecimalQuantize(p, upA, 0, a, mode))
    /\ Rounds(a, 10 ^ upB, DecimalQuantize(p, 0, upB, a, mode))
    /\ upA <= p => Exactly(a * b * 10 ^ upA, DecimalRoundingProduct(p, upA, 0, a, b, mode))
    /\ Rounds(a * b, 10 ^ upB, DecimalRoundingProduct(p, 0, upB, a, b, mode))
    /\ IF b = 0 THEN DecimalRoundingQuotient(p, upA, upB, a, b, mode) = Fail(DivideByZero)
       ELSE Rounds(IF b < 0 THEN -(a * 10 ^ upA) ELSE a * 10 ^ upA,
                   Distance(b) * 10 ^ upB,
                   DecimalRoundingQuotient(p, upA, upB, a, b, mode))

\* An order is that of the two numbers at one scale.
OrderContract ==
    (upA = 0 \/ upB = 0) =>
        LET apart == a * 10 ^ upA - b * 10 ^ upB
        IN DecimalOrder(upA, upB, a, b) = IF apart < 0 THEN -1 ELSE IF apart > 0 THEN 1 ELSE 0

\* The digits of a coefficient's text spell its magnitude, its point stands
\* before the last upA of them, and it starts with no 0 another whole digit
\* follows.
TextContract ==
    LET text == CoefficientText(upA, a)
        Spelled(sum, c) == 10 * sum + (c - 48)
        digits == SelectSeq(text, IsDigit)
        sign == IF a < 0 THEN 1 ELSE 0
    IN /\ FoldSeqLeftStrict(Spelled, 0, digits) = Distance(a)
       /\ Len(text) = sign + Len(digits) + (IF upA = 0 THEN 0 ELSE 1)
       /\ a < 0 => text[1] = 45
       /\ upA > 0 => text[Len(text) - upA] = 46
       /\ Len(digits) > upA
       /\ Len(digits) > upA + 1 => digits[1] # 48

\* At the bounds of TLC's integers: what leaves them is cut, no overflow is
\* answered for it, and an order and a text are never cut.
CutContract ==
    /\ InDecimal(10, TLCMax) /\ InDecimal(10, TLCMin) /\ ~InDecimal(9, TLCMax)
    /\ DecimalStore(10, 2, 21474836) = Ok(2147483600)
    /\ DecimalStore(10, 2, 21474837) = Beyond
    /\ DecimalStore(10, 2, 100000000) = Fail(Overflow)
    /\ DecimalStore(20, 10, 1) = Beyond
    /\ DecimalStore(20, 10, 0) = Ok(0)
    /\ DecimalNegate(TLCMin) = Beyond
    /\ DecimalSum(10, 0, 0, TLCMax, 1) = Beyond
    /\ DecimalDifference(10, 0, 0, TLCMin, 1) = Beyond
    /\ DecimalProduct(12, 65536, 65536) = Beyond
    /\ DecimalQuantize(12, 0, 10, 7, mode) = Beyond
    /\ DecimalRoundingQuotient(12, 10, 0, 1, 3, mode) = Beyond
    /\ DecimalRoundingQuotient(12, 0, 0, TLCMin, -1, mode) = Beyond
    /\ DecimalRoundingQuotient(12, 10, 0, 1, 0, mode) = Fail(DivideByZero)
    /\ DecimalOrder(10, 0, 1, TLCMax) = 1
    /\ DecimalOrder(10, 0, -1, TLCMin) = -1
    /\ DecimalOrder(0, 10, TLCMin, 0) = -1
    /\ DecimalOrder(0, 10, 0, 0) = 0
    \* "-21474836.48", "0.00", "-0.05" and "120".
    /\ CoefficientText(2, TLCMin) = <<45, 50, 49, 52, 55, 52, 56, 51, 54, 46, 52, 56>>
    /\ CoefficientText(2, 0) = <<48, 46, 48, 48>>
    /\ CoefficientText(2, -5) = <<45, 48, 46, 48, 53>>
    /\ CoefficientText(0, 120) = <<49, 50, 48>>

=============================================================================
