// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Package ranged is an integer held to a range its type declares
// (docs/adr/0172, D1a): the type a host answers an input in when the input
// declares `sce:range-min` or `sce:range-max`, so a number past the range cannot
// reach the machine.
//
// Go has no type that carries a number, so the range is a type of its own, a
// zero-size struct whose two methods answer its bounds, as a codec's bound is
// (`codec.Bound`), and the ranged integer is Of over it. Of is a struct of one
// unexported member, made only by New, which checks the range once, where the
// value is made, and answers false for a number outside it; its zero value is
// the least number of the range. So a value of Of is a number of its range
// however it was made, and the machine that reads it with Get checks nothing.
// Mirrors `RangedU64` and its siblings of the Rust runtime and
// `SCE::Forge::Ranged` of the C++ runtime. Go evaluates no constant through a
// type parameter, so there is no constructor that refuses a constant outside the
// range where the program is built: a constant is made by New as any number is.
package ranged

// Integer is a fixed-width integer, the types an input of a range is held in.
type Integer interface {
	~int8 | ~int16 | ~int32 | ~int64 | ~uint8 | ~uint16 | ~uint32 | ~uint64
}

// Range is the range of one input: its least and its most number, each
// included. An input that declares a range is answered over a zero-size type of
// its own whose methods return the two numbers, so an Of of it carries its range
// in its type and costs nothing more to hold than the number.
type Range[T Integer] interface {
	// Least is the least number of the range.
	Least() T
	// Most is the most number of the range.
	Most() T
}

// Of is a number of the range R. It holds the distance of the number from the
// range's least number, so its zero value is the least number, and a value
// declared and not made is still one of its type. The distance is computed and
// added back in T's own arithmetic, which Go defines to wrap, so it is exact for
// every range of every T, a signed one whose distance passes T's most included.
type Of[T Integer, R Range[T]] struct {
	offset T
}

// New returns value as a number of the range R, or false where value is below
// the range's least number or above its most.
func New[T Integer, R Range[T]](value T) (Of[T, R], bool) {
	var r R
	least := r.Least()
	if value < least || value > r.Most() {
		return Of[T, R]{}, false
	}
	return Of[T, R]{offset: value - least}, true
}

// Get returns the number, which lies within the range.
func (o Of[T, R]) Get() T {
	var r R
	return r.Least() + o.offset
}
