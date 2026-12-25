// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

// Package codec ships the cursor + typed error contract for code
// generated from sce:kind="codec" SCXML documents. Mirrors the Rust
// reference at backends/rust/forge-runtime/src/codec.rs. RFC §synth-5-B
// pins a per-language cursor + need-more-bytes contract on decode so
// a truncated input never aborts.
//
// The cursor ships PeekSlice / Advance / Remaining plus the ReadVLE*
// readers. Other streaming readers (e.g. a dedicated ReadU8 / ReadTag)
// are not provided until a consumer needs them.
package codec

import "errors"

// ErrNeedMoreBytes is returned by Decode when the cursor's remaining
// buffer is shorter than the codec's declared minimum frame. Caller
// should resume after appending more bytes.
//
// The variant primitive intentionally does NOT need a typed
// ErrUnknownVariantTag — RFC §synth-5-B requires <sce:default> when arms
// don't exhaust the tag domain (build-time
// codec/variant-arm-unreachable otherwise), so the default arm catches
// every unmatched tag at runtime.
//
var ErrNeedMoreBytes = errors.New("sce/codec: need more bytes")

// ErrVLEWidthOverflow is returned when a vle_u<N> field's continuation
// chain implies a value wider than the declared type. RFC §synth-5-B
// `codec/vle-width-overflow`.
var ErrVLEWidthOverflow = errors.New("sce/codec: vle width overflow")

// ErrInvalidUTF8 is returned by Decode when a sce:type="string" field's
// length-prefixed payload is not well-formed UTF-8 (RFC §synth-5-B).
// Forge-fail-fast contract — zenoh-pico itself aliases the
// bytes without validating, but SCE-side codecs reject malformed text
// early so downstream procedures never see a malformed string.
var ErrInvalidUTF8 = errors.New("sce/codec: invalid utf-8")

// ErrBufferOverflow is returned by Encode when a write would exceed
// the destination sink's remaining capacity (RFC §synth-5-B). Only
// bounded sinks (BoundedSink wrapping a caller-owned `[]byte` +
// fixed cap) can return this; the growable BytesSink (wrapping
// `*[]byte`) is effectively infallible.
var ErrBufferOverflow = errors.New("sce/codec: buffer overflow")

// ErrPresentIfMismatch is returned by Encode when a field gated by a
// `sce:present-if` the codec cannot derive (a chain-membership test, a flag
// input the caller gives, a disjunction, a flag wider than one bit) was given
// while the predicate says it does not belong on the wire, or left out while
// it does. The predicate and the field contradict each other; Encode refuses
// before writing the first byte, so the sink is untouched.
var ErrPresentIfMismatch = errors.New("sce/codec: present-if mismatch")

// ErrInconsistentSource is returned by the encode of a codec printed from its
// plan when two things a value says of one number disagree: two byte strings
// that share one length field and differ in length, or a length the value
// states beside the content it measures that is not that content's length
// (docs/adr/0065 §2). No frame says both, so the encode refuses before
// writing the first byte and the sink is untouched. Mirrors the Rust
// runtime's `CodecError::InconsistentSource`.
var ErrInconsistentSource = errors.New("sce/codec: inconsistent source")

// ErrUndeclaredEnumValue is returned by Decode when an enum-typed field
// carried a value its declared set does not hold. sce:strict-variants=
// "true" (the default) closes the set, so a carrier value outside it is
// not a value of that type and the frame does not decode. An open set
// carries every value of its carrier and never returns this.
var ErrUndeclaredEnumValue = errors.New("sce/codec: undeclared enum value")

// ErrLengthOutOfRange is returned when a length is outside the bound it must
// respect. Decode returns it for a byte string's or a text's length outside
// its field's bound, the declared sce:max-size intersected with what its
// length field can say after its sce:length-arith (docs/adr/0077 §1), judged
// before the frame's own length so such a frame is refused and never waited
// on. The typed read of a generated broadcast log returns it for an entry
// whose stored length exceeds the element's largest encoded size: such a
// length is not one the log wrote. Either way it is refused before any slice
// is cut by it. Mirrors the Rust runtime's `CodecError::LengthOutOfRange`.
var ErrLengthOutOfRange = errors.New("sce/codec: length out of range")

