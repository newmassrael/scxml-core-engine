// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package algorithm

import (
	"bytes"
	"math"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/optional"
)

// Each failure the contract names is reported by its contract name, and every
// value that fits comes back unchanged.
func TestEachFailureIsNamedAndEveryValuePasses(t *testing.T) {
	cases := []struct {
		name string
		run  func(*Failure) int64
		want int64
		fail string
	}{
		{"max sum", func(f *Failure) int64 { return int64(AddUint32(f, math.MaxUint32-1, 1)) }, math.MaxUint32, ""},
		{"sum past max", func(f *Failure) int64 { return int64(AddUint32(f, math.MaxUint32, 1)) }, 0, "overflow"},
		{"below zero", func(f *Failure) int64 { return int64(SubUint8(f, 0, 1)) }, 0, "overflow"},
		{"product past max", func(f *Failure) int64 { return int64(MulInt16(f, 256, 128)) }, 0, "overflow"},
		{"truncated", func(f *Failure) int64 { return int64(DivInt32(f, -7, 2)) }, -3, ""},
		{"dividend sign", func(f *Failure) int64 { return int64(RemInt32(f, -7, 3)) }, -1, ""},
		{"divide by zero", func(f *Failure) int64 { return int64(DivUint8(f, 1, 0)) }, 0, "divide-by-zero"},
		{"remainder by zero", func(f *Failure) int64 { return RemInt64(f, 1, 0) }, 0, "divide-by-zero"},
		{"MIN / -1", func(f *Failure) int64 { return int64(DivInt8(f, math.MinInt8, -1)) }, 0, "overflow"},
		{"MIN % -1", func(f *Failure) int64 { return int64(RemInt8(f, math.MinInt8, -1)) }, 0, "overflow"},
		{"-MIN", func(f *Failure) int64 { return int64(NegInt32(f, math.MinInt32)) }, 0, "overflow"},
		{"negate", func(f *Failure) int64 { return int64(NegInt32(f, 5)) }, -5, ""},
		{"64-bit product", func(f *Failure) int64 { return MulInt64(f, math.MaxInt64, 2) }, 0, "overflow"},
	}
	for _, c := range cases {
		var f Failure
		got := c.run(&f)
		switch {
		case c.fail == "" && f.Failed():
			t.Errorf("%s: failed with %v, want %d", c.name, f.Err(), c.want)
		case c.fail == "" && got != c.want:
			t.Errorf("%s: got %d, want %d", c.name, got, c.want)
		case c.fail != "" && (!f.Failed() || f.Err().Error() != c.fail):
			t.Errorf("%s: got %d (err %v), want failure %s", c.name, got, f.Err(), c.fail)
		}
	}
}

// An append to an algorithm's list takes the element while the list holds
// fewer than its bound, and at the bound records capacity-exceeded and leaves
// the list as it was; past a failure the element recorded it appends nothing
// and keeps that failure.
func TestAnAppendIsHeldToItsListsBound(t *testing.T) {
	var f Failure
	list := make([]uint8, 0, 2)
	list = Append(&f, list, 2, 1)
	list = Append(&f, list, 2, 2)
	if f.Failed() || len(list) != 2 || list[1] != 2 {
		t.Fatalf("up to the bound: got %v (err %v), want [1 2]", list, f.Err())
	}
	list = Append(&f, list, 2, 3)
	if !f.Failed() || f.Err().Error() != "capacity-exceeded" || len(list) != 2 {
		t.Fatalf("one past the bound: got %v (err %v), want [1 2] and capacity-exceeded", list, f.Err())
	}
	var earlier Failure
	earlier.Fail(Overflow)
	kept := Append(&earlier, []uint8{}, 2, 1)
	if len(kept) != 0 || earlier.Err().Error() != "overflow" {
		t.Fatalf("after a failure: got %v (err %v), want [] and overflow", kept, earlier.Err())
	}
}

// A call to another may-fail algorithm is its value, or its failure recorded
// in the caller's Failure under the callee's own name.
func TestTakePassesACalleeFailureOn(t *testing.T) {
	callee := func(fail bool) (uint32, error) {
		var f Failure
		if fail {
			f.Fail(DivideByZero)
			return 0, f.Err()
		}
		return 7, f.Err()
	}
	var f Failure
	if got := Take[uint32](&f)(callee(false)); got != 7 || f.Failed() {
		t.Errorf("got %d (err %v), want 7", got, f.Err())
	}
	if got := Take[uint32](&f)(callee(true)); got != 0 || f.Err() == nil || f.Err().Error() != "divide-by-zero" {
		t.Errorf("got %d (err %v), want the callee's divide-by-zero", got, f.Err())
	}
}

