------------------------------- MODULE Values -------------------------------
(***************************************************************************)
(* The values a model of a document holds (docs/adr/0156, D17), one form  *)
(* per kind, each with its predicate and its type in Apalache's type       *)
(* system, read by TLC and by Apalache alike: an integer of a width, a     *)
(* text, a byte string, a bounded sequence, an optional value, and a JSON  *)
(* object of no schema; which texts are a time, as every lane reads a      *)
(* delay; what an expression computes of texts: the text of an integer,    *)
(* the order of two texts, and whether a text is in the language of a      *)
(* regular expression; and what it reads of a JSON object.                 *)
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
EXTENDS Integers, Sequences, FiniteSets, Iteration, Variants

CONSTANTS
    \* @type: Bool;
    CutToTLC,
    \* @type: Bool;
    BoundInBytes

\* The folds of the semantics and of every model written over it:
\* Iteration's FoldUpTo and FoldSeqLeft, whose step is given the value of the
\* fold before it, read once. TLC binds what an operator is given without
\* evaluating it, and keeps the value once it is evaluated only where the
\* evaluation has a next state; it evaluates the operand of a prime with
\* none, so there a step that read its accumulator k times would evaluate
\* the fold before it k times, and a fold of n passes would cost k^n
\* (docs/adr/0115, D15, "Labelled by the alias"). Here the accumulator is a
\* record of one field, which the step replaces by EXCEPT: the record is
\* read once, and the field's value is @, which TLC binds to the value
\* itself, so the step given @ reads the value as often as it likes. Apalache
\* reads the same text as the fold it is, and tlapm the fold Iteration defines
\* for it. A fold of the semantics is one of these, never FoldUpTo or
\* FoldSeqLeft given a step that reads its accumulator more than once
\* (document_model's every_fold_step_reads_its_accumulator_once).
\* The step is an operator of its own, defined by LET with its type, and no
\* LAMBDA: Apalache's type checker types a definition by itself, and in the
\* step nothing but its annotation says whether what EXCEPT replaces a field
\* of is a record or a function, which the type checker refuses to choose
\* ("Annotation required", a status of 120 for every run that reads it).
\* @type: ((a, Int) => a, Int, a) => a;
RepeatStrict(StrictStep(_, _), n, start) ==
    LET \* @type: ({value: a}, Int) => {value: a};
        StrictPassed(strictHeld, strictPass) ==
            [strictHeld EXCEPT !.value = StrictStep(@, strictPass)]
    IN FoldUpTo(StrictPassed, n, [value |-> start]).value

\* @type: ((a, b) => a, a, Seq(b)) => a;
FoldSeqLeftStrict(StrictStep(_, _), start, items) ==
    LET \* @type: ({value: a}, b) => {value: a};
        StrictFed(strictHeld, strictItem) ==
            [strictHeld EXCEPT !.value = StrictStep(@, strictItem)]
    IN FoldSeqLeft(StrictFed, [value |-> start], items).value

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
    IN FoldSeqLeftStrict(AddUtf8Width, 0, t)

\* What a text's bound is counted in.
\* @type: Seq(Int) => Int;
TextSize(t) == IF BoundInBytes THEN Utf8Length(t) ELSE Len(t)

\* The predicate of a text string[n]: each element a scalar value, and its
\* size at most n. A payload text that is no valid Unicode is refused at the
\* codec, so this is an obligation of the model, not an assumption of it.
\* @type: (Seq(Int), Int) => Bool;
IsText(t, n) == (\A i \in DOMAIN t : IsScalar(t[i])) /\ TextSize(t) <= n

\* The order of the texts a and b (docs/adr/0151, D2): -1 where a is before
\* b, 0 where they are one text, and 1 where a is after b. The first code
\* point that differs decides, and a text is before every text it begins.
\* The order of code points is the order of their UTF-8 (RFC 3629, section
\* 1), so it is the order of a text's bytes every lane compares by
\* (Compare.tla's CmpText).
\* @type: (Seq(Int), Seq(Int)) => Int;
TextOrder(a, b) ==
    LET \* @type: ({at: Int, order: Int}, Int) => {at: Int, order: Int};
        TextOrderRead(read, c) ==
            IF read.order # 0 THEN read
            ELSE IF read.at > Len(b) THEN [at |-> read.at, order |-> 1]
            ELSE [at |-> read.at + 1,
                  order |-> IF c < b[read.at] THEN -1 ELSE IF c > b[read.at] THEN 1 ELSE 0]
        textOrderRead == FoldSeqLeftStrict(TextOrderRead, [at |-> 1, order |-> 0], a)
    IN IF textOrderRead.order # 0 THEN textOrderRead.order
       ELSE IF Len(a) < Len(b) THEN -1
       ELSE 0

\* Whether the text t is in the language of the regular expression a
\* document writes (docs/adr/0149, D1), by the simulation of the Thompson
\* automaton over code points the build compiles it into (docs/adr/0149, D2
\* and D3; Thompson 1968), the automaton every lane's walk accepts as. Its
\* states are numbered from 1: reads[s] holds the ranges of the code points
\* state s reads, none for a state that reads nothing; next[s] is the state
\* it goes on to; closure[s] holds the states s reaches reading nothing, s
\* among them; start is the state it starts in and accept its accepting
\* state. With search FALSE the whole text is in the language (matches);
\* with search TRUE some part of it is, any text before and after it
\* (search).
\* @type: (Seq(Set(<<Int, Int>>)), Seq(Int), Seq(Set(Int)), Int, Int, Bool, Seq(Int)) => Bool;
RegexpTest(reads, next, closure, start, accept, search, t) ==
    LET \* @type: (Set(Int), Int) => Set(Int);
        RegexpStepped(states, c) ==
            UNION {IF \E range \in reads[s] : range[1] <= c /\ c <= range[2]
                   THEN closure[next[s]]
                   ELSE {} : s \in states}
        \* @type: ({states: Set(Int), found: Bool}, Int) => {states: Set(Int), found: Bool};
        RegexpFed(walk, c) ==
            LET after == RegexpStepped(walk.states, c)
                         \cup (IF search THEN closure[start] ELSE {})
            IN [states |-> after, found |-> walk.found \/ accept \in after]
        regexpWalked ==
            FoldSeqLeftStrict(RegexpFed,
                              [states |-> closure[start], found |-> accept \in closure[start]],
                              t)
    IN IF search THEN regexpWalked.found ELSE accept \in regexpWalked.states

\* A time, as every lane reads a <send>'s delay (ARCHITECTURE.md, "Durations
\* (Single Source of Truth)"; tests/durations/css2_time.json holds the cases
\* every reader is held to, and DurationLaws holds this one to them): ASCII
\* whitespace aside, a number of digits with an optional fraction of at
\* least one digit, or a point and digits, with no sign and no exponent,
\* then the unit ms or s in either case; its microseconds, rounded up to the
\* next one where a fraction digit past the microsecond is not zero, at most
\* 2^63 - 1. A text is read a code point at a time, so no count of
\* microseconds past TLC's integers is formed: each count is held as how
\* many significant digits it has and how they compare with those of the
\* largest delay.
(*
  @typeAlias: timeReading = {at: Str, unit: Int, mLen: Int, mOrder: Int, mUp: Bool,
                             sLen: Int, sOrder: Int, sUp: Bool, frac: Int};
  @typeAlias: microsReading = {at: Str, unit: Int, whole: Int, frac: Int, digits: Int,
                               up: Bool};
*)
ValuesTypes == TRUE

\* The whitespace a time may have around it: U+0020, U+0009, U+000A, U+000C
\* and U+000D.
\* @type: Int => Bool;
IsTimeSpace(c) == c \in {32, 9, 10, 12, 13}

\* @type: Int => Bool;
IsDigit(c) == 48 <= c /\ c <= 57

\* The decimal digits of the most microseconds a delay is, 2^63 - 1, the
\* most a signed 64-bit integer holds.
\* @type: Seq(Int);
LargestDelayDigits == <<9, 2, 2, 3, 3, 7, 2, 0, 3, 6, 8, 5, 4, 7, 7, 5, 8, 0, 7>>

\* A count of len significant digits, which compare with the first len of
\* LargestDelayDigits as order (-1 below, 0 equal, 1 above), with the digit d
\* after them. A leading zero is no significant digit.
\* @type: (Int, Int, Int) => {len: Int, order: Int};
DigitFed(len, order, d) ==
    IF len = 0 /\ d = 0 THEN [len |-> 0, order |-> 0]
    ELSE IF order # 0 \/ len >= Len(LargestDelayDigits) THEN [len |-> len + 1, order |-> order]
    ELSE LET largest == LargestDelayDigits[len + 1]
         IN [len |-> len + 1, order |-> IF d < largest THEN -1 ELSE IF d > largest THEN 1 ELSE 0]

\* Whether a count of len significant digits that compares with
\* LargestDelayDigits as order, one more where up holds (a delay rounded up
\* to its next microsecond), is at most the largest delay.
\* @type: (Int, Int, Bool) => Bool;
WithinLargestDelay(len, order, up) ==
    \/ len < Len(LargestDelayDigits)
    \/ len = Len(LargestDelayDigits) /\ (order < 0 \/ (order = 0 /\ ~up))

\* The reading r of a text, the code point c after it: where the reading is
\* (spaces before the number, its whole digits, a point after them or with
\* none before it, its fraction, the m of ms, the unit, spaces after it, or
\* no time), the milliseconds of the unit it read, the count of
\* microseconds read in milliseconds (the whole digits and the first three
\* of the fraction) and in seconds (the whole digits and the first six of
\* the fraction), whether a digit past what each count takes is not zero,
\* which rounds that count up, and how many fraction digits the counts took.
\* @type: ($timeReading, Int) => $timeReading;
TimeRead(r, c) ==
    LET digit == c - 48
        m == DigitFed(r.mLen, r.mOrder, digit)
        s == DigitFed(r.sLen, r.sOrder, digit)
        whole == [r EXCEPT !.at = "whole", !.mLen = m.len, !.mOrder = m.order,
                           !.sLen = s.len, !.sOrder = s.order]
        fraction ==
            CASE r.frac < 3 ->
                     [r EXCEPT !.at = "fraction", !.mLen = m.len, !.mOrder = m.order,
                               !.sLen = s.len, !.sOrder = s.order, !.frac = r.frac + 1]
              [] r.frac < 6 ->
                     [r EXCEPT !.at = "fraction", !.mUp = r.mUp \/ digit # 0,
                               !.sLen = s.len, !.sOrder = s.order, !.frac = r.frac + 1]
              [] OTHER ->
                     [r EXCEPT !.at = "fraction", !.mUp = r.mUp \/ digit # 0,
                               !.sUp = r.sUp \/ digit # 0]
        isM == c \in {77, 109}
        isS == c \in {83, 115}
    IN CASE r.at = "lead" /\ IsTimeSpace(c) -> r
         [] r.at \in {"lead", "whole"} /\ IsDigit(c) -> whole
         [] r.at = "lead" /\ c = 46 -> [r EXCEPT !.at = "bare"]
         [] r.at = "whole" /\ c = 46 -> [r EXCEPT !.at = "point"]
         [] r.at \in {"point", "bare", "fraction"} /\ IsDigit(c) -> fraction
         [] r.at \in {"whole", "fraction"} /\ isM -> [r EXCEPT !.at = "m"]
         [] r.at \in {"whole", "fraction"} /\ isS -> [r EXCEPT !.at = "unit", !.unit = 1000]
         [] r.at = "m" /\ isS -> [r EXCEPT !.at = "unit", !.unit = 1]
         [] r.at \in {"unit", "trail"} /\ IsTimeSpace(c) -> [r EXCEPT !.at = "trail"]
         [] OTHER -> [r EXCEPT !.at = "none"]

\* The reading of the text t whole.
\* @type: Seq(Int) => $timeReading;
TimeReading(t) ==
    FoldSeqLeftStrict(TimeRead,
                      [at |-> "lead", unit |-> 0, mLen |-> 0, mOrder |-> 0, mUp |-> FALSE,
                       sLen |-> 0, sOrder |-> 0, sUp |-> FALSE, frac |-> 0],
                      t)

\* The count of microseconds of len significant digits that compare with
\* LargestDelayDigits as order, read with frac fraction digits where the
\* unit takes width of them: the fraction digits it lacks of width read as 0.
\* @type: (Int, Int, Int, Int) => {len: Int, order: Int};
MicrosCount(len, order, frac, width) ==
    LET \* @type: ({len: Int, order: Int}, Int) => {len: Int, order: Int};
        PadOnce(acc, i) == IF i <= width - frac THEN DigitFed(acc.len, acc.order, 0) ELSE acc
    IN RepeatStrict(PadOnce, width, [len |-> len, order |-> order])

\* Whether the text t is a time. With unitNamed FALSE a bare number is read
\* too, as milliseconds, as some lanes read one before the table held them
\* together: the part DurationLaws takes out.
\* @type: (Seq(Int), Bool) => Bool;
IsDurationRead(t, unitNamed) ==
    LET r == TimeReading(t)
        millis == MicrosCount(r.mLen, r.mOrder, r.frac, 3)
        seconds == MicrosCount(r.sLen, r.sOrder, r.frac, 6)
    IN \/ /\ r.at \in {"unit", "trail"}
          /\ r.unit = 1
          /\ WithinLargestDelay(millis.len, millis.order, r.mUp)
       \/ /\ r.at \in {"unit", "trail"}
          /\ r.unit = 1000
          /\ WithinLargestDelay(seconds.len, seconds.order, r.sUp)
       \/ ~unitNamed /\ r.at \in {"whole", "fraction"} /\ WithinLargestDelay(millis.len, millis.order, r.mUp)

\* @type: Seq(Int) => Bool;
IsDuration(t) == IsDurationRead(t, TRUE)

\* The decimal digits of the natural number n, at most twenty of them (every
\* number below 2^64), as the code points of a text: what a generated send
\* id ends with (Effects.tla's FreshId), and what a count joined to its unit
\* spells (CountIsTime).
\* @type: Int => Seq(Int);
DecimalText(n) ==
    LET \* @type: ({rest: Int, text: Seq(Int)}, Int) => {rest: Int, text: Seq(Int)};
        Digit(acc, i) ==
            IF acc.rest = 0 /\ i > 1 THEN acc
            ELSE [rest |-> acc.rest \div 10, text |-> <<48 + (acc.rest % 10)>> \o acc.text]
    IN RepeatStrict(Digit, 20, [rest |-> n, text |-> <<>>]).text

\* The text of the integer n as every lane joins an integer to a text: its
\* decimal digits (DecimalText), after a minus sign where it is below zero.
\* One below zero is read through its quotient and its remainder by 10, so
\* no integer past TLC's range is formed of the least one TLC holds.
\* @type: Int => Seq(Int);
IntegerText(n) ==
    IF n >= 0 THEN DecimalText(n)
    ELSE LET \* n is 10 * integerTens + integerLast, integerLast in 0..9.
             integerTens == n \div 10
             integerLast == n % 10
             \* -n is 10 * integerHigh + integerLow, integerLow in 0..9.
             integerHigh == IF integerLast = 0 THEN -integerTens ELSE -integerTens - 1
             integerLow == IF integerLast = 0 THEN 0 ELSE 10 - integerLast
         IN <<45>> \o (IF integerHigh = 0 THEN <<>> ELSE DecimalText(integerHigh))
                   \o <<48 + integerLow>>

\* Whether the integer n joined to the unit text unit, a delayexpr written
\* `n + 'ms'` (docs/adr/0134, decision 1), is a time: the text the join
\* spells, the decimal digits of n and then the unit, read as every lane
\* reads it. A negative count spells a minus sign first, which is no time.
\* @type: (Int, Seq(Int)) => Bool;
CountIsTime(n, unit) == n >= 0 /\ IsDuration(DecimalText(n) \o unit)

\* The time t (IsDuration) in the parts every lane counts its microseconds
\* from (tests/durations/css2_time.json): its whole digits, the microseconds
\* one of its unit is, and the microseconds below one of the unit that the
\* first six digits of its fraction name, one more where a digit the count
\* does not take is not zero. It is read a code point at a time, as TimeRead
\* reads it, and whole digits past cap are read as cap + 1, so no count past
\* TLC's integers is formed where cap is below a tenth of them.
\* @type: (Seq(Int), Int) => {whole: Int, perUnit: Int, below: Int};
MicrosParts(t, cap) ==
    LET \* @type: Int => Int;
        CappedAt(n) == IF n > cap THEN cap + 1 ELSE n
        \* @type: ($microsReading, Int) => $microsReading;
        MicrosRead(r, c) ==
            CASE IsDigit(c) /\ r.at \in {"lead", "whole"} ->
                     [r EXCEPT !.at = "whole", !.whole = CappedAt(r.whole * 10 + (c - 48))]
              [] IsDigit(c) /\ r.at = "fraction" ->
                     IF r.digits < 6
                     THEN [r EXCEPT !.frac = r.frac * 10 + (c - 48), !.digits = r.digits + 1]
                     ELSE [r EXCEPT !.up = r.up \/ c # 48]
              [] c = 46 -> [r EXCEPT !.at = "fraction"]
              [] c \in {77, 109} -> [r EXCEPT !.at = "m"]
              [] c \in {83, 115} -> [r EXCEPT !.at = "unit", !.unit = IF r.at = "m" THEN 1 ELSE 1000]
              [] OTHER -> r
        microsRead ==
            FoldSeqLeftStrict(MicrosRead,
                              [at |-> "lead", unit |-> 0, whole |-> 0, frac |-> 0, digits |-> 0,
                               up |-> FALSE],
                              t)
        \* The first six digits of the fraction, as millionths.
        millionths ==
            microsRead.frac * (CASE microsRead.digits = 0 -> 0
                                 [] microsRead.digits = 1 -> 100000
                                 [] microsRead.digits = 2 -> 10000
                                 [] microsRead.digits = 3 -> 1000
                                 [] microsRead.digits = 4 -> 100
                                 [] microsRead.digits = 5 -> 10
                                 [] OTHER -> 1)
        \* The microseconds of one of the unit, and those its fraction names
        \* whole, with whether a part of one is left.
        perUnit == IF microsRead.unit = 1 THEN 1000 ELSE 1000000
        fractionMicros == IF microsRead.unit = 1 THEN millionths \div 1000 ELSE millionths
        partial == microsRead.up \/ (microsRead.unit = 1 /\ millionths % 1000 # 0)
    IN [whole |-> microsRead.whole, perUnit |-> perUnit,
        below |-> fractionMicros + (IF partial THEN 1 ELSE 0)]

\* The microseconds of the time t (IsDuration) as every lane counts them
\* (MicrosParts), a count past cap read as cap + 1.
\* @type: (Seq(Int), Int) => Int;
MicrosUpTo(t, cap) ==
    LET parts == MicrosParts(t, cap)
        micros == parts.whole * parts.perUnit + parts.below
    IN IF parts.whole > cap \div parts.perUnit THEN cap + 1
       ELSE IF micros > cap THEN cap + 1 ELSE micros

\* The whole milliseconds of the time t (IsDuration), a count past cap read
\* as cap + 1: its microseconds as every lane counts them (MicrosParts), the
\* part of a millisecond dropped. A clock read in milliseconds that has
\* reached a moment has passed no fewer of them since (docs/adr/0172, D3).
\* @type: (Seq(Int), Int) => Int;
MillisUpTo(t, cap) ==
    LET timeParts == MicrosParts(t, cap)
        perMilli == timeParts.perUnit \div 1000
        wholeMillis == timeParts.whole * perMilli + timeParts.below \div 1000
    IN IF timeParts.whole > cap \div perMilli THEN cap + 1
       ELSE IF wholeMillis > cap THEN cap + 1 ELSE wholeMillis

\* The time t (IsDuration) as a count of units of unit milliseconds, of at
\* most horizon units (docs/adr/0115, D15, the timed module): -1 where it is
\* no whole number of units, a delay below a millisecond included, or more
\* than horizon of them, which the timed module cannot hold.
\* @type: (Seq(Int), Int, Int) => Int;
DelayIn(t, unit, horizon) ==
    LET tick == unit * 1000
        delayMicros == MicrosUpTo(t, horizon * tick)
    IN IF delayMicros <= horizon * tick /\ delayMicros % tick = 0
       THEN delayMicros \div tick
       ELSE -1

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

\* A JSON object of no schema (docs/adr/0163, "Amendment (2026-12-27)", V5):
\* the function from the name of each member of its first level to the
\* canonical text of that member. Two objects are one value when they are one
\* function, since a value has one canonical text and no order of its members
\* is any of it. What a member holds inside is its text and no more. The
\* object of the members written, each <<its name, its canonical text>>, no
\* two of one name.
\* @type: Seq(<<Seq(Int), Seq(Int)>>) => (Seq(Int) -> Seq(Int));
JsonObjectOf(members) ==
    [name \in {members[i][1] : i \in DOMAIN members} |->
        members[CHOOSE i \in DOMAIN members : members[i][1] = name][2]]

\* member(v, 'name'): the canonical text of the member of the name, absent
\* where the object has none. A member that is JSON null is the text null
\* (<<110, 117, 108, 108>>), and so is present.
\* @type: (Seq(Int) -> Seq(Int), Seq(Int)) => (Absent(UNIT) | Present(Seq(Int)));
JsonMember(v, name) == IF name \in DOMAIN v THEN Present(v[name]) ELSE Absent

\* Whether the object v holds every member of the object part: what
\* JsonMember reads of the two under each name of part is one text.
\* @type: (Seq(Int) -> Seq(Int), Seq(Int) -> Seq(Int)) => Bool;
JsonContains(v, part) ==
    \A name \in DOMAIN part :
        LET jsonHeld == JsonMember(v, name)
            jsonAsked == JsonMember(part, name)
        IN /\ IsPresent(jsonHeld)
           /\ VariantGetUnsafe("Present", jsonHeld) = VariantGetUnsafe("Present", jsonAsked)

\* The predicate of a JSON object json_object[bytes, depth D, members k]:
\* what of its three bounds the model holds a value by. Its canonical text is
\* at most bytes long, so each name and each text of it is, and it has at most
\* k members at its first level. The levels are counted where a text is read.
\* @type: (Seq(Int) -> Seq(Int), Int, Int) => Bool;
IsJsonObject(v, bytes, k) ==
    /\ Cardinality(DOMAIN v) <= k
    /\ \A name \in DOMAIN v : IsText(name, bytes) /\ IsText(v[name], bytes)

\* The elements of a sequence, as a set.
\* @type: Seq(a) => Set(a);
Range(sq) == {sq[i] : i \in DOMAIN sq}

=============================================================================
