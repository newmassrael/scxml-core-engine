// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package codec

import (
	"bytes"
	"testing"
)

// A quic_varint_u<N> field is a QUIC variable-length integer (RFC 9000 §16,
// docs/adr/0198): a read takes every length and holds the value to its width,
// and a write takes the shortest length and refuses a value past 2^62 - 1.
// The vectors are RFC 9000 Appendix A.1's.

var quicVarintVectors = []struct {
	wire  []byte
	value uint64
}{
	{[]byte{0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C}, 151288809941952652},
	{[]byte{0x9D, 0x7F, 0x3E, 0x7D}, 494878333},
	{[]byte{0x7B, 0xBD}, 15293},
	{[]byte{0x25}, 37},
}

func TestQuicVarintU64ReadsEachRFCVector(t *testing.T) {
	for _, v := range quicVarintVectors {
		cursor := NewSceCursor(v.wire)
		got, err := cursor.ReadQuicVarintU64()
		if err != nil || got != v.value {
			t.Errorf("% x: got (%d, %v), want (%d, nil)", v.wire, got, err, v.value)
		}
		if cursor.Remaining() != 0 {
			t.Errorf("% x: %d byte(s) left unread", v.wire, cursor.Remaining())
		}
	}
}

func TestQuicVarintNarrowReadTakesAValueItHoldsAtEveryLength(t *testing.T) {
	c32 := NewSceCursor([]byte{0x9D, 0x7F, 0x3E, 0x7D})
	if got, err := c32.ReadQuicVarintU32(); err != nil || got != 494878333 {
		t.Errorf("u32 four bytes: got (%d, %v)", got, err)
	}
	c16 := NewSceCursor([]byte{0x7B, 0xBD})
	if got, err := c16.ReadQuicVarintU16(); err != nil || got != 15293 {
		t.Errorf("u16 two bytes: got (%d, %v)", got, err)
	}
	// RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read.
	padded := NewSceCursor([]byte{0x40, 0x25})
	if got, err := padded.ReadQuicVarintU8(); err != nil || got != 37 || padded.Remaining() != 0 {
		t.Errorf("u8 padded 37: got (%d, %v), %d left", got, err, padded.Remaining())
	}
	max8 := NewSceCursor([]byte{0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF})
	if got, err := max8.ReadQuicVarintU8(); err != nil || got != 255 {
		t.Errorf("u8 padded max: got (%d, %v)", got, err)
	}
}

func TestQuicVarintRefusesTheFirstValuePastItsWidth(t *testing.T) {
	c8 := NewSceCursor([]byte{0x41, 0x00})
	if _, err := c8.ReadQuicVarintU8(); err != ErrVLEWidthOverflow {
		t.Errorf("u8 256: err = %v, want ErrVLEWidthOverflow", err)
	}
	c16 := NewSceCursor([]byte{0x80, 0x01, 0x00, 0x00})
	if _, err := c16.ReadQuicVarintU16(); err != ErrVLEWidthOverflow {
		t.Errorf("u16 65536: err = %v, want ErrVLEWidthOverflow", err)
	}
	c32 := NewSceCursor([]byte{0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00})
	if _, err := c32.ReadQuicVarintU32(); err != ErrVLEWidthOverflow {
		t.Errorf("u32 2^32: err = %v, want ErrVLEWidthOverflow", err)
	}
}

func TestQuicVarintEveryPrefixNeedsMoreBytes(t *testing.T) {
	for _, v := range quicVarintVectors {
		for cut := 0; cut < len(v.wire); cut++ {
			cursor := NewSceCursor(v.wire[:cut])
			if _, err := cursor.ReadQuicVarintU64(); err != ErrNeedMoreBytes {
				t.Errorf("% x cut at %d: err = %v, want ErrNeedMoreBytes", v.wire, cut, err)
			}
			if cursor.Remaining() != cut {
				t.Errorf("% x cut at %d: the read took bytes", v.wire, cut)
			}
		}
	}
}

func TestQuicVarintWriteTakesTheShortestLength(t *testing.T) {
	for _, v := range quicVarintVectors {
		var out []byte
		if err := WriteQuicVarintU64(NewBytesSink(&out), v.value); err != nil || !bytes.Equal(out, v.wire) {
			t.Errorf("%d: wrote (% x, %v), want % x", v.value, out, err, v.wire)
		}
	}
	edges := []struct {
		value  uint64
		length int
	}{{63, 1}, {64, 2}, {16383, 2}, {16384, 4}, {1073741823, 4}, {1073741824, 8}}
	for _, e := range edges {
		var counted CountingSink
		if err := WriteQuicVarintU64(&counted, e.value); err != nil || counted.Position() != e.length {
			t.Errorf("%d: wrote %d byte(s) (%v), want %d", e.value, counted.Position(), err, e.length)
		}
	}
	var out8, out16, out32 []byte
	if err := WriteQuicVarintU8(NewBytesSink(&out8), 37); err != nil || !bytes.Equal(out8, []byte{0x25}) {
		t.Errorf("u8 37: wrote (% x, %v)", out8, err)
	}
	if err := WriteQuicVarintU16(NewBytesSink(&out16), 15293); err != nil || !bytes.Equal(out16, []byte{0x7B, 0xBD}) {
		t.Errorf("u16 15293: wrote (% x, %v)", out16, err)
	}
	if err := WriteQuicVarintU32(NewBytesSink(&out32), 494878333); err != nil ||
		!bytes.Equal(out32, []byte{0x9D, 0x7F, 0x3E, 0x7D}) {
		t.Errorf("u32 494878333: wrote (% x, %v)", out32, err)
	}
}

func TestQuicVarintU64WriteRefusesAValuePast62Bits(t *testing.T) {
	var out []byte
	if err := WriteQuicVarintU64(NewBytesSink(&out), QuicVarintMax); err != nil ||
		!bytes.Equal(out, []byte{0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF}) {
		t.Errorf("2^62 - 1: wrote (% x, %v)", out, err)
	}
	var refused []byte
	if err := WriteQuicVarintU64(NewBytesSink(&refused), QuicVarintMax+1); err != ErrVLEWidthOverflow {
		t.Errorf("2^62: err = %v, want ErrVLEWidthOverflow", err)
	}
	if len(refused) != 0 {
		t.Errorf("2^62: wrote % x, want nothing", refused)
	}
	if err := WriteQuicVarintU64(NewBytesSink(&refused), ^uint64(0)); err != ErrVLEWidthOverflow {
		t.Errorf("2^64 - 1: err = %v, want ErrVLEWidthOverflow", err)
	}
}

func TestQuicVarintWriteWithNoRoomWritesNothing(t *testing.T) {
	sink := NewBoundedSink(make([]byte, 3))
	if err := WriteQuicVarintU32(sink, 494878333); err != ErrBufferOverflow {
		t.Errorf("four bytes in three: err = %v, want ErrBufferOverflow", err)
	}
	if sink.Position() != 0 {
		t.Errorf("four bytes in three: wrote %d byte(s), want none", sink.Position())
	}
}