// ErrTooManyElements is returned by Decode for a list whose count is past its
// declared max-count, or whose entries, read to the end of the frame, pass
// it; the entry past the bound is refused before it is read
// (docs/adr/0077 §2). Mirrors the Rust runtime's
// `CodecError::TooManyElements`.
var ErrTooManyElements = errors.New("sce/codec: too many elements")

// ErrCapacityExceeded names a value inside its field's bound and past the
// capacity a deployment gave the container that stores it (docs/adr/0077 §7).
// A Go slice grows, so no decode of this runtime returns it: it is declared so
// that every runtime holds one vocabulary of the kinds a decode is refused
// with (docs/adr/0099, amendment of 2026-11-16), as the Rust
// `CodecError::CapacityExceeded` and the C `SCE_FORGE_CODEC_CAPACITY_EXCEEDED`
// that do return it.
var ErrCapacityExceeded = errors.New("sce/codec: capacity exceeded")

// ErrVariantArmNotBuilt names a frame whose variant tag selects an arm the
// document declares under a build feature the build left out
// (docs/adr/0072). A Go codec keeps every arm in every build, so no decode of
// this runtime returns it: it is declared for the one vocabulary, as
// ErrCapacityExceeded is.
var ErrVariantArmNotBuilt = errors.New("sce/codec: variant arm not built")

// ErrFixedValueMismatch is returned by a decode whose frame holds another
// value than the one its codec's document fixes, whole in a field (sce:fixed)
// or in a flag of a carrier (fixed): it is not a frame of the codec
// (docs/adr/0100 §3). The encode writes the value from the declaration
// whatever its source presents, so no value of the codec encodes to such a
// frame, and the value holds no field of a field fixed whole. Mirrors the
// typed CodecError::FixedValueMismatch of Rust.
var ErrFixedValueMismatch = errors.New("sce/codec: fixed value mismatch")

// ErrChainEntryRefused is returned by a participant's read whose admission
// refused an entry of a chain that states which entries it admits
// (docs/adr/0229); the read names the entry in the RefusedEntry its caller
// handed it. Mirrors SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED of C and the typed
// CodecError::ChainEntryRefused of Rust.
var ErrChainEntryRefused = errors.New("sce/codec: chain entry refused")

// ErrReadToEndNotLast is returned by the encode of a codec printed from its
// plan when a body or an entry it holds reads to the end of the frame where
// another read follows it in the value (docs/adr/0102, amendment of
// 2026-12-22): the decode of such a frame would read another value, or none,
// so the encode refuses before it writes the first byte. Mirrors the typed
// CodecError::ReadToEndNotLast of Rust.
var ErrReadToEndNotLast = errors.New("sce/codec: read to the end not last")

// ErrValueOutOfRange is returned by the encode of a codec printed from its plan
// when the value holds a number that the bits of its field do not, the field
// having fewer of them than its type (sce:bit-size below the width of
// sce:type, docs/adr/0095, amendment of 2026-12-25): the low bits of it are
// another number, so no frame carries it and the encode refuses before it
// writes the first byte. A decode reads exactly those bits, so none returns
// it. Mirrors the typed CodecError::ValueOutOfRange of Rust.
var ErrValueOutOfRange = errors.New("sce/codec: value out of range")

// SceCursor is a read-only cursor over a borrowed input slice. Decode
// bodies use PeekSlice to bounds-check + read fixed-offset bytes
// positionally, then Advance after the construction succeeds.
//
// A cursor carries the admission of a participant's read (docs/adr/0229), nil
// for an observer's, which a codec's Decode<Codec>Admitting sets for the one
// read; a cursor over a part of the frame a decode reads is made by Part and
// carries the same.
type SceCursor struct {
	buf       []byte
	pos       int
	admission *Admission
}

