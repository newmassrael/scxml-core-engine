// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Package algorithm is the integer arithmetic contract's runtime half — see
// SCE_FORGE.md §3.4.1.
//
// An algorithm that declares `<sce:return may-fail="true">` returns
// `(value, error)`, and the generator lowers each of its integer `+ - * / %`
// and unary `-` to one of the Checked helpers. A helper computes the
// operation at the declared width, or records why it has no value there in
// the algorithm's Failure and yields 0; the generated body checks that record
// after every statement and returns it. No helper panics: a Go integer
// division by zero is a run-time panic, so it is refused before it happens,
// and an overflow — which Go would silently wrap — is refused too.
package algorithm

import (
	"math"
	"unicode/utf8"

	"github.com/newmassrael/sce-forge-runtime/optional"
)

// Error is why a may-fail algorithm has no value to return.
type Error int

const (
	// Overflow is an integer result outside its declared width.
	Overflow Error = iota
	// DivideByZero is an integer `/` or `%` by zero.
	DivideByZero
	// CapacityExceeded is an append past the declared bound of a list
	// (Append), of a byte string or of a text (AppendBytes, AppendCodePoint),
	// or a text, a byte string or a list past the bound of the place it is
	// written to or of the return it is handed back by (Bounded, Within). The
	// failure has one name on every backend (SCE_FORGE.md §4.12).
	CapacityExceeded
	// Precondition is a `<sce:require>` precondition that does not hold: an
	// input outside the algorithm's domain.
	Precondition
	// OutOfRange is an index below 0 or not below its collection's length, or a
	// code point appended to a text that is no Unicode scalar value
	// (docs/adr/0184, D3).
	OutOfRange
	// InvalidRegexp is a text made a regular expression (regexp(t),
	// docs/adr/0149, D3) that is no I-Regexp: RFC 9485's grammar stops in it.
	InvalidRegexp
	// RegexpTooLarge is a text made a regular expression that is an I-Regexp
	// whose Thompson automaton has more states than the build's
	// regexp_nfa_states (docs/adr/0149, D3).
	RegexpTooLarge
)

// ContractName is the failure's name in the contract — the spelling every
// backend shares.
func (e Error) ContractName() string {
	switch e {
	case Overflow:
		return "overflow"
	case DivideByZero:
		return "divide-by-zero"
	case CapacityExceeded:
		return "capacity-exceeded"
	case Precondition:
		return "precondition"
	case OutOfRange:
		return "out-of-range"
	case InvalidRegexp:
		return "invalid-regexp"
	case RegexpTooLarge:
		return "regexp-too-large"
	}
	return "overflow"
}

// Error makes the failure an error, so a caller reads it as Go reads every
// failure.
func (e Error) Error() string { return e.ContractName() }

// Failure is the first failure a body's checked operations recorded. Later
// ones are kept out: the statement that failed first is the one the caller
// learns of, whatever else the same expression evaluated after it.
type Failure struct {
	failed bool
	err    Error
}

// Fail records err unless a failure is already recorded.
func (f *Failure) Fail(err Error) {
	if !f.failed {
		f.failed = true
		f.err = err
	}
}

// Failed reports whether a failure is recorded.
func (f *Failure) Failed() bool { return f.failed }

// Err is the recorded failure, as an error; nil when there is none.
func (f *Failure) Err() error {
	if !f.failed {
		return nil
	}
	return f.err
}

// Choose is `cond ? ifTrue : ifFalse` for two values whose type Go infers from
// the values themselves — a named constant, which carries its type, or a read of
// a field. Both are evaluated, so the emitter uses it only where each branch is
// one of those: a read cannot fail, so a branch not taken costs nothing, and a
// conditional of anything else is a function literal that evaluates only the one
// chosen.
func Choose[T any](cond bool, ifTrue, ifFalse T) T {
	if cond {
		return ifTrue
	}
	return ifFalse
}

// ElementOf is `value` as an element of `list`. A local declared from a
// constant (`next := 5`) is an `int`, which no list of `uint8` takes; this gives
// the value the list's own element type, whatever it is, without the emitter
// spelling it.
func ElementOf[T any](_ []T, value T) T { return value }

