// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package ranged_test

import (
	"math"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/ranged"
)

// lease is the range of docs/adr/0172, D1a: a lease of one second to one hour.
type lease struct{}

func (lease) Least() uint64 { return 1000 }
func (lease) Most() uint64  { return 3600000 }

// small is a range of a signed type about zero.
type small struct{}

func (small) Least() int8 { return -5 }
func (small) Most() int8  { return 5 }

// whole is the whole of a signed type, whose distance from its least number
// passes the type's most.
type whole struct{}

func (whole) Least() int8 { return math.MinInt8 }
func (whole) Most() int8  { return math.MaxInt8 }

// A number of the range is made, and read back as itself.
func TestANumberWithinTheRangeIsMadeAndReadBack(t *testing.T) {
	for _, number := range []uint64{1000, 30000, 3600000} {
		held, ok := ranged.New[uint64, lease](number)
		if !ok {
			t.Fatalf("%d lies within the lease's range and was refused", number)
		}
		if got := held.Get(); got != number {
			t.Fatalf("%d was made and %d was read back", number, got)
		}
	}
	for _, number := range []int8{-5, -1, 0, 5} {
		held, ok := ranged.New[int8, small](number)
		if !ok || held.Get() != number {
			t.Fatalf("%d lies within [-5, 5] and was not held as itself", number)
		}
	}
	for _, number := range []int8{math.MinInt8, -1, 0, math.MaxInt8} {
		held, ok := ranged.New[int8, whole](number)
		if !ok || held.Get() != number {
			t.Fatalf("%d is an int8 and was not held as itself over the whole type", number)
		}
	}
}

// A number below the least or above the most is no value of the type.
func TestANumberOutsideTheRangeIsNoValueOfTheType(t *testing.T) {
	for _, number := range []uint64{0, 999, 3600001, math.MaxUint64} {
		if _, ok := ranged.New[uint64, lease](number); ok {
			t.Fatalf("%d lies outside the lease's range and was made", number)
		}
	}
	for _, number := range []int8{math.MinInt8, -6, 6, math.MaxInt8} {
		if _, ok := ranged.New[int8, small](number); ok {
			t.Fatalf("%d lies outside [-5, 5] and was made", number)
		}
	}
}

// A value declared and not made is the least number of its range, and equals the
// value made of it.
func TestTheZeroValueIsTheLeastNumberOfTheRange(t *testing.T) {
	var declared ranged.Of[uint64, lease]
	if got := declared.Get(); got != 1000 {
		t.Fatalf("a lease declared and not made reads %d, not the range's least number", got)
	}
	made, _ := ranged.New[uint64, lease](1000)
	if declared != made {
		t.Fatalf("the zero value and the value made of the least number are two values")
	}
	var negative ranged.Of[int8, small]
	if got := negative.Get(); got != -5 {
		t.Fatalf("a value of [-5, 5] declared and not made reads %d, not -5", got)
	}
}