// NewSceCursor wraps buf with cursor position 0, the cursor of an observer's
// read.
func NewSceCursor(buf []byte) SceCursor {
	return SceCursor{buf: buf, pos: 0}
}

// Part answers a cursor over buf, a part of this cursor's frame a decode reads
// by itself (an embedded body bounded by a length), that carries this
// cursor's admission.
func (c *SceCursor) Part(buf []byte) SceCursor {
	return SceCursor{buf: buf, pos: 0, admission: c.admission}
}

// Position answers how many bytes of its frame the cursor has read.
func (c *SceCursor) Position() int {
	return c.pos
}

// Admission answers the admission of a participant's read, nil for an
// observer's.
func (c *SceCursor) Admission() *Admission {
	return c.admission
}

// SetAdmission makes the read of this cursor a participant's judged by
// admission, or an observer's where it is nil.
func (c *SceCursor) SetAdmission(admission *Admission) {
	c.admission = admission
}

// Remaining returns the number of bytes from the current position to
// the end of the input.
func (c *SceCursor) Remaining() int {
	return len(c.buf) - c.pos
}

// EntriesBacked returns the most entries a list that claims count can hold
// in what is left of the frame, for its decode to reserve. An entry takes a
// byte at least, so what a decode reserves answers to the frame's own length
// and never to a number the frame only states (docs/adr/0077 §7). A list
// that is really longer grows as its entries are read.
func (c *SceCursor) EntriesBacked(count uint64) int {
	left := c.Remaining()
	if count < uint64(left) {
		return int(count)
	}
	return left
}

// PeekSlice borrows the next n bytes without advancing the cursor.
// Returns ErrNeedMoreBytes when the cursor's tail is shorter than n.
func (c *SceCursor) PeekSlice(n int) ([]byte, error) {
	if c.Remaining() < n {
		return nil, ErrNeedMoreBytes
	}
	return c.buf[c.pos : c.pos+n], nil
}

// Advance moves the cursor n bytes forward. Returns ErrNeedMoreBytes if
// n would overrun the buffer.
func (c *SceCursor) Advance(n int) error {
	if c.Remaining() < n {
		return ErrNeedMoreBytes
	}
	c.pos += n
	return nil
}

// zintFlaggedBytes is the bytes of a ZInt that carry a continuation flag:
// a chain of this many flagged bytes ends with a ninth that holds a full 8
// data bits, so no ZInt is longer than nine bytes, whatever the width of
// the field that reads it (Appendix B of the protocol-synthesis RFC).
const zintFlaggedBytes = 8

// readZInt reads one ZInt, the canonical Zenoh variable-length integer, as
// zenoh and zenoh-pico read every one of them: an unsigned 64-bit value,
// LSB-first, in at most nine bytes. Each of the first eight carries 7 data
// bits in its low 7 and a continuation flag in bit 7; a ninth carries a
// full 8 data bits and has no flag, so bit 63 rides in its high bit and no
// chain is longer. A chain the buffer ends inside is ErrNeedMoreBytes.
func (c *SceCursor) readZInt() (uint64, error) {
	var value uint64
	for group := 0; group < zintFlaggedBytes; group++ {
		if c.Remaining() < 1 {
			return 0, ErrNeedMoreBytes
		}
		b := c.buf[c.pos]
		c.pos++
		value |= uint64(b&0x7F) << (7 * group)
		if (b & 0x80) == 0 {
			return value, nil
		}
	}
	if c.Remaining() < 1 {
		return 0, ErrNeedMoreBytes
	}
	last := c.buf[c.pos]
	c.pos++
	return value | uint64(last)<<(7*zintFlaggedBytes), nil
}