// Bounded is `value` when it holds no more than capacity bytes — the bound a
// string variable of a sce-static machine or the text an algorithm returns
// declares, counted in UTF-8 bytes, and the bound a byte string declares,
// counted in bytes — and the empty value with a capacity failure recorded in f
// otherwise. Counted in bytes, as every backend
// counts them, so a machine holds the same value wherever it runs: a Go string
// is bytes already, and what is counted here is what the other backends convert
// to count.
func Bounded[S ~string | ~[]byte](f *Failure, value S, capacity uint32) S {
	if uint64(len(value)) > uint64(capacity) {
		f.Fail(CapacityExceeded)
		var none S
		return none
	}
	return value
}

// BoundedBytes is Bounded for a byte string: a copy of `value` when it holds no
// more than capacity bytes, and the empty value with a capacity failure recorded
// in f otherwise (docs/adr/0005, decision 2).
//
// A copy, because the slice a machine holds must be its own: a payload's slice is
// the one the host raised the event with, and a host that kept it and wrote into
// it would otherwise change what the machine holds, past any bound judged here.
func BoundedBytes(f *Failure, value []byte, capacity uint32) []byte {
	if uint64(len(value)) > uint64(capacity) {
		f.Fail(CapacityExceeded)
		return nil
	}
	return append([]byte{}, value...)
}

// Within is `items` when it holds no more than capacity elements — the bound a
// list variable of a sce-static machine declares — and nil with a capacity
// failure recorded in f otherwise. A list an algorithm returns is held to the
// bound the algorithm declared, which need not be the variable's, and a machine
// holds the same list wherever it runs, so the list it takes is held to its own.
func Within[T any](f *Failure, items []T, capacity uint32) []T {
	if uint64(len(items)) > uint64(capacity) {
		f.Fail(CapacityExceeded)
		return nil
	}
	return items
}

// Append is list with value appended, where the list, an algorithm's list or
// the byte string it builds, of at most capacity elements, has room for it; and
// list as it was, with a capacity failure recorded in f, where it holds capacity
// elements already (SCE_FORGE.md §4.12). The list's bound is part of its type, so the append
// fails here where a bounded backend's would, though a Go slice could grow.
// Nothing is appended past a failure already recorded: the element's own,
// which the statement around it returns first.
func Append[T any](f *Failure, list []T, capacity uint32, value T) []T {
	if f.Failed() {
		return list
	}
	if uint64(len(list)) >= uint64(capacity) {
		f.Fail(CapacityExceeded)
		return list
	}
	return append(list, value)
}

// Take passes a call to another may-fail algorithm through the calling
// body's f: `Take[uint32](&sceFailure)(tick(n))` is the call's value, or 0
// with its failure recorded in f, which the statement around it returns.
// The value's type is spelled because Go infers none from f alone, and the
// call's two results reach the returned function as its two arguments.
//
// A generated algorithm's error is always an Error (its Failure.Err), so
// any other is a broken invariant, not a failure with a name to pass on.
func Take[T any](f *Failure) func(T, error) T {
	return func(value T, err error) T {
		return TakeOutcome(f, Outcome[T]{Value: value, Err: err})
	}
}

// Outcome is what a call answers as one value: its value, or the failure it
// returned. A statechart that hands an algorithm a record or a list calls it
// through a function of its own, which answers in the statechart's types; those
// have no spelling the call site could write for Take, and an Outcome carries
// its type for TakeOutcome to infer.
type Outcome[T any] struct {
	Value T
	Err   error
}

// Found is the value a reading found, as an Outcome, or an OutOfRange failure
// when the reading found none: the variant an enum's FromUnderlying found for a
// number, which is what `<alias>.fromNumber(n)` answers (SCE_FORGE.md 4.12),
// and the value a lookup whose miss is an error found for a key. A number
// outside the enum and a key outside the table fail as an index outside a
// collection does. The reading answers the forge runtime's optional
// (`optional.Of`, docs/adr/0055 section 5), handed on as it is.
func Found[T any](o optional.Of[T]) Outcome[T] {
	value, ok := o.Get()
	if !ok {
		return Outcome[T]{Value: value, Err: OutOfRange}
	}
	return Outcome[T]{Value: value}
}

