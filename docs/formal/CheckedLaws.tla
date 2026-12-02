---------------------------- MODULE CheckedLaws ----------------------------
(***************************************************************************)
(* The laws of Checked.tla over small domains (docs/adr/0156, D17): every  *)
(* operation of SCE_FORGE.md sections 3.4.1 and 3.4.2, on int8 and uint8  *)
(* operands at and near their limits and on int32, uint32 and uint64       *)
(* operands near 0, where no bound of TLC's is reached, each held to a     *)
(* value computed another way: the exact result, a modulus formed where it *)
(* can be, a power of two, and the identities of two's complement.         *)
(***************************************************************************)
EXTENDS Checked

VARIABLES w,      \* a width
          a, b,   \* two of its values
          n       \* a count of a shift

vars == <<w, a, b, n>>

Sampled == {"int8", "uint8", "int32", "uint32", "uint64"}

Edges(x) == CASE x = "int8" -> {-128, -127, 126, 127}
              [] x = "uint8" -> {254, 255}
              [] OTHER -> {}

Operands(x) == {v \in (-3..3) \cup Edges(x) : InWidth(x, v)}

Init == /\ w \in Sampled
        /\ a \in Operands(w)
        /\ b \in Operands(w)
        /\ n \in -1..9

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* An exact result held to the width: its value in it, else overflow.
Exactly(e, r) == IF InWidth(w, e) THEN r = Ok(e) ELSE r = Fail(Overflow)

\* e reduced modulo 2^W into a narrow width, from its least value.
Reduced(e) == ((e - ExactLow(w)) % Span(w)) + ExactLow(w)

\* What a wrapping operation of exact result e answers: e reduced where the
\* span is formed, e where it is in the width, else Beyond.
WrapsTo(e, r) ==
    IF Narrow(w) THEN r = Ok(Reduced(e))
    ELSE IF InWidth(w, e) THEN r = Ok(e)
    ELSE r = Beyond

\* What a saturating operation of exact result e answers.
SaturatesTo(e, r) ==
    r = Ok(IF e < ExactLow(w) THEN ExactLow(w)
           ELSE IF Narrow(w) /\ e > ExactHigh(w) THEN ExactHigh(w)
           ELSE e)

\* x >>> k of the sampled widths, from u = x + 2^W where x is negative; an
\* int32's first halving adds 2^31, which is TLCMax + 1.
UnsignedShifted(x, k) ==
    IF x >= 0 \/ k = 0 THEN x \div (2 ^ k)
    ELSE IF k >= Bits(w) THEN 0
    ELSE IF w = "int32"
         THEN IF k = 1 THEN TLCMax + (1 + x \div 2) ELSE (x \div (2 ^ k)) + 2 ^ (32 - k)
    ELSE (x + Span(w)) \div (2 ^ k)

\* Every operation answers as SCE_FORGE.md sections 3.4.1 and 3.4.2 say.
IntegerContract ==
    /\ Exactly(a + b, Add(w, a, b))
    /\ Exactly(a - b, Sub(w, a, b))
    /\ Exactly(a * b, Mul(w, a, b))
    /\ Exactly(-a, Neg(w, a))
    /\ Store(w, a + b) = Held(w, a + b)
    /\ WrapsTo(a + b, WrappingAdd(w, a, b))
    /\ WrapsTo(a - b, WrappingSub(w, a, b))
    /\ WrapsTo(a * b, WrappingMul(w, a, b))
    /\ WrapsTo(-a, WrappingNeg(w, a))
    /\ SaturatesTo(a + b, SaturatingAdd(w, a, b))
    /\ SaturatesTo(a - b, SaturatingSub(w, a, b))
    /\ SaturatesTo(a * b, SaturatingMul(w, a, b))
    /\ SaturatesTo(-a, SaturatingNeg(w, a))
    /\ b = 0 => (Quot(w, a, b) = Fail(DivideByZero) /\ Rem(w, a, b) = Fail(DivideByZero))
    /\ (IsTrueMin(w, a) /\ b = -1) => (Quot(w, a, b) = Fail(Overflow) /\ Rem(w, a, b) = Fail(Overflow))
    /\ Larger(a, b) \in {a, b} /\ Larger(a, b) >= a /\ Larger(a, b) >= b
    /\ Smaller(a, b) \in {a, b} /\ Smaller(a, b) <= a /\ Smaller(a, b) <= b
    /\ n < 0 => /\ Shl(w, a, n) = Fail(OutOfRange)
                /\ Shr(w, a, n) = Fail(OutOfRange)
                /\ Ushr(w, a, n) = Fail(OutOfRange)
    /\ n >= 0 => /\ Shl(w, a, n) = Ok(IF Narrow(w) THEN Reduced(a * 2 ^ n) ELSE a * 2 ^ n)
                 /\ Shr(w, a, n) = Ok(a \div (2 ^ n))
                 /\ Ushr(w, a, n) = Ok(UnsignedShifted(a, n))
    /\ BitAnd(w, a, b) = BitAnd(w, b, a)
    /\ ValueOf(BitAnd(w, a, a)) = a
    /\ ValueOf(BitOr(w, a, b)) + ValueOf(BitAnd(w, a, b)) = a + b
    /\ ValueOf(BitXor(w, a, b)) = ValueOf(BitOr(w, a, b)) - ValueOf(BitAnd(w, a, b))
    /\ BitNot(w, a) = IF Signed(w) THEN Ok(-a - 1)
                      ELSE IF Narrow(w) THEN Ok(ExactHigh(w) - a)
                      ELSE Beyond
    /\ ValueOf(BitAnd("int8", -2, 3)) = 2
    /\ ValueOf(BitOr("int8", -128, 1)) = -127
    /\ ValueOf(BitXor("uint8", 255, 15)) = 240
    /\ Shl("uint8", 1, 8) = Ok(0)
    /\ Shr("int8", -1, 9) = Ok(-1)
    /\ Ushr("int8", -1, 9) = Ok(0)
    /\ Add("uint32", TLCMax, 1) = Beyond
    /\ Mul("int32", 65536, 65536) = Beyond
    /\ Shl("uint32", 1, 31) = Beyond

\* The quotient is truncated toward zero and the remainder has the sign of
\* the dividend, so a = (a / b) * b + a % b (SCE_FORGE.md section 3.4.1,
\* with its four examples).
QuotientTruncates ==
    /\ (b # 0 /\ ~(IsTrueMin(w, a) /\ b = -1)) =>
           LET q == ValueOf(Quot(w, a, b))
               r == ValueOf(Rem(w, a, b))
           IN /\ q * b + r = a
              /\ r = 0 \/ (r < 0) = (a < 0)
              /\ r * r < b * b
    /\ Quot("int8", -7, 2) = Ok(-3)
    /\ Quot("int8", 7, -2) = Ok(-3)
    /\ Rem("int8", -7, 3) = Ok(-1)
    /\ Rem("int8", 7, -3) = Ok(1)

=============================================================================
