-------------------------- MODULE ViewDecimalLaws --------------------------
(***************************************************************************)
(* The laws of a decimal in the plan of a view, as View.tla computes one   *)
(* (docs/adr/0162, D11 and D13), over small domains: a decimal is the      *)
(* number of its coefficient at its scale, so each operation is held to    *)
(* that number, written as an integer of ten-thousandths, and to the scale *)
(* of its result. What a coefficient's digits hold and where TLC's         *)
(* integers end are the laws of DecimalLaws.                               *)
(***************************************************************************)
EXTENDS View

VARIABLES s, t,  \* the scales of two decimals
          a, b,  \* their coefficients
          m      \* the number of a rounding's mode

vars == <<s, t, a, b, m>>

Coefficients == (-3..3) \cup {-25, -15, 15, 25, 50, 99}

Init == /\ s \in 0..2
        /\ t \in 0..2
        /\ a \in Coefficients
        /\ b \in Coefficients
        /\ m \in 0..4

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* What a run replaces an operator of View.tla by, one a run: VwRaise by one that
\* raises nothing, VwToDecimal by one that keeps the coefficient at another
\* scale, and VwMode by one that rounds every tie to the even digit.
NoRaise(from, to) == 0

KeptCoefficient(digits, scale, x) ==
    CASE x[1] = 0 -> x
      [] x[1] = 2 -> VwDecimal(scale, x[2])
      [] x[1] = 5 -> VwDecimal(scale, x[2][2])

EvenMode(x) == "ties_to_even"

x1 == VwDecimal(s, a)
x2 == VwDecimal(t, b)

\* The number of the coefficient c at the scale scale, in ten-thousandths.
Number(scale, c) == c * 10 ^ (4 - scale)

Sign(n) == IF n < 0 THEN -1 ELSE IF n > 0 THEN 1 ELSE 0

Greater(i, j) == IF i < j THEN j ELSE i

\* Whether found is the decimal of the scale scale whose number is n.
Is(found, scale, n) ==
    /\ found[1] = 5
    /\ found[2][1] = scale
    /\ Number(scale, found[2][2]) = n

\* Two decimals are in the order of their numbers, an absent value is before
\* every one, and the values a bound is drawn with stand on each side of it.
OrderContract ==
    /\ VwCmp(x1, x2) = Sign(Number(s, a) - Number(t, b))
    /\ VwCmp(VwAbsent, x1) = -1
    /\ VwHolds(VwEq(x1, x2)) = (Number(s, a) = Number(t, b))
    /\ VwCmp(VwBefore(x1), x1) = -1
    /\ VwCmp(VwPast(x1), x1) = 1
    /\ \E asked \in VwAsked({x1, x2}, VwDecimal(s, 0)) :
           VwCmp(asked, x1) = 1 /\ VwCmp(asked, x2) = 1

\* An exact operation, a sum of a group and a conversion answer the number, at
\* the scale of the result; the sum of no value is zero.
ExactContract ==
    LET Of(row) == row.price
        rows == <<[price |-> x1], [price |-> VwAbsent], [price |-> VwDecimal(s, b)]>>
    IN /\ Is(VwAdd(x1, x2), Greater(s, t), Number(s, a) + Number(t, b))
       /\ Is(VwSub(x1, x2), Greater(s, t), Number(s, a) - Number(t, b))
       /\ VwMul(x1, x2) = VwDecimal(s + t, a * b)
       /\ VwNeg(x1) = VwDecimal(s, -a)
       /\ VwDecimalSum(s, rows, Of) = VwDecimal(s, a + b)
       /\ VwDecimalSum(s, <<[price |-> VwAbsent]>>, Of) = VwDecimal(s, 0)
       /\ Is(VwToDecimal(9, 2, x1), 2, Number(s, a))
       /\ Is(VwToDecimal(9, s, VwInt(a)), s, Number(0, a))
       /\ VwToDecimal(9, s, VwAbsent) = VwAbsent
       /\ VwToInteger(VwDecimal(0, a)) = VwInt(a)
       /\ VwToInteger(VwAbsent) = VwAbsent

\* A rounding answers n / d, d positive, rounded once by the mode of the number
\* m in the order sce:std/decimal/rounding.scxml declares them.
Rounds(found, scale, n, d) ==
    found = VwDecimal(scale, Rounded(n, d, <<"ties_to_even", "ties_to_away", "toward_positive",
                                             "toward_negative", "toward_zero">>[m + 1]))

RoundingContract ==
    /\ Rounds(VwQuantize(9, t, VwInt(m), x1), t, a * 10 ^ t, 10 ^ s)
    /\ Rounds(VwRoundingMul(9, 1, VwInt(m), x1, x2), 1, a * b * 10, 10 ^ (s + t))
    /\ b # 0 =>
           Rounds(VwRoundingDiv(9, 1, VwInt(m), x1, x2), 1,
                  Sign(b) * a * 10 ^ (1 + t), Sign(b) * b * 10 ^ s)

=============================================================================
