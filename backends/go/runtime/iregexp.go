// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"fmt"
	"strings"

	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

// A regular expression supplied at run time, checked where it enters
// (docs/adr/0149, D3).
//
// A value of regexp[N] is a text of at most N UTF-8 bytes that is an I-Regexp
// (RFC 9485) whose Thompson automaton has at most the build's regexp_nfa_states
// states. The automaton is counted from the text alone, without being built:
// one state per character, dot or class, one split per alternative, ?, * and +,
// every counted repetition expanded, and one accepting state. A class is one
// state whatever its ranges, so the check reads no Unicode data, and a value
// made under one Unicode version is one under every later one.
//
// The reading and the count are sce-rust-regexp's check (backends/rust/regexp),
// the one every runtime's reader is held to by
// tests/json_text/payload_refusal.json. Matching a text against a value is the
// Rust lane's (docs/adr/0149, D6); this lane holds, receives, sends and saves
// one.

// iregexpCeiling is where a count stops: past every bound a build names, so a
// count that reaches it is past the bound whatever its exact value.
const iregexpCeiling uint64 = 1 << 62

// iregexpCategories are the General Category values and groups RFC 9485's
// IsCategory names: each group's letter, and the second letters of its values.
var iregexpCategories = map[rune]string{
	'L': "lmotu", 'M': "cen", 'N': "dlo", 'P': "cdefios", 'Z': "lps", 'S': "ckmo", 'C': "cfno",
}

// iregexpSingle are the characters a SingleCharEsc names after its backslash.
const iregexpSingle = "()*+-.?[\\]^{|}nrt"

func iregexpAdd(a, b uint64) uint64 {
	if a+b < iregexpCeiling {
		return a + b
	}
	return iregexpCeiling
}

func iregexpTimes(a, b uint64) uint64 {
	if a == 0 || b == 0 {
		return 0
	}
	if a > iregexpCeiling/b {
		return iregexpCeiling
	}
	return iregexpAdd(a*b, 0)
}

// iregexpStop is where RFC 9485's grammar stops, as the code point it stands
// at.
type iregexpStop struct{ at int }

// iregexpGroup is one group while it is open: the states of its alternatives
// read so far, and of the branch being read.
type iregexpGroup struct {
	hasAlternatives bool
	alternatives    uint64
	branch          uint64
}

func (g *iregexpGroup) alternative() {
	g.alternatives = g.close()
	g.hasAlternatives = true
	g.branch = 0
}

func (g *iregexpGroup) close() uint64 {
	if g.hasAlternatives {
		return iregexpAdd(iregexpAdd(g.alternatives, g.branch), 1)
	}
	return g.branch
}

// iregexpReader reads a text's code points, a stop raised as a panic of
// iregexpStop that IRegexpStates recovers.
type iregexpReader struct {
	points []rune
	at     int
}

// peek is the code point ahead past the one the reading stands at, and
// whether the text has one there.
func (r *iregexpReader) peek(ahead int) (rune, bool) {
	if r.at+ahead < len(r.points) {
		return r.points[r.at+ahead], true
	}
	return 0, false
}

func (r *iregexpReader) is(ahead int, want rune) bool {
	c, ok := r.peek(ahead)
	return ok && c == want
}

// stop ends the reading where the grammar stops, at the code point at.
func (r *iregexpReader) stop(at int) {
	panic(iregexpStop{at: at})
}

func (r *iregexpReader) expect(want rune) {
	if !r.is(0, want) {
		r.stop(r.at)
	}
	r.at++
}

// single reads a SingleCharEsc, from the character after its backslash.
func (r *iregexpReader) single() rune {
	c, ok := r.peek(0)
	if !ok || !strings.ContainsRune(iregexpSingle, c) {
		r.stop(r.at)
	}
	r.at++
	switch c {
	case 'n':
		return '\n'
	case 'r':
		return '\r'
	case 't':
		return '\t'
	}
	return c
}

// category reads a catEsc or complEsc, from its p or P.
func (r *iregexpReader) category() {
	r.at++
	r.expect('{')
	major, ok := r.peek(0)
	minors, named := iregexpCategories[major]
	if !ok || !named {
		r.stop(r.at)
	}
	r.at++
	if !r.is(0, '}') {
		minor, ok := r.peek(0)
		if !ok || !strings.ContainsRune(minors, minor) {
			r.stop(r.at)
		}
		r.at++
	}
	r.expect('}')
}

// escape reads an escape outside a class, from its backslash.
func (r *iregexpReader) escape() {
	r.at++
	if r.is(0, 'p') || r.is(0, 'P') {
		r.category()
		return
	}
	r.single()
}

// classChar reads a CCchar: any character but [, ], - and the backslash, or a
// SingleCharEsc.
func (r *iregexpReader) classChar() rune {
	c, ok := r.peek(0)
	if !ok || c == '[' || c == ']' || c == '-' {
		r.stop(r.at)
	}
	r.at++
	if c == '\\' {
		return r.single()
	}
	return c
}

// classExpr reads a charClassExpr, from its [ to its ].
func (r *iregexpReader) classExpr() {
	r.at++
	if r.is(0, '^') {
		r.at++
	}
	items := 0
	if r.is(0, '-') {
		r.at++
		items++
	}
	for {
		from := r.at
		switch {
		case r.is(0, ']'):
			if items == 0 {
				r.stop(from)
			}
			r.at++
			return
		case r.is(0, '-'):
			// A hyphen that ends no range stands last.
			r.at++
			if !r.is(0, ']') {
				r.stop(r.at)
			}
		case r.is(0, '\\') && (r.is(1, 'p') || r.is(1, 'P')):
			r.at++
			r.category()
			items++
		default:
			first := r.classChar()
			if next, ok := r.peek(1); r.is(0, '-') && ok && next != ']' {
				r.at++
				if last := r.classChar(); last < first {
					r.stop(from)
				}
			}
			items++
		}
	}
}

