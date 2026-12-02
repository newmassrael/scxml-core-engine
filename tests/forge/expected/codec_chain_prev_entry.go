// SCE-MAP: codec_chain_prev_entry:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_chain_prev_entry

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecChainPrevEntryAfterMarkerAfterMarker is the AfterMarker group of CodecChainPrevEntry where `after_marker` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecChainPrevEntryAfterMarkerAfterMarker struct {
	longValue uint16
}

// MakeCodecChainPrevEntryAfterMarkerAfterMarker returns the arm that holds each member it is handed.
func MakeCodecChainPrevEntryAfterMarkerAfterMarker(longValue uint16) CodecChainPrevEntryAfterMarkerAfterMarker {
	return CodecChainPrevEntryAfterMarkerAfterMarker{longValue: longValue}
}

// LongValue returns the member the arm presents as LongValue.
func (a CodecChainPrevEntryAfterMarkerAfterMarker) LongValue() uint16 {
	return a.longValue
}

func (CodecChainPrevEntryAfterMarkerAfterMarker) isCodecChainPrevEntryAfterMarker() {}

// CodecChainPrevEntryAfterMarkerNotAfterMarker is the AfterMarker group of CodecChainPrevEntry where `after_marker` does not hold (docs/adr/0065 §6 R4): the
// members present then.
type CodecChainPrevEntryAfterMarkerNotAfterMarker struct {
	shortValue uint8
}

// MakeCodecChainPrevEntryAfterMarkerNotAfterMarker returns the arm that holds each member it is handed.
func MakeCodecChainPrevEntryAfterMarkerNotAfterMarker(shortValue uint8) CodecChainPrevEntryAfterMarkerNotAfterMarker {
	return CodecChainPrevEntryAfterMarkerNotAfterMarker{shortValue: shortValue}
}

// ShortValue returns the member the arm presents as ShortValue.
func (a CodecChainPrevEntryAfterMarkerNotAfterMarker) ShortValue() uint8 {
	return a.shortValue
}

func (CodecChainPrevEntryAfterMarkerNotAfterMarker) isCodecChainPrevEntryAfterMarker() {}

// CodecChainPrevEntryAfterMarker is the AfterMarker group of CodecChainPrevEntry: the arm the value holds, each the
// members present while the gates hold its values (docs/adr/0065 §6 R4),
// one of CodecChainPrevEntryAfterMarkerAfterMarker, CodecChainPrevEntryAfterMarkerNotAfterMarker, which only this package declares.
type CodecChainPrevEntryAfterMarker interface {
	isCodecChainPrevEntryAfterMarker()
}

// CodecChainPrevEntrySource is what the encode of CodecChainPrevEntry reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecChainPrevEntry is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecChainPrevEntrySource interface {
	Header() uint8
	AfterMarker() CodecChainPrevEntryAfterMarker
	Tag() optional.Of[uint8]
}

// CodecChainPrevEntry represents the codec frame layout.
type CodecChainPrevEntry struct {
	header uint8
	tag optional.Of[uint8]
	afterMarker CodecChainPrevEntryAfterMarker
}

// MakeCodecChainPrevEntry returns the CodecChainPrevEntry that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecChainPrevEntry, or as its zero value, and is read through its methods.
func MakeCodecChainPrevEntry(header uint8, afterMarker CodecChainPrevEntryAfterMarker, tag optional.Of[uint8]) CodecChainPrevEntry {
	return CodecChainPrevEntry{header: header, afterMarker: afterMarker, tag: tag}
}

// Header returns the element the value presents as Header.
func (s *CodecChainPrevEntry) Header() uint8 {
	return s.header
}

// AfterMarker returns the element the value presents as AfterMarker.
func (s *CodecChainPrevEntry) AfterMarker() CodecChainPrevEntryAfterMarker {
	if s.afterMarker == nil {
		return CodecChainPrevEntryAfterMarkerAfterMarker{}
	}
	return s.afterMarker
}

// Tag returns the element the value presents as Tag.
func (s *CodecChainPrevEntry) Tag() optional.Of[uint8] {
	return s.tag
}

// CodecChainPrevEntryOverrides holds the one-bit flags of CodecChainPrevEntry a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecChainPrevEntry ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecChainPrevEntryOverrides struct {
	// HeaderZ is the `Z` flag of `header`, where a parent sets it.
	HeaderZ optional.Of[bool]
}

// EncodeSource writes any source of CodecChainPrevEntry into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecChainPrevEntrySource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecChainPrevEntryOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecChainPrevEntrySource, w codec.SceSink, overrides CodecChainPrevEntryOverrides) error {
	_rAfterMarker := src.AfterMarker()
	var _mLongValue optional.Of[uint16]
	var _mShortValue optional.Of[uint8]
	switch _g := _rAfterMarker.(type) {
	case CodecChainPrevEntryAfterMarkerAfterMarker:
		_mLongValue = optional.Some(_g.LongValue())
	case CodecChainPrevEntryAfterMarkerNotAfterMarker:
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
	if src.Tag().IsPresent() {
		if err := w.WriteBytes([]byte{byte(src.Tag().Proven())}); err != nil {
			return err
		}
	}
	return nil
}
// CodecChainPrevEntryInputAfterMarker returns the flag input `after_marker` a source of CodecChainPrevEntry says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecChainPrevEntryInputAfterMarker(src CodecChainPrevEntrySource) byte {
	_rAfterMarker := src.AfterMarker()
	var _iAfterMarker uint64
	switch _rAfterMarker.(type) {
	case CodecChainPrevEntryAfterMarkerAfterMarker:
		_iAfterMarker = 1
	}
	return byte(_iAfterMarker)
}

// CodecChainPrevEntryInputTagged returns the flag input `tagged` a source of CodecChainPrevEntry says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `tag`, 0 where it does not.
func CodecChainPrevEntryInputTagged(src CodecChainPrevEntrySource) byte {
	if src.Tag().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecChainPrevEntry decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecChainPrevEntry(cursor *codec.SceCursor, afterMarker byte, tagged byte) (*CodecChainPrevEntry, error) {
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
	if (afterMarker & 0x01) == 0 {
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
	if (afterMarker & 0x01) != 0 {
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
	var Tag optional.Of[uint8]
	if (tagged & 0x01) != 0 {
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		_v := raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
		Tag = optional.Some(_v)
	}
	var _gAfterMarker CodecChainPrevEntryAfterMarker
	if (afterMarker & 0x1) != 0 {
		_gAfterMarker = MakeCodecChainPrevEntryAfterMarkerAfterMarker(LongValue.Proven())
	} else {
		_gAfterMarker = MakeCodecChainPrevEntryAfterMarkerNotAfterMarker(ShortValue.Proven())
	}
	return &CodecChainPrevEntry{
		header: Header,
		tag: Tag,
		afterMarker: _gAfterMarker,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecChainPrevEntry) ExtId() uint8 {
	return uint8((s.header >> 0) & 0x0F)
}

func (s *CodecChainPrevEntry) SetExtId(v uint8) {
	const _shiftedMask uint8 = 0x0F << 0
	_val := (uint8(v) & 0x0F) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecChainPrevEntry) Z() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecChainPrevEntry) SetZ(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecChainPrevEntry into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecChainPrevEntry) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecChainPrevEntry) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 5)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
