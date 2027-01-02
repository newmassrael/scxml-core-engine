------------------------------ MODULE Decimal ------------------------------
(***************************************************************************)
(* The arithmetic of decimal(P, S) as every lane computes it               *)
(* (docs/adr/0162): a value is held exactly, as its coefficient, the       *)
(* integer value * 10^S, and a coefficient says no number without the      *)
(* scale its type gives it. The build decides every type before the model  *)
(* is written (docs/adr/0162, D3 to D5), so an operation here is given the *)
(* digits p its result holds and the power of ten each coefficient is      *)
(* raised or dropped by, and computes integers alone. Each answers Ok,     *)
(* Fail or Beyond as the operations of Checked.tla do.                     *)
(*                                                                         *)
(* A rounding is written once (Rounded), of an exact integer over a        *)
(* positive one, by the five modes of sce:std/decimal/rounding.scxml, each *)
(* an operator a run replaces to take it out: a run of DecimalLaws has     *)
(* ties go toward zero, and one has every integer a coefficient.           *)
(*                                                                         *)
(* Under CutToTLC no coefficient past TLC's integers is formed: an         *)
(* operation whose result, or an intermediate of it, is one answers        *)
(* Beyond, and a power of ten past them, 10^10 or more, is never formed.   *)
(* An order of two numbers forms neither number at the scale of the other, *)
(* so it is never cut.                                                     *)
(***************************************************************************)
EXTENDS Checked

\* The most digits a power of ten TLC holds has after its 1.
\* @type: Int;
TensTLCHolds == 9

\* Whether the integer c is a coefficient of at most p digits. Every integer
\* TLC holds is one of ten digits or fewer.
\* @type: (Int, Int) => Bool;
InDecimal(p, c) ==
    \/ CutToTLC /\ p > TensTLCHolds
    \/ -(10 ^ p) < c /\ c < 10 ^ p

\* The exact coefficient c, which the caller formed within the checker's
\* range, held to p digits.
\* @type: (Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalHeld(p, c) == IF InDecimal(p, c) THEN Ok(c) ELSE Fail(Overflow)

\* The coefficient c at a scale up more than its own: c * 10^up.
\* @type: (Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalRaised(up, c) ==
    IF c = 0 \/ up = 0 THEN Ok(c)
    ELSE IF CutToTLC /\ up > TensTLCHolds THEN Beyond
    ELSE IF CutToTLC /\ ProductLeavesTLC(c, 10 ^ up) THEN Beyond
    ELSE Ok(c * 10 ^ up)

\* A number whose coefficient is c, an integer among them (a decimal of no
\* fraction digits), in a place of p digits whose scale is up more
\* (docs/adr/0162, D2): overflow where the place does not hold it, which the
\* digits it has tell before it is raised.
\* @type: (Int, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalStore(p, up, c) ==
    IF InDecimal(p - up, c) THEN DecimalRaised(up, c) ELSE Fail(Overflow)

\* -c, of as many digits as c.
\* @type: Int => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalNegate(c) == IF CutToTLC /\ c = TLCMin THEN Beyond ELSE Ok(-c)

\* a + b and a - b at the greater of the two scales, the scale of a being
\* upA less than it and the scale of b upB less.
\* @type: (Int, Int, Int, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalSum(p, upA, upB, a, b) ==
    LET addendA == DecimalRaised(upA, a)
        addendB == DecimalRaised(upB, b)
    IN IF IsBeyond(addendA) \/ IsBeyond(addendB) THEN Beyond
       ELSE IF CutToTLC /\ SumLeavesTLC(ValueOf(addendA), ValueOf(addendB)) THEN Beyond
       ELSE DecimalHeld(p, ValueOf(addendA) + ValueOf(addendB))

\* @type: (Int, Int, Int, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalDifference(p, upA, upB, a, b) ==
    LET minuend == DecimalRaised(upA, a)
        subtrahend == DecimalRaised(upB, b)
    IN IF IsBeyond(minuend) \/ IsBeyond(subtrahend) THEN Beyond
       ELSE IF CutToTLC /\ DifferenceLeavesTLC(ValueOf(minuend), ValueOf(subtrahend)) THEN Beyond
       ELSE DecimalHeld(p, ValueOf(minuend) - ValueOf(subtrahend))

\* a * b, whose scale is the sum of the two.
\* @type: (Int, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalProduct(p, a, b) ==
    IF CutToTLC /\ ProductLeavesTLC(a, b) THEN Beyond ELSE DecimalHeld(p, a * b)

\* Whether each mode rounds n / d, which lies from the integer n \div d up to
\* the next one, to that next one, d positive. n % d is how far above
\* n \div d it lies, in units of 1 / d.
\* @type: (Int, Int) => Bool;
TiesToEven(n, d) ==
    \/ (n % d) > d - (n % d)
    \/ (n % d) = d - (n % d) /\ (n \div d) % 2 = 1

\* @type: (Int, Int) => Bool;
TiesToAway(n, d) ==
    \/ (n % d) > d - (n % d)
    \/ (n % d) = d - (n % d) /\ n > 0

\* @type: (Int, Int) => Bool;
TowardPositive(n, d) == n % d > 0

\* @type: (Int, Int) => Bool;
TowardNegative(n, d) == FALSE

\* @type: (Int, Int) => Bool;
TowardZero(n, d) == n < 0 /\ n % d > 0

\* n / d as an integer, rounded once by the mode, a variant of
\* sce:std/decimal/rounding.scxml by its name.
\* @type: (Int, Int, Str) => Int;
Rounded(n, d, mode) ==
    LET above ==
            CASE mode = "ties_to_even" -> TiesToEven(n, d)
              [] mode = "ties_to_away" -> TiesToAway(n, d)
              [] mode = "toward_positive" -> TowardPositive(n, d)
              [] mode = "toward_negative" -> TowardNegative(n, d)
              [] mode = "toward_zero" -> TowardZero(n, d)
    IN (n \div d) + (IF above THEN 1 ELSE 0)

\* The exact coefficient n at a scale up more, or down fewer, held to p
\* digits: one of the two is 0, and n is rounded once where down is not.
\* @type: (Int, Int, Int, Int, Str) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalQuantize(p, up, down, n, mode) ==
    IF down = 0 THEN DecimalStore(p, up, n)
    ELSE IF CutToTLC /\ down > TensTLCHolds THEN Beyond
    ELSE DecimalHeld(p, Rounded(n, 10 ^ down, mode))

\* The exact product of a and b at a scale up more, or down fewer, than the
\* sum of theirs, rounded once.
\* @type: (Int, Int, Int, Int, Int, Str) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalRoundingProduct(p, up, down, a, b, mode) ==
    IF CutToTLC /\ ProductLeavesTLC(a, b) THEN Beyond
    ELSE DecimalQuantize(p, up, down, a * b, mode)

\* The quotient of a and b rounded once: the result's scale is the one at
\* which a * 10^upA over b * 10^upB is its coefficient. The divisor is made
\* positive, as a rounding takes it.
\* @type: (Int, Int, Int, Int, Int, Str) => Ok(Int) | Fail(Str) | Beyond(UNIT);
DecimalRoundingQuotient(p, upA, upB, a, b, mode) ==
    LET numerator == DecimalRaised(upA, a)
        denominator == DecimalRaised(upB, b)
    IN IF b = 0 THEN Fail(DivideByZero)
       ELSE IF IsBeyond(numerator) \/ IsBeyond(denominator) THEN Beyond
       ELSE IF b > 0 THEN DecimalHeld(p, Rounded(ValueOf(numerator), ValueOf(denominator), mode))
       ELSE IF CutToTLC /\ TLCMin \in {ValueOf(numerator), ValueOf(denominator)} THEN Beyond
       ELSE DecimalHeld(p, Rounded(-ValueOf(numerator), -ValueOf(denominator), mode))

\* The order of a * 10^up and b: -1, 0 or 1. The product is not formed: a is
\* compared with the floor of b / 10^up, above which b lies where the
\* remainder is not 0. Every b TLC holds lies between -10^10 and 10^10.
\* @type: (Int, Int, Int) => Int;
DecimalRaisedOrder(up, a, b) ==
    LET tens == CutToTLC /\ up > TensTLCHolds
        low == IF tens THEN (IF b < 0 THEN -1 ELSE 0) ELSE b \div (10 ^ up)
        exactly == IF tens THEN b = 0 ELSE b % (10 ^ up) = 0
    IN IF a > low THEN 1
       ELSE IF a < low THEN -1
       ELSE IF exactly THEN 0
       ELSE -1

\* The order of a * 10^upA and b * 10^upB, one of upA and upB 0: that of the
\* two numbers (docs/adr/0162, D3).
\* @type: (Int, Int, Int, Int) => Int;
DecimalOrder(upA, upB, a, b) ==
    IF upB = 0 THEN DecimalRaisedOrder(upA, a, b) ELSE -DecimalRaisedOrder(upB, b, a)

\* The canonical text of the number of the coefficient c at the scale s, as
\* the code points of a text (docs/adr/0162, D9): a minus sign where it is
\* below 0, its whole digits, at least one, and after a point its s fraction
\* digits where s is not 0. The digits are read of a rest that is never
\* positive, so the least integer TLC holds is never negated. A coefficient
\* has at most 38 digits, and 39 are read of one whose every digit is after
\* the point.
\* @type: (Int, Int) => Seq(Int);
CoefficientText(s, c) ==
    LET \* @type: ({rest: Int, text: Seq(Int)}, Int) => {rest: Int, text: Seq(Int)};
        CoefficientDigit(acc, i) ==
            IF acc.rest = 0 /\ i > s + 1 THEN acc
            ELSE LET lastDigit == (10 - (acc.rest % 10)) % 10
                 IN [rest |-> (acc.rest + lastDigit) \div 10,
                     text |-> <<48 + lastDigit>>
                              \o (IF s > 0 /\ i = s + 1 THEN <<46>> ELSE <<>>)
                              \o acc.text]
    IN (IF c < 0 THEN <<45>> ELSE <<>>)
       \o RepeatStrict(CoefficientDigit, 39, [rest |-> IF c > 0 THEN -c ELSE c, text |-> <<>>]).text

=============================================================================