// TakeOutcome is Take for an Outcome: the value, or its zero with the failure
// recorded in f, which the statement around it returns.
func TakeOutcome[T any](f *Failure, o Outcome[T]) T {
	if o.Err == nil {
		return o.Value
	}
	e, ok := o.Err.(Error)
	if !ok {
		panic("scealgorithm.Take: a may-fail algorithm returned an error that is not an algorithm.Error: " + o.Err.Error())
	}
	f.Fail(e)
	var zero T
	return zero
}

type narrow interface {
	~int8 | ~int16 | ~int32 | ~uint8 | ~uint16 | ~uint32
}

// fit is v as a T when it lies in [lo, hi]; 0 and an overflow otherwise.
// Every width up to 32 bits computes exactly in int64, where none of these
// operations can overflow, and is then held to its own range. Division
// truncates toward zero and % takes the dividend's sign, as Go defines both.
func fit[T narrow](f *Failure, v, lo, hi int64) T {
	if v < lo || v > hi {
		f.Fail(Overflow)
		return 0
	}
	return T(v)
}

func addN[T narrow](f *Failure, a, b T, lo, hi int64) T { return fit[T](f, int64(a)+int64(b), lo, hi) }
func subN[T narrow](f *Failure, a, b T, lo, hi int64) T { return fit[T](f, int64(a)-int64(b), lo, hi) }
func mulN[T narrow](f *Failure, a, b T, lo, hi int64) T { return fit[T](f, int64(a)*int64(b), lo, hi) }
func negN[T narrow](f *Failure, a T, lo, hi int64) T    { return fit[T](f, -int64(a), lo, hi) }

func divN[T narrow](f *Failure, a, b T, lo, hi int64) T {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	return fit[T](f, int64(a)/int64(b), lo, hi)
}

// A remainder whose quotient overflows has no value either: MIN % -1 fails as
// MIN / -1 does, on every backend.
func remN[T narrow](f *Failure, a, b T, lo, hi int64) T {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	if fit[T](f, int64(a)/int64(b), lo, hi); f.failed {
		return 0
	}
	return T(int64(a) % int64(b))
}

func AddInt8(f *Failure, a, b int8) int8 { return addN(f, a, b, math.MinInt8, math.MaxInt8) }
func SubInt8(f *Failure, a, b int8) int8 { return subN(f, a, b, math.MinInt8, math.MaxInt8) }
func MulInt8(f *Failure, a, b int8) int8 { return mulN(f, a, b, math.MinInt8, math.MaxInt8) }
func DivInt8(f *Failure, a, b int8) int8 { return divN(f, a, b, math.MinInt8, math.MaxInt8) }
func RemInt8(f *Failure, a, b int8) int8 { return remN(f, a, b, math.MinInt8, math.MaxInt8) }
func NegInt8(f *Failure, a int8) int8    { return negN(f, a, math.MinInt8, math.MaxInt8) }

func AddInt16(f *Failure, a, b int16) int16 { return addN(f, a, b, math.MinInt16, math.MaxInt16) }
func SubInt16(f *Failure, a, b int16) int16 { return subN(f, a, b, math.MinInt16, math.MaxInt16) }
func MulInt16(f *Failure, a, b int16) int16 { return mulN(f, a, b, math.MinInt16, math.MaxInt16) }
func DivInt16(f *Failure, a, b int16) int16 { return divN(f, a, b, math.MinInt16, math.MaxInt16) }
func RemInt16(f *Failure, a, b int16) int16 { return remN(f, a, b, math.MinInt16, math.MaxInt16) }
func NegInt16(f *Failure, a int16) int16    { return negN(f, a, math.MinInt16, math.MaxInt16) }