// A call that answers an Outcome is taken as a Take is, its type inferred from
// the Outcome: the value, or its zero with the failure recorded in the caller's
// Failure.
func TestTakeOutcomePassesAFailureOnAndInfersItsType(t *testing.T) {
	type line struct{ id, amount uint32 }
	callee := func(fail bool) Outcome[[]line] {
		if fail {
			var f Failure
			f.Fail(CapacityExceeded)
			return Outcome[[]line]{Err: f.Err()}
		}
		return Outcome[[]line]{Value: []line{{1, 2}}}
	}
	var f Failure
	if got := TakeOutcome(&f, callee(false)); len(got) != 1 || got[0] != (line{1, 2}) || f.Failed() {
		t.Errorf("got %v (err %v), want the line", got, f.Err())
	}
	if got := TakeOutcome(&f, callee(true)); got != nil || f.Err() == nil || f.Err().Error() != "capacity-exceeded" {
		t.Errorf("got %v (err %v), want the callee's capacity-exceeded", got, f.Err())
	}
}

// A conditional of two typed values answers the one its condition names, and its
// type is the values' own.
func TestChooseAnswersTheBranchTheConditionNames(t *testing.T) {
	type mode uint8
	const (
		month mode = 0
		week  mode = 1
	)
	if got := Choose(true, month, week); got != month {
		t.Errorf("Choose(true) = %v, want %v", got, month)
	}
	if got := Choose(false, month, week); got != week {
		t.Errorf("Choose(false) = %v, want %v", got, week)
	}
}

// A constant takes the type of the list it is meant for.
func TestElementOfGivesAConstantItsListsElementType(t *testing.T) {
	days := []uint8{1, 2}
	next := ElementOf(days, 250)
	days = append(days, next)
	if len(days) != 3 || days[2] != 250 {
		t.Errorf("days = %v, want [1 2 250]", days)
	}
}

// The first failure is the one the caller learns of.
func TestTheFirstFailureIsKept(t *testing.T) {
	var f Failure
	DivInt32(&f, 1, 0)
	AddInt32(&f, math.MaxInt32, 1)
	if f.Err().Error() != "divide-by-zero" {
		t.Errorf("kept %v, want divide-by-zero", f.Err())
	}
}

// A string is held to its UTF-8 bytes, which is what a Go string is made of: two
// characters of four bytes fit a bound of four and not of three, and two of five
// bytes fit neither, so a count of characters would be told apart from one of
// bytes.
func TestAStringIsHeldToItsBytes(t *testing.T) {
	cases := []struct {
		value    string
		capacity uint32
		want     string
		fail     bool
	}{
		{"abcd", 4, "abcd", false},
		{"abcde", 4, "", true},
		{"éé", 4, "éé", false},
		{"éé", 3, "", true},
		{"é€", 4, "", true},
		{"", 1, "", false},
	}
	for _, c := range cases {
		var f Failure
		got := Bounded(&f, c.value, c.capacity)
		if f.Failed() != c.fail || got != c.want {
			t.Errorf("Bounded(%q, %d) = %q, failed %v; want %q, failed %v", c.value, c.capacity, got, f.Failed(), c.want, c.fail)
		}
		if c.fail && f.Err().Error() != "capacity-exceeded" {
			t.Errorf("Bounded(%q, %d) failed with %v, want capacity-exceeded", c.value, c.capacity, f.Err())
		}
	}
}

// A byte string is held to its bytes by the same helper: the bytes of two
// characters are not the characters, and a value past the bound is the empty one
// with the failure recorded, as a string's is.
func TestAByteStringIsHeldToItsBytes(t *testing.T) {
	cases := []struct {
		value    []byte
		capacity uint32
		fail     bool
	}{
		{[]byte("abcd"), 4, false},
		{[]byte("abcde"), 4, true},
		{[]byte{0xe9, 0xff, 0x80, 0x00}, 4, false},
		{[]byte("é"), 1, true},
		{nil, 1, false},
	}
	for _, c := range cases {
		var f Failure
		got := Bounded(&f, c.value, c.capacity)
		if f.Failed() != c.fail {
			t.Errorf("Bounded(%v, %d) failed %v, want %v", c.value, c.capacity, f.Failed(), c.fail)
		}
		want := c.value
		if c.fail {
			want = nil
		}
		if !bytes.Equal(got, want) || (c.fail && got != nil) {
			t.Errorf("Bounded(%v, %d) = %v, want %v", c.value, c.capacity, got, want)
		}
		if c.fail && f.Err().Error() != "capacity-exceeded" {
			t.Errorf("Bounded(%v, %d) failed with %v, want capacity-exceeded", c.value, c.capacity, f.Err())
		}
	}
}