// readVLEInner reads a vle_u<N> field of maxBits width: one ZInt
// (readZInt, RFC §synth-5-B Appendix B), whatever the width, and then the
// value held to the width.
// The wire of every width is the same ZInt64, and the type bounds the
// value and not the encoding: a narrow field accepts every encoding of a
// value it holds, the padded ones included, as upstream Zenoh does, and
// refuses a value past 2^maxBits - 1 with ErrVLEWidthOverflow, never a
// longer encoding.
func (c *SceCursor) readVLEInner(maxBits uint32) (uint64, error) {
	value, err := c.readZInt()
	if err != nil {
		return 0, err
	}
	if maxBits < 64 && value>>maxBits != 0 {
		return 0, ErrVLEWidthOverflow
	}
	return value, nil
}

// ReadVLEU16 reads a vle_u16 field: a ZInt of 1-9 wire bytes whose value
// is at most math.MaxUint16.
func (c *SceCursor) ReadVLEU16() (uint16, error) {
	v, err := c.readVLEInner(16)
	return uint16(v), err
}

// ReadVLEU32 reads a vle_u32 field: a ZInt of 1-9 wire bytes whose value
// is at most math.MaxUint32.
func (c *SceCursor) ReadVLEU32() (uint32, error) {
	v, err := c.readVLEInner(32)
	return uint32(v), err
}

// ReadVLEU64 reads a vle_u64 field: a ZInt of 1-9 wire bytes.
func (c *SceCursor) ReadVLEU64() (uint64, error) {
	return c.readVLEInner(64)
}

// QuicVarintMax is the largest value a QUIC variable-length integer holds,
// 2^62 - 1 (RFC 9000 §16, docs/adr/0198).
const QuicVarintMax uint64 = 0x3FFFFFFFFFFFFFFF

// readQuicVarintInner reads a quic_varint_u<N> field of maxBits width: one
// QUIC variable-length integer (RFC 9000 §16, docs/adr/0198), whose first
// byte's two highest bits name a length of 1, 2, 4 or 8 bytes and whose
// remaining bits hold the value, most significant first, and then the value
// held to the width. Every length is read, a longer one than the value needs
// included. An integer the buffer ends inside is ErrNeedMoreBytes and the
// cursor stays where it was; a value past 2^maxBits - 1 is
// ErrVLEWidthOverflow, the cursor past the integer.
func (c *SceCursor) readQuicVarintInner(maxBits uint32) (uint64, error) {
	if c.Remaining() < 1 {
		return 0, ErrNeedMoreBytes
	}
	length := 1 << (c.buf[c.pos] >> 6)
	if c.Remaining() < length {
		return 0, ErrNeedMoreBytes
	}
	value := uint64(c.buf[c.pos] & 0x3F)
	for i := 1; i < length; i++ {
		value = value<<8 | uint64(c.buf[c.pos+i])
	}
	c.pos += length
	if maxBits < 64 && value>>maxBits != 0 {
		return 0, ErrVLEWidthOverflow
	}
	return value, nil
}

// ReadQuicVarintU8 reads a quic_varint_u8 field: a QUIC integer of 1-8 wire
// bytes whose value is at most math.MaxUint8.
func (c *SceCursor) ReadQuicVarintU8() (uint8, error) {
	v, err := c.readQuicVarintInner(8)
	return uint8(v), err
}

// ReadQuicVarintU16 reads a quic_varint_u16 field: a QUIC integer of 1-8
// wire bytes whose value is at most math.MaxUint16.
func (c *SceCursor) ReadQuicVarintU16() (uint16, error) {
	v, err := c.readQuicVarintInner(16)
	return uint16(v), err
}

// ReadQuicVarintU32 reads a quic_varint_u32 field: a QUIC integer of 1-8
// wire bytes whose value is at most math.MaxUint32.
func (c *SceCursor) ReadQuicVarintU32() (uint32, error) {
	v, err := c.readQuicVarintInner(32)
	return uint32(v), err
}

// ReadQuicVarintU64 reads a quic_varint_u64 field: a QUIC integer of 1-8
// wire bytes, at most QuicVarintMax.
func (c *SceCursor) ReadQuicVarintU64() (uint64, error) {
	return c.readQuicVarintInner(64)
}