func AddInt32(f *Failure, a, b int32) int32 { return addN(f, a, b, math.MinInt32, math.MaxInt32) }
func SubInt32(f *Failure, a, b int32) int32 { return subN(f, a, b, math.MinInt32, math.MaxInt32) }
func MulInt32(f *Failure, a, b int32) int32 { return mulN(f, a, b, math.MinInt32, math.MaxInt32) }
func DivInt32(f *Failure, a, b int32) int32 { return divN(f, a, b, math.MinInt32, math.MaxInt32) }
func RemInt32(f *Failure, a, b int32) int32 { return remN(f, a, b, math.MinInt32, math.MaxInt32) }
func NegInt32(f *Failure, a int32) int32    { return negN(f, a, math.MinInt32, math.MaxInt32) }

func AddUint8(f *Failure, a, b uint8) uint8 { return addN(f, a, b, 0, math.MaxUint8) }
func SubUint8(f *Failure, a, b uint8) uint8 { return subN(f, a, b, 0, math.MaxUint8) }
func MulUint8(f *Failure, a, b uint8) uint8 { return mulN(f, a, b, 0, math.MaxUint8) }
func DivUint8(f *Failure, a, b uint8) uint8 { return divN(f, a, b, 0, math.MaxUint8) }
func RemUint8(f *Failure, a, b uint8) uint8 { return remN(f, a, b, 0, math.MaxUint8) }
func NegUint8(f *Failure, a uint8) uint8    { return negN(f, a, 0, math.MaxUint8) }

func AddUint16(f *Failure, a, b uint16) uint16 { return addN(f, a, b, 0, math.MaxUint16) }
func SubUint16(f *Failure, a, b uint16) uint16 { return subN(f, a, b, 0, math.MaxUint16) }
func MulUint16(f *Failure, a, b uint16) uint16 { return mulN(f, a, b, 0, math.MaxUint16) }
func DivUint16(f *Failure, a, b uint16) uint16 { return divN(f, a, b, 0, math.MaxUint16) }
func RemUint16(f *Failure, a, b uint16) uint16 { return remN(f, a, b, 0, math.MaxUint16) }
func NegUint16(f *Failure, a uint16) uint16    { return negN(f, a, 0, math.MaxUint16) }

func AddUint32(f *Failure, a, b uint32) uint32 { return addN(f, a, b, 0, math.MaxUint32) }
func SubUint32(f *Failure, a, b uint32) uint32 { return subN(f, a, b, 0, math.MaxUint32) }
func MulUint32(f *Failure, a, b uint32) uint32 { return mulN(f, a, b, 0, math.MaxUint32) }
func DivUint32(f *Failure, a, b uint32) uint32 { return divN(f, a, b, 0, math.MaxUint32) }
func RemUint32(f *Failure, a, b uint32) uint32 { return remN(f, a, b, 0, math.MaxUint32) }
func NegUint32(f *Failure, a uint32) uint32    { return negN(f, a, 0, math.MaxUint32) }

// 64 bits have no wider type to compute in, so each operation tests its
// operands against the bounds before it runs (CERT INT32-C / INT30-C). The
// test says on which side of its type's range the exact result lies, which
// the checked family reads as an overflow and the saturating family
// (total.go) as the bound to answer.

// side is where the exact result of an operation lies against the range of
// its type: below it, inside it, or above it.
type side int8

const (
	belowRange side = -1
	inRange    side = 0
	aboveRange side = 1
)

func addInt64Side(a, b int64) side {
	switch {
	case b > 0 && a > math.MaxInt64-b:
		return aboveRange
	case b < 0 && a < math.MinInt64-b:
		return belowRange
	}
	return inRange
}

func subInt64Side(a, b int64) side {
	switch {
	case b < 0 && a > math.MaxInt64+b:
		return aboveRange
	case b > 0 && a < math.MinInt64+b:
		return belowRange
	}
	return inRange
}

