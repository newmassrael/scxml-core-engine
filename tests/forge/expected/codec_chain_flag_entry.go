// SCE-MAP: codec_chain_flag_entry:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_chain_flag_entry

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecChainFlagEntryWideWide is the Wide group of CodecChainFlagEntry where `wide` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecChainFlagEntryWideWide struct {
	longValue uint16
}

// MakeCodecChainFlagEntryWideWide returns the arm that holds each member it is handed.
func MakeCodecChainFlagEntryWideWide(longValue uint16) CodecChainFlagEntryWideWide {
	return CodecChainFlagEntryWideWide{longValue: longValue}
}

// LongValue returns the member the arm presents as LongValue.
func (a CodecChainFlagEntryWideWide) LongValue() uint16 {
	return a.longValue
}

func (CodecChainFlagEntryWideWide) isCodecChainFlagEntryWide() {}

// CodecChainFlagEntryWideNotWide is the Wide group of CodecChainFlagEntry where `wide` does not hold (docs/adr/0065 §6 R4): the
// members present then.
type CodecChainFlagEntryWideNotWide struct {
	shortValue uint8
}

// MakeCodecChainFlagEntryWideNotWide returns the arm that holds each member it is handed.
func MakeCodecChainFlagEntryWideNotWide(shortValue uint8) CodecChainFlagEntryWideNotWide {
	return CodecChainFlagEntryWideNotWide{shortValue: shortValue}
}

// ShortValue returns the member the arm presents as ShortValue.
func (a CodecChainFlagEntryWideNotWide) ShortValue() uint8 {
	return a.shortValue
}

func (CodecChainFlagEntryWideNotWide) isCodecChainFlagEntryWide() {}

// CodecChainFlagEntryWide is the Wide group of CodecChainFlagEntry: the arm the value holds, each the
// members present while the gates hold its values (docs/adr/0065 §6 R4),
// one of CodecChainFlagEntryWideWide, CodecChainFlagEntryWideNotWide, which only this package declares.
type CodecChainFlagEntryWide interface {
	isCodecChainFlagEntryWide()
}

// CodecChainFlagEntrySource is what the encode of CodecChainFlagEntry reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecChainFlagEntry is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecChainFlagEntrySource interface {
	Header() uint8
	Wide() CodecChainFlagEntryWide
}

// CodecChainFlagEntry represents the codec frame layout.
type CodecChainFlagEntry struct {
	header uint8
	wide CodecChainFlagEntryWide
}

// MakeCodecChainFlagEntry returns the CodecChainFlagEntry that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecChainFlagEntry, or as its zero value, and is read through its methods.
func MakeCodecChainFlagEntry(header uint8, wide CodecChainFlagEntryWide) CodecChainFlagEntry {
	return CodecChainFlagEntry{header: header, wide: wide}
}

// Header returns the element the value presents as Header.
func (s *CodecChainFlagEntry) Header() uint8 {
	return s.header
}

// Wide returns the element the value presents as Wide.
func (s *CodecChainFlagEntry) Wide() CodecChainFlagEntryWide {
	if s.wide == nil {
		return CodecChainFlagEntryWideWide{}
	}
	return s.wide
}

// CodecChainFlagEntryOverrides holds the one-bit flags of CodecChainFlagEntry a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecChainFlagEntry ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecChainFlagEntryOverrides struct {
	// HeaderZ is the `Z` flag of `header`, where a parent sets it.
	HeaderZ optional.Of[bool]
}

// EncodeSource writes any source of CodecChainFlagEntry into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecChainFlagEntrySource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecChainFlagEntryOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecChainFlagEntrySource, w codec.SceSink, overrides CodecChainFlagEntryOverrides) error {
	_rWide := src.Wide()
	var _mLongValue optional.Of[uint16]
	var _mShortValue optional.Of[uint8]
	switch _g := _rWide.(type) {
	case CodecChainFlagEntryWideWide:
		_mLongValue = optional.Some(_g.LongValue())
	case CodecChainFlagEntryWideNotWide:
		_mShortValue = optional.Some(_g.ShortValue())
	}
	_cHeader := src.Header()
	if _o, ok := overrides.HeaderZ.Get(); ok {
		_cHeader &^= 0x80
		if _o {
			_cHeader |= 0x80
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	if _mShortValue.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mShortValue.Proven())}); err != nil {
			return err
		}
	}
	if _mLongValue.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mLongValue.Proven() >> 8 & 0xFF), byte(_mLongValue.Proven() & 0xFF)}); err != nil {
			return err
		}
	}
	return nil
}
// CodecChainFlagEntryInputWide returns the flag input `wide` a source of CodecChainFlagEntry says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecChainFlagEntryInputWide(src CodecChainFlagEntrySource) byte {
	_rWide := src.Wide()
	var _iWide uint64
	switch _rWide.(type) {
	case CodecChainFlagEntryWideWide:
		_iWide = 1
	}
	return byte(_iWide)
}


// DecodeCodecChainFlagEntry decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecChainFlagEntry(cursor *codec.SceCursor, wide byte) (*CodecChainFlagEntry, error) {
	// Streaming cursor decode (SSOT selection: `needs_streaming`).
	// The positional `raw[byte_off]` path is valid only when every
	// field's absolute offset is fixed at codegen time; this branch
	// handles every codec where it is not — present-if-gated fields
	// (runtime presence, held by the runtime's optional type), VLE / repeat / TLV-chain /
	// embed fields (runtime width), string fields (UTF-8 decode), and a
	// fixed field after a variable-length payload (offset depends on the
	// payload length). Each field reads its own bytes from the cursor and
	// advances past what it consumed. Per-field `is_repeat` /
	// `is_tlv_chain` / `is_embed` route to their dedicated helpers; every
	// other field flows through `present_if_decode_stmt`.
	var Header uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Header = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	var ShortValue optional.Of[uint8]
	if (wide & 0x01) == 0 {
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		_v := raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
		ShortValue = optional.Some(_v)
	}
	var LongValue optional.Of[uint16]
	if (wide & 0x01) != 0 {
		raw, err := cursor.PeekSlice(2)
		if err != nil {
			return nil, err
		}
		_v := uint16(raw[0])<<8 | uint16(raw[1])
		if err := cursor.Advance(2); err != nil {
			return nil, err
		}
		LongValue = optional.Some(_v)
	}
	var _gWide CodecChainFlagEntryWide
	if (wide & 0x1) != 0 {
		_gWide = MakeCodecChainFlagEntryWideWide(LongValue.Proven())
	} else {
		_gWide = MakeCodecChainFlagEntryWideNotWide(ShortValue.Proven())
	}
	return &CodecChainFlagEntry{
		header: Header,
		wide: _gWide,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecChainFlagEntry) Kind() uint8 {
	return uint8((s.header >> 0) & 0x0F)
}

func (s *CodecChainFlagEntry) SetKind(v uint8) {
	const _shiftedMask uint8 = 0x0F << 0
	_val := (uint8(v) & 0x0F) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecChainFlagEntry) Z() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecChainFlagEntry) SetZ(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecChainFlagEntry into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecChainFlagEntry) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecChainFlagEntry) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 4)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