// A reading that found a value is the value, and one that found none is an
// out-of-range failure. A present zero is a value, not a miss.
func TestAReadingThatFoundNothingIsOutOfRange(t *testing.T) {
	cases := []struct {
		name    string
		outcome Outcome[int32]
		want    int32
		missed  bool
	}{
		{"found", Found(optional.Some(int32(7))), 7, false},
		{"found a zero", Found(optional.Some(int32(0))), 0, false},
		{"missed", Found(optional.None[int32]()), 0, true},
	}
	for _, c := range cases {
		var f Failure
		got := TakeOutcome(&f, c.outcome)
		if f.Failed() != c.missed {
			t.Errorf("%s: failed %v, want %v", c.name, f.Failed(), c.missed)
		}
		if c.missed && f.Err() != OutOfRange {
			t.Errorf("%s: failed with %v, want out-of-range", c.name, f.Err())
		}
		if got != c.want {
			t.Errorf("%s: value %d, want %d", c.name, got, c.want)
		}
	}
}

// A code point is appended as its UTF-8 bytes, one to four, whole or not at all
// within the bound of what is built; one that is no scalar value is an
// out-of-range failure with nothing appended (docs/adr/0184, D1 and D3).
func TestACodePointIsAppendedWholeOrNotAtAll(t *testing.T) {
	cases := []struct {
		code uint32
		want []byte
	}{
		{0x41, []byte("A")},
		{0xE9, []byte{0xC3, 0xA9}},
		{0x20AC, []byte{0xE2, 0x82, 0xAC}},
		{0xD7FF, []byte{0xED, 0x9F, 0xBF}},
		{0xE000, []byte{0xEE, 0x80, 0x80}},
		{0x10FFFF, []byte{0xF4, 0x8F, 0xBF, 0xBF}},
	}
	for _, c := range cases {
		longest := uint32(2 + len(c.want))
		var f Failure
		got := AppendCodePoint(&f, []byte("K-"), longest, c.code)
		if f.Failed() || !bytes.Equal(got, append([]byte("K-"), c.want...)) {
			t.Errorf("AppendCodePoint(%d, %#x) = % x with failure %v, want K- then % x",
				longest, c.code, got, f.Err(), c.want)
		}
		got = AppendCodePoint(&f, []byte("K-"), longest-1, c.code)
		if f.Err() != CapacityExceeded || string(got) != "K-" {
			t.Errorf("AppendCodePoint(%d, %#x) = %q with failure %v, want K- and capacity-exceeded",
				longest-1, c.code, got, f.Err())
		}
	}
	for _, code := range []uint32{0xD800, 0xDFFF, 0x110000, math.MaxUint32} {
		var f Failure
		got := AppendCodePoint(&f, []byte("K-"), 16, code)
		if f.Err() != OutOfRange || string(got) != "K-" {
			t.Errorf("AppendCodePoint(%#x) = %q with failure %v, want K- and out-of-range", code, got, f.Err())
		}
	}
}

// The bytes of a text and of a byte string are appended whole or not at all
// within the bound of what is built, and nothing is appended past a failure
// already recorded (SCE_FORGE.md §4.12). The euro sign is three bytes: it ends
// on the bound, and lies across one a byte short.
func TestBytesAreAppendedWholeOrNotAtAll(t *testing.T) {
	var f Failure
	text := AppendBytes(&f, []byte("K-"), 5, "\u20ac")
	text = AppendBytes(&f, text, 5, "")
	if f.Failed() || string(text) != "K-\u20ac" {
		t.Errorf("a text that ends on the bound is %q with failure %v, want K- and the euro sign", text, f.Err())
	}
	if got := AppendBytes(&f, text, 7, "\u20ac"); f.Err() != CapacityExceeded || len(got) != 5 {
		t.Errorf("a text across the bound is %q with failure %v, want it refused whole", got, f.Err())
	}
	if got := AppendBytes(&f, text, 16, "a"); len(got) != 5 {
		t.Errorf("an append after a failure is %q, want nothing appended", got)
	}
	if got := AppendCodePoint(&f, text, 16, 0x41); len(got) != 5 {
		t.Errorf("a code point after a failure is %q, want nothing appended", got)
	}

	var g Failure
	data := AppendBytes(&g, []byte{1}, 3, []byte{2, 3})
	if g.Failed() || !bytes.Equal(data, []byte{1, 2, 3}) {
		t.Errorf("a byte string that ends on the bound is % x with failure %v", data, g.Err())
	}
	if got := AppendBytes(&g, data, 4, []byte{4, 5}); g.Err() != CapacityExceeded || len(got) != 3 {
		t.Errorf("a byte string across the bound is % x with failure %v, want it refused whole", got, g.Err())
	}
}
