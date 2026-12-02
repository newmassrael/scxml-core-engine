------------------------------- MODULE Values -------------------------------
(***************************************************************************)
(* The values a model of a document holds (docs/adr/0156, D17), one form  *)
(* per kind, each with its predicate and its type in Apalache's type       *)
(* system, read by TLC and by Apalache alike: an integer of a width, a     *)
(* text, a byte string, a bounded sequence, and an optional value.         *)
(*                                                                         *)
(* An integer of any width is the mathematical integer, never a wrapped    *)
(* one: a lane computes the exact result and refuses what leaves the width *)
(* (SCE_FORGE.md section 3.4.1). TLC holds an integer in 32 bits, so under *)
(* CutToTLC a width's limits are those of the width within TLC's range,    *)
(* and a limit past that range is never formed; Apalache reads the same    *)
(* text with CutToTLC false and holds every width whole.                   *)
(*                                                                         *)
(* A text is the sequence of its Unicode scalar values, as integers: its   *)
(* bound counts its UTF-8 bytes on every lane (docs/SCE_ACCEPTED_SUBSET.md *)
(* section 2.15, "String variables"), and neither checker can measure a    *)
(* TLA+ string. A byte string is a sequence of integers of 0..255.         *)
(*                                                                         *)
(* The part, a constant that is TRUE in what this module formalises, and   *)
(* that a run of ValuesLaws takes out:                                     *)
(*   BoundInBytes   a text's bound counts its UTF-8 bytes, else its code   *)
(*                  points                                                 *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets, Apalache, Variants

CONSTANTS
    \* @type: Bool;
    CutToTLC,
    \* @type: Bool;
    BoundInBytes

\* The integers TLC holds, a signed 32-bit integer's range. The least is no
\* literal TLC can read, so it is formed from one it can.
\* @type: Int;
TLCMin == -2147483647 - 1
\* @type: Int;
TLCMax == 2147483647

\* The widths of the integer types (SCE_FORGE.md section 3.4).
\* @type: Set(Str);
Widths == {"int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64"}

\* @type: Str => Bool;
Signed(w) == w \in {"int8", "int16", "int32", "int64"}

\* A width whose every value TLC holds, and whose span 2^W it can form.
\* @type: Str => Bool;
Narrow(w) == w \in {"int8", "int16", "uint8", "uint16"}

\* A width whose limits lie past TLC's range: its values TLC holds are only
\* those of TLC's range.
\* @type: Str => Bool;
Wide(w) == w \in {"uint32", "int64", "uint64"}

\* The number of bits of the width.
\* @type: Str => Int;
Bits(w) ==
    CASE w \in {"int8", "uint8"} -> 8
      [] w \in {"int16", "uint16"} -> 16
      [] w \in {"int32", "uint32"} -> 32
      [] OTHER -> 64

\* 2^16, the factor every limit and span past TLC's range is written with.
\* Such a value is a product of numerals TLC reads, never a numeral: TLC
\* refuses a numeral past its range when it reads the module, whether or
\* not it is evaluated, and forms a product only where it is evaluated,
\* which under CutToTLC no such limit or span is. Apalache reads the same
\* product as the number it is.
\* @type: Int;
TwoTo16 == 65536

\* The least and the greatest value of the width, exactly. A limit past
\* TLC's range is read only where CutToTLC is false.
\* @type: Str => Int;
ExactLow(w) ==
    CASE w = "int8" -> -128
      [] w = "int16" -> -32768
      [] w = "int32" -> TLCMin
      [] w = "int64" -> -(32768 * TwoTo16 * TwoTo16 * TwoTo16)
      [] OTHER -> 0

\* @type: Str => Int;
ExactHigh(w) ==
    CASE w = "int8" -> 127
      [] w = "int16" -> 32767
      [] w = "int32" -> TLCMax
      [] w = "int64" -> 32768 * TwoTo16 * TwoTo16 * TwoTo16 - 1
      [] w = "uint8" -> 255
      [] w = "uint16" -> 65535
      [] w = "uint32" -> TwoTo16 * TwoTo16 - 1
      [] OTHER -> TwoTo16 * TwoTo16 * TwoTo16 * TwoTo16 - 1

\* The limits of the width as the checker at hand holds it: under CutToTLC,
\* the width's range within TLC's, so a limit past TLC's range is not formed.
\* @type: Str => Int;
Low(w) == IF CutToTLC /\ w = "int64" THEN TLCMin ELSE ExactLow(w)

\* @type: Str => Int;
High(w) == IF CutToTLC /\ Wide(w) THEN TLCMax ELSE ExactHigh(w)

\* 2^W, the modulus of the width's wrapping operations: read where it can be
\* formed, a narrow width's, or where CutToTLC is false.
\* @type: Str => Int;
Span(w) ==
    CASE w \in {"int8", "uint8"} -> 256
      [] w \in {"int16", "uint16"} -> 65536
      [] w \in {"int32", "uint32"} -> TwoTo16 * TwoTo16
      [] OTHER -> TwoTo16 * TwoTo16 * TwoTo16 * TwoTo16

\* The predicate of an integer of width w. A value TLC holds is in the width
\* exactly when it is within the clipped limits, since both lie in TLC's range.
\* @type: (Str, Int) => Bool;
InWidth(w, v) == Low(w) <= v /\ v <= High(w)

\* Whether v is the least value of a signed width, which no value of TLC's
\* range is for int64.
\* @type: (Str, Int) => Bool;
IsTrueMin(w, v) ==
    /\ Signed(w)
    /\ IF CutToTLC /\ w = "int64" THEN FALSE ELSE v = ExactLow(w)

\* A Unicode scalar value: a code point that is no surrogate.
\* @type: Int => Bool;
IsScalar(c) == 0 <= c /\ c <= 1114111 /\ ~(55296 <= c /\ c <= 57343)

\* The bytes of a scalar value in UTF-8 (RFC 3629, section 3).
\* @type: Int => Int;
Utf8Width(c) ==
    CASE c < 128 -> 1
      [] c < 2048 -> 2
      [] c < 65536 -> 3
      [] OTHER -> 4

\* The length of a text in UTF-8 bytes.
\* @type: Seq(Int) => Int;
Utf8Length(t) ==
    LET \* @type: (Int, Int) => Int;
        AddUtf8Width(n, c) == n + Utf8Width(c)
    IN ApaFoldSeqLeft(AddUtf8Width, 0, t)

\* What a text's bound is counted in.
\* @type: Seq(Int) => Int;
TextSize(t) == IF BoundInBytes THEN Utf8Length(t) ELSE Len(t)

\* The predicate of a text string[n]: each element a scalar value, and its
\* size at most n. A payload text that is no valid Unicode is refused at the
\* codec, so this is an obligation of the model, not an assumption of it.
\* @type: (Seq(Int), Int) => Bool;
IsText(t, n) == (\A i \in DOMAIN t : IsScalar(t[i])) /\ TextSize(t) <= n

\* The predicate of a byte string bytes[n].
\* @type: (Seq(Int), Int) => Bool;
IsBytes(b, n) == (\A i \in DOMAIN b : 0 <= b[i] /\ b[i] <= 255) /\ Len(b) <= n

\* The predicate of a list list<T>[n], with P the predicate of T.
\* @type: (Seq(a), Int, a => Bool) => Bool;
IsList(xs, n, P(_)) == Len(xs) <= n /\ \A i \in DOMAIN xs : P(xs[i])

\* An optional value (ADR 0055): the sum none | some(T) that ADR 0151 D2
\* orders, named apart from Appendix D's None.
\* @type: () => Absent(UNIT) | Present(a);
Absent == Variant("Absent", UNIT)

\* @type: a => Absent(UNIT) | Present(a);
Present(v) == Variant("Present", v)

\* @type: (Absent(UNIT) | Present(a)) => Bool;
IsPresent(o) == VariantTag(o) = "Present"

\* The predicate of an optional T, with P the predicate of T.
\* @type: (Absent(UNIT) | Present(a), a => Bool) => Bool;
IsOptional(o, P(_)) == IsPresent(o) => P(VariantGetUnsafe("Present", o))

\* The elements of a sequence, as a set.
\* @type: Seq(a) => Set(a);
Range(sq) == {sq[i] : i \in DOMAIN sq}

=============================================================================