// writeVLEInner appends value to w as a base-128 VLE of maxBits payload
// width. The write-side counterpart of (*SceCursor).readVLEInner:
// leading bytes carry 7 data bits + a continuation flag; the final byte
// (after at most VLE_LEN-1 continuation bytes) carries a full 8 data
// bits with no flag, so a u64 caps at 9 bytes — canonical Zenoh ZInt
// (RFC §synth-5-B Appendix B). VLE_LEN = ceil((maxBits-1)/7). The sink
// is an interface (no concrete cursor to hang a method on), so the VLE
// writers are package functions over it, mirroring the ReadVLE* methods.
func writeVLEInner(w SceSink, value uint64, maxBits uint32) error {
	contMax := (maxBits-1+6)/7 - 1
	v := value
	var n uint32
	for v >= 0x80 && n < contMax {
		if err := w.WriteBytes([]byte{byte(v&0x7F) | 0x80}); err != nil {
			return err
		}
		v >>= 7
		n++
	}
	return w.WriteBytes([]byte{byte(v)})
}

// WriteVLEU16 appends a vle_u16 field (1-3 wire bytes).
func WriteVLEU16(w SceSink, v uint16) error { return writeVLEInner(w, uint64(v), 16) }

// WriteVLEU32 appends a vle_u32 field (1-5 wire bytes).
func WriteVLEU32(w SceSink, v uint32) error { return writeVLEInner(w, uint64(v), 32) }

// WriteVLEU64 appends a vle_u64 field (1-9 wire bytes). Canonical Zenoh ZInt.
func WriteVLEU64(w SceSink, v uint64) error { return writeVLEInner(w, v, 64) }

// writeQuicVarintInner appends value to w as a QUIC variable-length integer
// of the shortest length that holds it: one byte below 2^6, two below 2^14,
// four below 2^30, eight from there (RFC 9000 §16, docs/adr/0198). The
// write-side counterpart of (*SceCursor).readQuicVarintInner. A value past
// QuicVarintMax has no encoding and is ErrVLEWidthOverflow, writing nothing;
// the integer is handed to the sink in one write.
func writeQuicVarintInner(w SceSink, value uint64) error {
	if value > QuicVarintMax {
		return ErrVLEWidthOverflow
	}
	length, prefix := 8, byte(0xC0)
	switch {
	case value < 1<<6:
		length, prefix = 1, 0x00
	case value < 1<<14:
		length, prefix = 2, 0x40
	case value < 1<<30:
		length, prefix = 4, 0x80
	}
	buf := make([]byte, length)
	for i := 0; i < length; i++ {
		buf[i] = byte(value >> (8 * uint(length-1-i)))
	}
	buf[0] |= prefix
	return w.WriteBytes(buf)
}

// WriteQuicVarintU8 appends a quic_varint_u8 field (1-2 wire bytes).
func WriteQuicVarintU8(w SceSink, v uint8) error { return writeQuicVarintInner(w, uint64(v)) }

// WriteQuicVarintU16 appends a quic_varint_u16 field (1-4 wire bytes).
func WriteQuicVarintU16(w SceSink, v uint16) error { return writeQuicVarintInner(w, uint64(v)) }

// WriteQuicVarintU32 appends a quic_varint_u32 field (1-8 wire bytes).
func WriteQuicVarintU32(w SceSink, v uint32) error { return writeQuicVarintInner(w, uint64(v)) }

// WriteQuicVarintU64 appends a quic_varint_u64 field (1-8 wire bytes), and
// refuses a value past QuicVarintMax with ErrVLEWidthOverflow.
func WriteQuicVarintU64(w SceSink, v uint64) error { return writeQuicVarintInner(w, v) }

// ── Write-side sink ──────────────────────────────────────────────