// A product past either bound lies above the range when its operands have
// the same sign, and below it otherwise.
func mulInt64Side(a, b int64) side {
	if a == 0 || b == 0 {
		return inRange
	}
	var overflow bool
	if a > 0 {
		if b > 0 {
			overflow = a > math.MaxInt64/b
		} else {
			overflow = b < math.MinInt64/a
		}
	} else {
		if b > 0 {
			overflow = a < math.MinInt64/b
		} else {
			overflow = b < math.MaxInt64/a
		}
	}
	switch {
	case !overflow:
		return inRange
	case (a > 0) == (b > 0):
		return aboveRange
	}
	return belowRange
}

func addUint64Side(a, b uint64) side {
	if a > math.MaxUint64-b {
		return aboveRange
	}
	return inRange
}

func subUint64Side(a, b uint64) side {
	if b > a {
		return belowRange
	}
	return inRange
}

func mulUint64Side(a, b uint64) side {
	if a != 0 && b > math.MaxUint64/a {
		return aboveRange
	}
	return inRange
}

func AddInt64(f *Failure, a, b int64) int64 {
	if addInt64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a + b
}

func SubInt64(f *Failure, a, b int64) int64 {
	if subInt64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a - b
}

func MulInt64(f *Failure, a, b int64) int64 {
	if mulInt64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a * b
}

func DivInt64(f *Failure, a, b int64) int64 {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	if a == math.MinInt64 && b == -1 {
		f.Fail(Overflow)
		return 0
	}
	return a / b
}

func RemInt64(f *Failure, a, b int64) int64 {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	if a == math.MinInt64 && b == -1 {
		f.Fail(Overflow)
		return 0
	}
	return a % b
}

func NegInt64(f *Failure, a int64) int64 {
	if a == math.MinInt64 {
		f.Fail(Overflow)
		return 0
	}
	return -a
}

func AddUint64(f *Failure, a, b uint64) uint64 {
	if addUint64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a + b
}

func SubUint64(f *Failure, a, b uint64) uint64 {
	if subUint64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a - b
}

func MulUint64(f *Failure, a, b uint64) uint64 {
	if mulUint64Side(a, b) != inRange {
		f.Fail(Overflow)
		return 0
	}
	return a * b
}

func DivUint64(f *Failure, a, b uint64) uint64 {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	return a / b
}

func RemUint64(f *Failure, a, b uint64) uint64 {
	if b == 0 {
		f.Fail(DivideByZero)
		return 0
	}
	return a % b
}

func NegUint64(f *Failure, a uint64) uint64 {
	if a != 0 {
		f.Fail(Overflow)
		return 0
	}
	return a
}

// A value stored where a narrower integer type is declared is the same
// value, or 0 and an overflow when the type cannot hold it — never a
// wrapped one. The value arrives as int64 (from a signed type) or uint64
// (from an unsigned one), either of which holds it exactly, so one helper
// per target and signedness serves every source width. A pair whose every
// value fits (int64 from signed, uint64 from unsigned) has no helper: the
// generator emits no check there.

func narrowFromInt[T narrow](f *Failure, v, lo, hi int64) T { return fit[T](f, v, lo, hi) }

func narrowFromUint[T narrow](f *Failure, v uint64, hi int64) T {
	if v > uint64(hi) {
		f.Fail(Overflow)
		return 0
	}
	return T(v)
}