// count reads a QuantExact: its value, held at iregexpCeiling past it, and its
// digits past any leading zero.
func (r *iregexpReader) count() (uint64, string) {
	from := r.at
	var value uint64
	var digits strings.Builder
	for {
		c, ok := r.peek(0)
		if !ok || c < '0' || c > '9' {
			break
		}
		value = iregexpAdd(iregexpTimes(value, 10), uint64(c-'0'))
		if digits.Len() > 0 || c != '0' {
			digits.WriteRune(c)
		}
		r.at++
	}
	if r.at == from {
		r.stop(r.at)
	}
	return value, digits.String()
}

// piece reads the quantifier after an atom of atom states, and answers the
// states of the piece.
func (r *iregexpReader) piece(atom uint64) uint64 {
	from := r.at
	c, ok := r.peek(0)
	if !ok {
		return atom
	}
	if c == '*' || c == '+' || c == '?' {
		r.at++
		if atom == 0 {
			return 0
		}
		return iregexpAdd(atom, 1)
	}
	if c != '{' {
		return atom
	}
	r.at++
	low, lowDigits := r.count()
	high, highDigits := low, lowDigits
	bounded := true
	if r.is(0, ',') {
		r.at++
		if r.is(0, '}') {
			bounded = false
		} else {
			high, highDigits = r.count()
		}
	}
	r.expect('}')
	if bounded && (len(highDigits) < len(lowDigits) || (len(highDigits) == len(lowDigits) && highDigits < lowDigits)) {
		r.stop(from)
	}
	if atom == 0 {
		return 0
	}
	// Expanded: the least count of copies, then one optional copy for each
	// more up to the most, or one split that repeats the last copy where there
	// is no most.
	copies := high
	splits := uint64(1)
	if bounded {
		splits = high - low
	} else {
		copies = max(low, 1)
	}
	if copies == 0 {
		return 0
	}
	return iregexpAdd(iregexpTimes(copies, atom), splits)
}

// IRegexpStates reads text by RFC 9485's grammar (section 3) and counts the
// states of its Thompson automaton, its accepting state among them: the count
// and -1, or 0 and the byte of the text where the grammar stops. A group is a
// frame of an explicit stack, not a call.
func IRegexpStates(text string) (states uint64, stop int) {
	starts := make([]int, 0, len(text)+1)
	reader := &iregexpReader{points: make([]rune, 0, len(text))}
	for at, c := range text {
		starts = append(starts, at)
		reader.points = append(reader.points, c)
	}
	starts = append(starts, len(text))
	defer func() {
		if raised := recover(); raised != nil {
			stopped, ok := raised.(iregexpStop)
			if !ok {
				panic(raised)
			}
			states, stop = 0, starts[stopped.at]
		}
	}()
	var frames []iregexpGroup
	group := iregexpGroup{}
	for reader.at < len(reader.points) {
		c := reader.points[reader.at]
		var atom uint64 = 1
		switch {
		case c == '|':
			reader.at++
			group.alternative()
			continue
		case c == '(':
			reader.at++
			frames = append(frames, group)
			group = iregexpGroup{}
			continue
		case c == ')':
			if len(frames) == 0 {
				reader.stop(reader.at)
			}
			reader.at++
			atom = group.close()
			group = frames[len(frames)-1]
			frames = frames[:len(frames)-1]
		case strings.ContainsRune("*+?{]}", c):
			reader.stop(reader.at)
		case c == '[':
			reader.classExpr()
		case c == '\\':
			reader.escape()
		default:
			reader.at++
		}
		group.branch = iregexpAdd(group.branch, reader.piece(atom))
	}
	if len(frames) > 0 {
		reader.stop(reader.at)
	}
	return iregexpAdd(group.close(), 1), -1
}

// MadeRegexp is regexp(t) (docs/adr/0149, D3): text made a value of regexp[N]
// held to states, the build's regexp_nfa_states, or why it is none, by the
// check a decode of a field of the type runs, so a value is made exactly where a
// delivery of the same text is read. A text that is no I-Regexp fails
// invalid-regexp, and one past states fails regexp-too-large; a statement takes
// the failure as it takes a may-fail call's (scealgorithm.Take).
func MadeRegexp(text string, states int) (string, error) {
	if _, code, _ := regexpRefusal(text, states); code != 0 {
		if code == RefusalRegexpTooLarge {
			return "", scealgorithm.RegexpTooLarge
		}
		return "", scealgorithm.InvalidRegexp
	}
	return text, nil
}

// regexpRefusal is why value is no regular expression whose automaton has at
// most states states, as a refusal says it after the value's path, with its
// code and whether it names states as its bound; "" for a value that is one.
func regexpRefusal(value string, states int) (string, RefusalCode, bool) {
	count, stop := IRegexpStates(value)
	if stop >= 0 {
		return fmt.Sprintf("is no I-Regexp (RFC 9485): its grammar stops at byte %d", stop), RefusalInvalidRegexp, false
	}
	if states < 0 || count > uint64(states) {
		return fmt.Sprintf("is a regular expression of %d states, past the %d its type holds", count, states),
			RefusalRegexpTooLarge, true
	}
	return "", 0, false
}