// SceSink is the write-side cursor for codec emit. Generated `Encode`
// bodies accept it by interface so callers own the destination storage
// (a `*[]byte` for growable sinks, a `[]byte` + capacity for bounded
// sinks). The return contract mirrors the decode-side `error` shape:
// `nil` on success, an `error` (typically `ErrBufferOverflow`) on
// failure. Generated bodies propagate via `if err := ...; err != nil
// { return err }`.
type SceSink interface {
	// WriteBytes appends data to the underlying storage. Bounded
	// sinks return ErrBufferOverflow when the destination has
	// insufficient remaining capacity; growable sinks return nil.
	WriteBytes(data []byte) error

	// Position returns bytes written by this sink instance since
	// construction. Used by codec emit for offset-aware writes
	// (DMA-aligned field padding, length-prefix back-patching).
	Position() int
}

// BytesSink is a growable sink backed by a caller-owned `*[]byte`.
// Writes append to the pointed slice; WriteBytes always returns nil.
// Natural sink behind `EncodeToBytes` facades and coalesced-send
// paths that pack multiple frames into one buffer.
type BytesSink struct {
	dst      *[]byte
	startLen int
}

// NewBytesSink wraps dst for append-only writes. Records the slice's
// current length so Position() returns the bytes written by this
// sink instance (delta) — codec emit positional math stays consistent
// when the destination is shared with a coalesced-send prefix.
func NewBytesSink(dst *[]byte) *BytesSink {
	return &BytesSink{dst: dst, startLen: len(*dst)}
}

// WriteBytes appends data to the destination slice. Infallible —
// always returns nil.
func (s *BytesSink) WriteBytes(data []byte) error {
	if len(data) == 0 {
		return nil
	}
	*s.dst = append(*s.dst, data...)
	return nil
}

// Position returns the bytes written since construction.
func (s *BytesSink) Position() int {
	return len(*s.dst) - s.startLen
}

// BoundedSink is a bounded sink backed by a caller-owned `[]byte` +
// position cursor. Returns ErrBufferOverflow when a write would
// exceed the slice's capacity. Natural sink for fixed-frame /
// DMA-aligned call sites.
type BoundedSink struct {
	buf      []byte
	pos      int
	startPos int
}

// NewBoundedSink wraps buf with write position 0. The caller owns the
// storage; the sink does not extend or free it.
func NewBoundedSink(buf []byte) *BoundedSink {
	return &BoundedSink{buf: buf, pos: 0, startPos: 0}
}

// WriteBytes appends data to the bounded slice; returns ErrBufferOverflow
// when len(data) > Remaining().
func (s *BoundedSink) WriteBytes(data []byte) error {
	n := len(data)
	if n == 0 {
		return nil
	}
	if len(s.buf)-s.pos < n {
		return ErrBufferOverflow
	}
	copy(s.buf[s.pos:s.pos+n], data)
	s.pos += n
	return nil
}

// Position returns the bytes written since construction.
func (s *BoundedSink) Position() int {
	return s.pos - s.startPos
}

// Remaining returns the bytes left in the bounded slice.
func (s *BoundedSink) Remaining() int {
	return len(s.buf) - s.pos
}

// Written returns the slice prefix containing the bytes written by
// this sink (excluding any prefix that was present at construction).
func (s *BoundedSink) Written() []byte {
	return s.buf[s.startPos:s.pos]
}

// CountingSink keeps no byte and counts each one written. An encode run over
// it says how many bytes the frame of a value is, which a length that counts
// an embedded body is derived from, and whether the encode refuses the value,
// before a byte reaches the sink the frame is written to (docs/adr/0058 §3).
// Its zero value is a sink that has counted nothing; WriteBytes never fails.
type CountingSink struct {
	n int
}

// WriteBytes counts data and keeps none of it.
func (s *CountingSink) WriteBytes(data []byte) error {
	s.n += len(data)
	return nil
}

// Position returns the bytes counted since the sink was made.
func (s *CountingSink) Position() int {
	return s.n
}