func NarrowInt8FromInt(f *Failure, v int64) int8 {
	return narrowFromInt[int8](f, v, math.MinInt8, math.MaxInt8)
}
func NarrowInt8FromUint(f *Failure, v uint64) int8 { return narrowFromUint[int8](f, v, math.MaxInt8) }
func NarrowInt16FromInt(f *Failure, v int64) int16 {
	return narrowFromInt[int16](f, v, math.MinInt16, math.MaxInt16)
}
func NarrowInt16FromUint(f *Failure, v uint64) int16 {
	return narrowFromUint[int16](f, v, math.MaxInt16)
}
func NarrowInt32FromInt(f *Failure, v int64) int32 {
	return narrowFromInt[int32](f, v, math.MinInt32, math.MaxInt32)
}
func NarrowInt32FromUint(f *Failure, v uint64) int32 {
	return narrowFromUint[int32](f, v, math.MaxInt32)
}
func NarrowUint8FromInt(f *Failure, v int64) uint8 {
	return narrowFromInt[uint8](f, v, 0, math.MaxUint8)
}
func NarrowUint8FromUint(f *Failure, v uint64) uint8 {
	return narrowFromUint[uint8](f, v, math.MaxUint8)
}
func NarrowUint16FromInt(f *Failure, v int64) uint16 {
	return narrowFromInt[uint16](f, v, 0, math.MaxUint16)
}
func NarrowUint16FromUint(f *Failure, v uint64) uint16 {
	return narrowFromUint[uint16](f, v, math.MaxUint16)
}
func NarrowUint32FromInt(f *Failure, v int64) uint32 {
	return narrowFromInt[uint32](f, v, 0, math.MaxUint32)
}
func NarrowUint32FromUint(f *Failure, v uint64) uint32 {
	return narrowFromUint[uint32](f, v, math.MaxUint32)
}

// At is the element of xs at i, or the zero value and an out-of-range
// failure when i is below 0 or not below len(xs) — never a panic. The index
// arrives as int64 (from a signed type) or, through AtU, uint64 (from an
// unsigned one); a fixed array is passed as its slice, xs[:].
func At[T any](f *Failure, xs []T, i int64) T {
	if i < 0 || uint64(i) >= uint64(len(xs)) {
		f.Fail(OutOfRange)
		var zero T
		return zero
	}
	return xs[i]
}

// AtU is At for an index of an unsigned type.
func AtU[T any](f *Failure, xs []T, i uint64) T {
	if i >= uint64(len(xs)) {
		f.Fail(OutOfRange)
		var zero T
		return zero
	}
	return xs[i]
}

// IsScalar reports whether c is a Unicode scalar value: no surrogate
// (U+D800..U+DFFF) and not past U+10FFFF (The Unicode Standard, chapter 3,
// D76).
func IsScalar(c uint32) bool {
	return c < 0xD800 || (c > 0xDFFF && c <= utf8.MaxRune)
}

// AppendBytes is b with the bytes of s appended, a byte string's or a text's
// UTF-8, where b, the byte string or the text an algorithm builds of at most
// capacity bytes, has room for all of them; and b as it was, with a capacity
// failure recorded in f, where it has not (SCE_FORGE.md §4.12). The bound is
// part of the type of what is built, so the append fails here where a bounded
// backend's would, though a Go slice could grow. Nothing is appended past a
// failure already recorded, as Append appends nothing.
func AppendBytes[S ~string | ~[]byte](f *Failure, b []byte, capacity uint32, s S) []byte {
	if f.Failed() {
		return b
	}
	if uint64(len(b))+uint64(len(s)) > uint64(capacity) {
		f.Fail(CapacityExceeded)
		return b
	}
	return append(b, s...)
}

// AppendCodePoint is AppendBytes of the UTF-8 encoding of the code point c, one
// to four bytes: what an append of a code point to a text buffer writes
// (docs/adr/0184, D3). A code point that is no scalar value records an
// out-of-range failure in f and appends nothing; a body that does not declare
// may-fail appends only one the build proved a scalar value, so there the
// capacity failure is the only one.
func AppendCodePoint(f *Failure, b []byte, capacity uint32, c uint32) []byte {
	if f.Failed() {
		return b
	}
	if !IsScalar(c) {
		f.Fail(OutOfRange)
		return b
	}
	if uint64(len(b))+uint64(utf8.RuneLen(rune(c))) > uint64(capacity) {
		f.Fail(CapacityExceeded)
		return b
	}
	return utf8.AppendRune(b, rune(c))
}

func NarrowInt64FromUint(f *Failure, v uint64) int64 {
	if v > math.MaxInt64 {
		f.Fail(Overflow)
		return 0
	}
	return int64(v)
}

func NarrowUint64FromInt(f *Failure, v int64) uint64 {
	if v < 0 {
		f.Fail(Overflow)
		return 0
	}
	return uint64(v)
}
