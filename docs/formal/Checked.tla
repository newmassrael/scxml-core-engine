------------------------------ MODULE Checked ------------------------------
(***************************************************************************)
(* The integer operations of SCE_FORGE.md sections 3.4.1 and 3.4.2 as      *)
(* every lane computes them (docs/adr/0156, D17), the store of a text and  *)
(* of a byte string, a byte read at an index and an append to a buffer,    *)
(* an element of a list read at an index and an append to a list, each     *)
(* answering Ok with its value, Fail with the failure every lane names     *)
(* (overflow, divide-by-zero, out-of-range, capacity-exceeded,             *)
(* precondition, invalid-regexp, regexp-too-large), or Beyond.             *)
(*                                                                         *)
(* Beyond is no failure: under CutToTLC an operation whose exact result,   *)
(* or an intermediate it would form, leaves TLC's range answers it, and is *)
(* checked before that value is formed. No condition becomes false by it   *)
(* and no error is raised for it: the step that computes it is not taken   *)
(* (AppendixD's CutHere). With CutToTLC false it is never answered.        *)
(*                                                                         *)
(* No operation forms an intermediate larger in magnitude than its         *)
(* operands or its result: a wrapping operation adds or subtracts 2^W only *)
(* on the branch where the exact result leaves the width, a shift doubles  *)
(* or halves one bit at a time, and the bitwise operations take each       *)
(* operand's binary digits by repeated floor halving and recombine them by *)
(* Horner's rule. TLA+'s \div and % round toward minus infinity, and are   *)
(* only used with a positive divisor; the quotient truncated toward zero   *)
(* and the remainder of the dividend's sign are written from them.         *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in what this module formalises, *)
(* and each taken out by a run of CheckedLaws:                             *)
(*   AdditionChecked    an addition past the width fails overflow, else it *)
(*                      wraps                                              *)
(*   TruncatedQuotient  a quotient is truncated toward zero, else rounded  *)
(*                      toward minus infinity                              *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    AdditionChecked,
    \* @type: Bool;
    TruncatedQuotient

\* What a computation answers: its value, its failure, or Beyond, a variant
\* per type of the value.
\* @type: a => Ok(a) | Fail(Str) | Beyond(UNIT);
Ok(v) == Variant("Ok", v)

\* @type: Str => Ok(a) | Fail(Str) | Beyond(UNIT);
Fail(name) == Variant("Fail", name)

\* @type: () => Ok(a) | Fail(Str) | Beyond(UNIT);
Beyond == Variant("Beyond", UNIT)

\* @type: (Ok(a) | Fail(Str) | Beyond(UNIT)) => Bool;
IsOk(r) == VariantTag(r) = "Ok"

\* @type: (Ok(a) | Fail(Str) | Beyond(UNIT)) => Bool;
IsFail(r) == VariantTag(r) = "Fail"

\* @type: (Ok(a) | Fail(Str) | Beyond(UNIT)) => Bool;
IsBeyond(r) == VariantTag(r) = "Beyond"

\* The value of an answer that is Ok.
\* @type: (Ok(a) | Fail(Str) | Beyond(UNIT)) => a;
ValueOf(r) == VariantGetUnsafe("Ok", r)

\* The name of an answer's failure.
\* @type: (Ok(a) | Fail(Str) | Beyond(UNIT)) => Str;
FailureOf(r) == VariantGetUnsafe("Fail", r)

\* The failures, each named as every lane names it.
\* @type: Str;
Overflow == "overflow"
\* @type: Str;
DivideByZero == "divide-by-zero"
\* @type: Str;
OutOfRange == "out-of-range"
\* @type: Str;
CapacityExceeded == "capacity-exceeded"
\* @type: Str;
Precondition == "precondition"
\* A text made a regular expression that is none, or one past the build's
\* states (docs/adr/0149, D3): what the model of regexp(t) answers there.
\* @type: Str;
InvalidRegexp == "invalid-regexp"
\* @type: Str;
RegexpTooLarge == "regexp-too-large"

\* A pass of a loop past the most its max-iter allows: what a <sce:while>
\* that states max-iter declares of a pass beyond it, the bound loop-passes
\* names (docs/adr/0169, D2), and which the model of an algorithm's body
\* answers there.
\* @type: Str;
LoopPasses == "loop-passes"

\* Whether a + b, of two integers TLC holds, leaves TLC's range: decided
\* without forming the sum.
\* @type: (Int, Int) => Bool;
SumLeavesTLC(a, b) == (b > 0 /\ a > TLCMax - b) \/ (b < 0 /\ a < TLCMin - b)

\* Whether a - b leaves TLC's range, without forming the difference.
\* @type: (Int, Int) => Bool;
DifferenceLeavesTLC(a, b) == (b < 0 /\ a > TLCMax + b) \/ (b > 0 /\ a < TLCMin + b)

\* The magnitude of a nonzero integer TLC holds other than TLCMin.
\* @type: Int => Int;
Magnitude(a) == IF a < 0 THEN -a ELSE a

\* Whether a * b leaves TLC's range, without forming the product: a positive
\* product past TLCMax, or a negative one past -(TLCMax + 1). Nor is the
\* bound of a negative one formed, the floor of (TLCMax + 1) by one
\* magnitude, which of a magnitude 1 is TLCMax + 1: the 1 it may add is taken
\* from the other magnitude instead.
\* @type: (Int, Int) => Bool;
ProductLeavesTLC(a, b) ==
    IF a = 0 \/ b = 0 THEN FALSE
    ELSE IF a = TLCMin THEN b # 1
    ELSE IF b = TLCMin THEN a # 1
    ELSE LET magnitudeA == Magnitude(a)
             magnitudeB == Magnitude(b)
         IN IF (a > 0) = (b > 0)
            THEN magnitudeA > TLCMax \div magnitudeB
            ELSE magnitudeA - (IF TLCMax % magnitudeB = magnitudeB - 1 THEN 1 ELSE 0) > TLCMax \div magnitudeB

\* The exact result e, which the caller formed within the checker's range,
\* held to the width: Ok where it is in the width, else the failure.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Held(w, e) == IF InWidth(w, e) THEN Ok(e) ELSE Fail(Overflow)

\* e, a value at most one span outside the width, or any value where the
\* span can be formed, reduced modulo 2^W into the width.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Wrapped(w, e) ==
    IF InWidth(w, e) THEN Ok(e)
    ELSE IF CutToTLC /\ ~Narrow(w) THEN Beyond
    ELSE LET reduced == e % Span(w)
         IN Ok(IF reduced > ExactHigh(w) THEN reduced - Span(w) ELSE reduced)

\* e held to the width's limits.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Saturated(w, e) ==
    Ok(IF e < Low(w) THEN Low(w) ELSE IF e > High(w) THEN High(w) ELSE e)

\* An integer stored where the width w is declared (SCE_FORGE.md section
\* 3.4.1): it must fit.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Store(w, v) == Held(w, v)

\* A text stored where string[n] is declared (docs/SCE_ACCEPTED_SUBSET.md
\* section 2.15, "String variables"): it must fit the bound, which counts its
\* UTF-8 bytes, else the store fails capacity-exceeded.
\* @type: (Int, Seq(Int)) => Ok(Seq(Int)) | Fail(Str) | Beyond(UNIT);
StoreText(n, t) == IF TextSize(t) <= n THEN Ok(t) ELSE Fail(CapacityExceeded)

\* A byte string stored where bytes[n] is declared (docs/SCE_ACCEPTED_SUBSET.md
\* section 2.15, "A byte string"): it must fit the bound, else the store fails
\* capacity-exceeded.
\* @type: (Int, Seq(Int)) => Ok(Seq(Int)) | Fail(Str) | Beyond(UNIT);
StoreBytes(n, b) == IF Len(b) <= n THEN Ok(b) ELSE Fail(CapacityExceeded)

\* A list sent into a field whose type states that it holds at least n
\* elements (docs/adr/0086, section 15.6), which the type of the place it is
\* read from does not prove: it must hold them, else the send fails
\* precondition.
\* @type: (Int, Seq(a)) => Ok(Seq(a)) | Fail(Str) | Beyond(UNIT);
HoldsAtLeast(n, xs) == IF n <= Len(xs) THEN Ok(xs) ELSE Fail(Precondition)

\* The byte of the byte string b at the index i, counted from 0, as every lane
\* reads b[i]: out-of-range at an index outside it.
\* @type: (Seq(Int), Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
ByteAt(b, i) == IF 0 <= i /\ i < Len(b) THEN Ok(b[i + 1]) ELSE Fail(OutOfRange)

\* The bytes t appended to the buffer b, which holds at most n
\* (SCE_FORGE.md section 4.12): capacity-exceeded where they would pass it.
\* @type: (Int, Seq(Int), Seq(Int)) => Ok(Seq(Int)) | Fail(Str) | Beyond(UNIT);
Appended(n, b, t) == IF Len(b) + Len(t) <= n THEN Ok(b \o t) ELSE Fail(CapacityExceeded)

\* The element of the list xs at the index i, counted from 0, as every lane
\* reads xs[i]: out-of-range at an index outside it.
\* @type: (Seq(a), Int) => Ok(a) | Fail(Str) | Beyond(UNIT);
ElementAt(xs, i) == IF 0 <= i /\ i < Len(xs) THEN Ok(xs[i + 1]) ELSE Fail(OutOfRange)

\* The value v appended to the list xs, which holds at most n elements
\* (docs/SCE_ACCEPTED_SUBSET.md section 2.15): capacity-exceeded where the
\* list is full.
\* @type: (Int, Seq(a), a) => Ok(Seq(a)) | Fail(Str) | Beyond(UNIT);
ListAppended(n, xs, v) == IF Len(xs) < n THEN Ok(Append(xs, v)) ELSE Fail(CapacityExceeded)

\* a + b. Without AdditionChecked the addition wraps, as a lane that did not
\* check it would.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Add(w, a, b) ==
    IF CutToTLC /\ SumLeavesTLC(a, b) THEN Beyond
    ELSE IF AdditionChecked THEN Held(w, a + b) ELSE Wrapped(w, a + b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Sub(w, a, b) ==
    IF CutToTLC /\ DifferenceLeavesTLC(a, b) THEN Beyond ELSE Held(w, a - b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Mul(w, a, b) ==
    IF CutToTLC /\ ProductLeavesTLC(a, b) THEN Beyond ELSE Held(w, a * b)

\* Unary minus.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Neg(w, a) == IF CutToTLC /\ a = TLCMin THEN Beyond ELSE Held(w, -a)

\* The quotient of a by a nonzero b truncated toward zero. It never forms -a,
\* and under CutToTLC never -b of a divisor TLCMin; the one quotient past
\* TLC's range, TLCMin by -1, its caller answers first.
\* @type: (Int, Int) => Int;
TruncatedDiv(a, b) ==
    LET \* the quotient by a positive divisor d, truncated
        \* @type: (Int, Int) => Int;
        ByPositive(x, d) == (x \div d) + (IF x < 0 /\ x % d # 0 THEN 1 ELSE 0)
    IN IF b > 0 THEN ByPositive(a, b)
       ELSE IF CutToTLC /\ b = TLCMin THEN (IF a = TLCMin THEN 1 ELSE 0)
       ELSE -ByPositive(a, -b)

\* The quotient of a by a nonzero b rounded toward minus infinity: what
\* TruncatedQuotient taken out computes.
\* @type: (Int, Int) => Int;
FlooredDiv(a, b) == IF b > 0 THEN a \div b ELSE (-a) \div (-b)

\* The remainder of a by a nonzero b with the sign of a.
\* @type: (Int, Int) => Int;
TruncatedRem(a, b) ==
    IF CutToTLC /\ b = TLCMin THEN (IF a = TLCMin THEN 0 ELSE a)
    ELSE LET divisor == IF b < 0 THEN -b ELSE b
             remainder == a % divisor
         IN IF a >= 0 \/ remainder = 0 THEN remainder ELSE remainder - divisor

\* a / b in integer context (SCE_FORGE.md section 3.4.1).
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Quot(w, a, b) ==
    IF b = 0 THEN Fail(DivideByZero)
    ELSE IF CutToTLC /\ a = TLCMin /\ b = -1 THEN Beyond
    ELSE IF IsTrueMin(w, a) /\ b = -1 THEN Fail(Overflow)
    ELSE Ok(IF TruncatedQuotient THEN TruncatedDiv(a, b) ELSE FlooredDiv(a, b))

\* a % b in integer context: MIN % -1 fails overflow, as its quotient does.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Rem(w, a, b) ==
    IF b = 0 THEN Fail(DivideByZero)
    ELSE IF IsTrueMin(w, a) /\ b = -1 THEN Fail(Overflow)
    ELSE Ok(TruncatedRem(a, b))

\* The four wrapping operations (SCE_FORGE.md section 3.4.2): the exact
\* result reduced modulo 2^W into the width.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
WrappingAdd(w, a, b) == IF CutToTLC /\ SumLeavesTLC(a, b) THEN Beyond ELSE Wrapped(w, a + b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
WrappingSub(w, a, b) ==
    IF CutToTLC /\ DifferenceLeavesTLC(a, b) THEN Beyond ELSE Wrapped(w, a - b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
WrappingMul(w, a, b) == IF CutToTLC /\ ProductLeavesTLC(a, b) THEN Beyond ELSE Wrapped(w, a * b)

\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
WrappingNeg(w, a) == IF CutToTLC /\ a = TLCMin THEN Beyond ELSE Wrapped(w, -a)

\* The four saturating operations: the exact result held to the width.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
SaturatingAdd(w, a, b) ==
    IF CutToTLC /\ SumLeavesTLC(a, b) THEN Beyond ELSE Saturated(w, a + b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
SaturatingSub(w, a, b) ==
    IF CutToTLC /\ DifferenceLeavesTLC(a, b) THEN Beyond ELSE Saturated(w, a - b)

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
SaturatingMul(w, a, b) ==
    IF CutToTLC /\ ProductLeavesTLC(a, b) THEN Beyond ELSE Saturated(w, a * b)

\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
SaturatingNeg(w, a) == IF CutToTLC /\ a = TLCMin THEN Beyond ELSE Saturated(w, -a)

\* max and min of two values of one width: one of the operands, never a
\* failure.
\* @type: (Int, Int) => Int;
Larger(a, b) == IF a >= b THEN a ELSE b

\* @type: (Int, Int) => Int;
Smaller(a, b) == IF a <= b THEN a ELSE b

\* 2r reduced to the width, r a value of it, formed one bit at a time and
\* never past the width's range or TLC's: a narrow width's span is formed; an
\* int32's wrap is (r - 2^31) + (r - 2^31) or (r + 2^31) + (r + 2^31), each
\* term within TLC's range; a value of a wide width TLC holds doubles
\* within TLC's range or answers Beyond.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Doubled(w, r) ==
    IF w = "int32"
    THEN Ok(IF r > 1073741823 THEN (r + TLCMin) + (r + TLCMin)
            ELSE IF r < -1073741824 THEN (r - TLCMin) + (r - TLCMin)
            ELSE r + r)
    ELSE IF CutToTLC /\ ~Narrow(w)
    THEN IF r > 1073741823 \/ r < -1073741824 THEN Beyond ELSE Ok(r + r)
    ELSE Wrapped(w, r + r)

\* x << n: x * 2^n reduced to the width; a count at or past the width gives 0
\* and a count below 0 fails out-of-range (SCE_FORGE.md section 3.4.1, "The
\* width of a shift").
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Shl(w, x, n) ==
    IF n < 0 THEN Fail(OutOfRange)
    ELSE LET \* @type: (Ok(Int) | Fail(Str) | Beyond(UNIT), Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
             DoubleOnce(r, i) == IF i > n \/ ~IsOk(r) THEN r ELSE Doubled(w, ValueOf(r))
         IN RepeatStrict(DoubleOnce, 64, Ok(x))

\* x halved n times, each the floor: the floor of x / 2^n.
\* @type: (Int, Int) => Int;
Halved(x, n) ==
    LET \* @type: (Int, Int) => Int;
        HalveOnce(r, i) == IF i > n THEN r ELSE r \div 2
    IN RepeatStrict(HalveOnce, 64, x)

\* x >> n: the floor of x / 2^n.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Shr(w, x, n) == IF n < 0 THEN Fail(OutOfRange) ELSE Ok(Halved(x, n))

\* 2^(W - 1), half the span of a signed width: formed where it can be.
\* @type: Str => Int;
HalfSpan(w) == ExactHigh(w) + 1

\* x >>> n: the floor of u / 2^n for u the W-bit unsigned pattern of x. Of a
\* negative x, u is x + 2^W, and its first halving is the floor of x / 2 plus
\* 2^(W - 1), which an int32 forms as the floor less TLCMin.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
Ushr(w, x, n) ==
    IF n < 0 THEN Fail(OutOfRange)
    ELSE IF x >= 0 \/ n = 0 THEN Ok(Halved(x, n))
    ELSE IF n >= Bits(w) THEN Ok(0)
    ELSE IF w = "int32" THEN Ok(Halved((x \div 2) - TLCMin, n - 1))
    ELSE IF CutToTLC /\ ~Narrow(w) THEN Beyond
    ELSE Ok(Halved((x \div 2) + HalfSpan(w), n - 1))

\* The binary digits of an integer in two's complement, least first: 64 digits
\* by repeated floor halving, and the sign (0 or 1) the halving ends at, so
\* every integer of a width of at most 64 bits is the digits with the sign
\* repeated above them.
\* @type: Int => {digits: Seq(Int), sign: Int};
Digits(x) ==
    LET \* @type: ({rest: Int, digits: Seq(Int)}, Int) => {rest: Int, digits: Seq(Int)};
        TakeDigit(acc, i) == [rest |-> acc.rest \div 2, digits |-> Append(acc.digits, acc.rest % 2)]
        halved == RepeatStrict(TakeDigit, 64, [rest |-> x, digits |-> <<>>])
    IN [digits |-> halved.digits, sign |-> IF halved.rest < 0 THEN 1 ELSE 0]

\* The integer whose two's complement digits, least first, are ds with the
\* sign s above them, by Horner's rule from the top digit down: each partial
\* value lies between 0 and the result, or between the result and -1.
\* @type: (Seq(Int), Int) => Int;
FromDigits(ds, s) ==
    LET \* @type: (Int, Int) => Int;
        HornerStep(r, i) == 2 * r + ds[65 - i]
    IN RepeatStrict(HornerStep, 64, IF s = 1 THEN -1 ELSE 0)

\* A bitwise operation, by its truth table Op on two digits.
\* @type: (Int, Int, (Int, Int) => Int) => Int;
Bitwise(a, b, Op(_, _)) ==
    LET da == Digits(a)
        db == Digits(b)
        \* @type: (Seq(Int), Int) => Seq(Int);
        CombineDigit(acc, i) == Append(acc, Op(da.digits[i], db.digits[i]))
    IN FromDigits(RepeatStrict(CombineDigit, 64, <<>>), Op(da.sign, db.sign))

\* @type: (Int, Int) => Int;
AndDigit(p, q) == p * q

\* @type: (Int, Int) => Int;
OrDigit(p, q) == p + q - p * q

\* @type: (Int, Int) => Int;
XorDigit(p, q) == (p + q) % 2

\* a & b, a | b and a ^ b of two values of one width: within it, so total.
\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
BitAnd(w, a, b) == Ok(Bitwise(a, b, AndDigit))

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
BitOr(w, a, b) == Ok(Bitwise(a, b, OrDigit))

\* @type: (Str, Int, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
BitXor(w, a, b) == Ok(Bitwise(a, b, XorDigit))

\* ~a: -(a + 1) of a signed width, and 2^W - 1 - a of an unsigned one, which
\* a wide width's value TLC holds passes TLC's range.
\* @type: (Str, Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);
BitNot(w, a) ==
    IF Signed(w) THEN Ok(-(a + 1))
    ELSE IF CutToTLC /\ ~Narrow(w) THEN Beyond
    ELSE Ok(ExactHigh(w) - a)

=============================================================================
