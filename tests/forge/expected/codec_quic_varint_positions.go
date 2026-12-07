// SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_quic_varint_positions

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_repeat_elem"
	"example.com/sce-forge/codec_variant_session_open"
	"example.com/sce-forge/codec_variant_session_close"
)

// CodecQuicVarintPositionsPayloadBound is the bound of the payload element of CodecQuicVarintPositions: 0 to 100 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecQuicVarintPositionsPayloadBound struct{}

// Least is the fewest bytes the element holds.
func (CodecQuicVarintPositionsPayloadBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecQuicVarintPositionsPayloadBound) Most() int { return 100 }

// CodecQuicVarintPositionsItemsBound is the bound of the items element of CodecQuicVarintPositions: 0 to 4 entries
// (docs/adr/0065 §6 R2). A List of it is made only within it.
type CodecQuicVarintPositionsItemsBound struct{}

// Least is the fewest entries the element holds.
func (CodecQuicVarintPositionsItemsBound) Least() int { return 0 }

// Most is the most entries the element holds.
func (CodecQuicVarintPositionsItemsBound) Most() int { return 4 }

// CodecQuicVarintPositionsUnknownTag is the tag the catch-all arm of CodecQuicVarintPositions's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x0, the least such tag.
type CodecQuicVarintPositionsUnknownTag struct {
	tag uint32
	set bool
}

// MakeCodecQuicVarintPositionsUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it.
func MakeCodecQuicVarintPositionsUnknownTag(tag uint32) (CodecQuicVarintPositionsUnknownTag, bool) {
	if tag == 0x1 || tag == 0x4000 {
		return CodecQuicVarintPositionsUnknownTag{}, false
	}
	return CodecQuicVarintPositionsUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecQuicVarintPositionsUnknownTag) Value() uint32 {
	if !t.set {
		return 0x0
	}
	return t.tag
}

// CodecQuicVarintPositionsVariant is the arm of the variant a CodecQuicVarintPositions holds (docs/adr/0081 §2):
// one of CodecQuicVarintPositionsVariantCodecVariantSessionOpen, CodecQuicVarintPositionsVariantCodecVariantSessionClose, CodecQuicVarintPositionsVariantDefault, which only this package declares.
type CodecQuicVarintPositionsVariant interface {
	isCodecQuicVarintPositionsVariant()
}

// CodecQuicVarintPositionsVariantCodecVariantSessionOpen is the arm of CodecQuicVarintPositionsVariant whose body is a CodecVariantSessionOpen, chosen by the tag 0x1.
type CodecQuicVarintPositionsVariantCodecVariantSessionOpen struct {
	body codec_variant_session_open.CodecVariantSessionOpenSource
}

// MakeCodecQuicVarintPositionsVariantCodecVariantSessionOpen returns the arm that holds what it is handed.
func MakeCodecQuicVarintPositionsVariantCodecVariantSessionOpen(body codec_variant_session_open.CodecVariantSessionOpenSource) CodecQuicVarintPositionsVariantCodecVariantSessionOpen {
	return CodecQuicVarintPositionsVariantCodecVariantSessionOpen{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionOpen its codec makes by default.
func (a CodecQuicVarintPositionsVariantCodecVariantSessionOpen) Body() codec_variant_session_open.CodecVariantSessionOpenSource {
	if a.body == nil {
		return &codec_variant_session_open.CodecVariantSessionOpen{}
	}
	return a.body
}

func (CodecQuicVarintPositionsVariantCodecVariantSessionOpen) isCodecQuicVarintPositionsVariant() {}

// CodecQuicVarintPositionsVariantCodecVariantSessionClose is the arm of CodecQuicVarintPositionsVariant whose body is a CodecVariantSessionClose, chosen by the tag 0x4000.
type CodecQuicVarintPositionsVariantCodecVariantSessionClose struct {
	body codec_variant_session_close.CodecVariantSessionCloseSource
}

// MakeCodecQuicVarintPositionsVariantCodecVariantSessionClose returns the arm that holds what it is handed.
func MakeCodecQuicVarintPositionsVariantCodecVariantSessionClose(body codec_variant_session_close.CodecVariantSessionCloseSource) CodecQuicVarintPositionsVariantCodecVariantSessionClose {
	return CodecQuicVarintPositionsVariantCodecVariantSessionClose{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionClose its codec makes by default.
func (a CodecQuicVarintPositionsVariantCodecVariantSessionClose) Body() codec_variant_session_close.CodecVariantSessionCloseSource {
	if a.body == nil {
		return &codec_variant_session_close.CodecVariantSessionClose{}
	}
	return a.body
}

func (CodecQuicVarintPositionsVariantCodecVariantSessionClose) isCodecQuicVarintPositionsVariant() {}

// CodecQuicVarintPositionsVariantDefault is the arm of CodecQuicVarintPositionsVariant whose body is a CodecVariantSessionClose, chosen by every tag no arm names.
type CodecQuicVarintPositionsVariantDefault struct {
	tag  CodecQuicVarintPositionsUnknownTag
	body codec_variant_session_close.CodecVariantSessionCloseSource
}

// MakeCodecQuicVarintPositionsVariantDefault returns the arm that holds what it is handed.
func MakeCodecQuicVarintPositionsVariantDefault(tag CodecQuicVarintPositionsUnknownTag, body codec_variant_session_close.CodecVariantSessionCloseSource) CodecQuicVarintPositionsVariantDefault {
	return CodecQuicVarintPositionsVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionClose its codec makes by default.
func (a CodecQuicVarintPositionsVariantDefault) Body() codec_variant_session_close.CodecVariantSessionCloseSource {
	if a.body == nil {
		return &codec_variant_session_close.CodecVariantSessionClose{}
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecQuicVarintPositionsVariantDefault) Tag() CodecQuicVarintPositionsUnknownTag {
	return a.tag
}

func (CodecQuicVarintPositionsVariantDefault) isCodecQuicVarintPositionsVariant() {}

// CodecQuicVarintPositionsSource is what the encode of CodecQuicVarintPositions reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecQuicVarintPositions is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecQuicVarintPositionsSource interface {
	Offset() uint64
	Payload() codec.Bytes[CodecQuicVarintPositionsPayloadBound]
	Items() codec.List[CodecQuicVarintPositionsItemsBound, codec_repeat_elem.CodecRepeatElemSource]
	Inner() codec_repeat_elem.CodecRepeatElemSource
	Body() CodecQuicVarintPositionsVariant
}

// CodecQuicVarintPositions represents the codec frame layout.
type CodecQuicVarintPositions struct {
	offset uint64
	payload codec.Bytes[CodecQuicVarintPositionsPayloadBound]
	items codec.List[CodecQuicVarintPositionsItemsBound, codec_repeat_elem.CodecRepeatElemSource]
	inner codec_repeat_elem.CodecRepeatElemSource
	body CodecQuicVarintPositionsVariant
}

// MakeCodecQuicVarintPositions returns the CodecQuicVarintPositions that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecQuicVarintPositions, or as its zero value, and is read through its methods.
func MakeCodecQuicVarintPositions(offset uint64, payload codec.Bytes[CodecQuicVarintPositionsPayloadBound], items codec.List[CodecQuicVarintPositionsItemsBound, codec_repeat_elem.CodecRepeatElemSource], inner codec_repeat_elem.CodecRepeatElemSource, body CodecQuicVarintPositionsVariant) CodecQuicVarintPositions {
	return CodecQuicVarintPositions{offset: offset, payload: payload, items: items, inner: inner, body: body}
}

// Offset returns the element the value presents as Offset.
func (s *CodecQuicVarintPositions) Offset() uint64 {
	return s.offset
}

// Payload returns the element the value presents as Payload.
func (s *CodecQuicVarintPositions) Payload() codec.Bytes[CodecQuicVarintPositionsPayloadBound] {
	return s.payload
}

// Items returns the element the value presents as Items.
func (s *CodecQuicVarintPositions) Items() codec.List[CodecQuicVarintPositionsItemsBound, codec_repeat_elem.CodecRepeatElemSource] {
	return s.items
}

// Inner returns the element the value presents as Inner.
func (s *CodecQuicVarintPositions) Inner() codec_repeat_elem.CodecRepeatElemSource {
	if s.inner == nil {
		return &codec_repeat_elem.CodecRepeatElem{}
	}
	return s.inner
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecQuicVarintPositionsVariantCodecVariantSessionClose{}.
func (s *CodecQuicVarintPositions) Body() CodecQuicVarintPositionsVariant {
	if s.body == nil {
		return CodecQuicVarintPositionsVariantCodecVariantSessionClose{}
	}
	return s.body
}

// WirePayloadLen returns the payload_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecQuicVarintPositions) WirePayloadLen() uint16 {
	return uint16(s.Payload().Len())
}

// WireCount returns the count the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecQuicVarintPositions) WireCount() uint8 {
	return uint8(s.Items().Len())
}

// WireInnerLen returns the inner_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecQuicVarintPositions) WireInnerLen() uint32 {
	var _k codec.CountingSink
	_ = codec_repeat_elem.EncodeSource(s.Inner(), &_k)
	return uint32(_k.Position())
}

// WireKind returns the kind the frame of the value carries: the tag of the
// arm of its variant it holds (docs/adr/0081 §3).
func (s *CodecQuicVarintPositions) WireKind() uint32 {
	var _tBody uint64
	switch _b := s.Body().(type) {
	case CodecQuicVarintPositionsVariantCodecVariantSessionOpen:
		_tBody = 0x1
	case CodecQuicVarintPositionsVariantCodecVariantSessionClose:
		_tBody = 0x4000
	case CodecQuicVarintPositionsVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	return uint32(_tBody)
}

// EncodeSource writes any source of CodecQuicVarintPositions into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives count, inner_len, payload_len from
// what each measures, and never reads it off the source. It derives kind from
// the arm of the variant the source presents. It returns codec.ErrLengthOutOfRange, codec.ErrVLEWidthOverflow for
// a value no frame carries, before it writes a byte to w, and otherwise only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecQuicVarintPositionsSource, w codec.SceSink) error {
	_rBody := src.Body()
	_dPayloadLen := uint16(src.Payload().Len())
	_dCount := uint8(src.Items().Len())
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecQuicVarintPositionsVariantCodecVariantSessionOpen:
		_tBody = 0x1
	case CodecQuicVarintPositionsVariantCodecVariantSessionClose:
		_tBody = 0x4000
	case CodecQuicVarintPositionsVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	_dKind := uint32(_tBody)
	var _kInner codec.CountingSink
	if err := codec_repeat_elem.EncodeSource(src.Inner(), &_kInner); err != nil {
		return err
	}
	if _kInner.Position() > 0xFFFFFFFF {
		return codec.ErrLengthOutOfRange
	}
	_dInnerLen := uint32(_kInner.Position())
	if src.Offset() > 0x3FFFFFFFFFFFFFFF {
		return codec.ErrVLEWidthOverflow
	}
	if err := codec.WriteQuicVarintU64(w, uint64(src.Offset())); err != nil {
		return err
	}
	if err := codec.WriteQuicVarintU16(w, uint16(_dPayloadLen)); err != nil {
		return err
	}
	if err := w.WriteBytes(src.Payload().Bytes()); err != nil {
		return err
	}
	if err := codec.WriteQuicVarintU8(w, uint8(_dCount)); err != nil {
		return err
	}
	for _e := range src.Items().All() {
		if err := codec_repeat_elem.EncodeSource(_e, w); err != nil {
			return err
		}
	}
	if err := codec.WriteQuicVarintU32(w, uint32(_dInnerLen)); err != nil {
		return err
	}
	if err := codec_repeat_elem.EncodeSource(src.Inner(), w); err != nil {
		return err
	}
	if err := codec.WriteQuicVarintU32(w, uint32(_dKind)); err != nil {
		return err
	}
	switch _b := _rBody.(type) {
	case CodecQuicVarintPositionsVariantCodecVariantSessionOpen:
		if err := codec_variant_session_open.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecQuicVarintPositionsVariantCodecVariantSessionClose:
		if err := codec_variant_session_close.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecQuicVarintPositionsVariantDefault:
		if err := codec_variant_session_close.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecQuicVarintPositions: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecQuicVarintPositions returns a CodecQuicVarintPositions initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecQuicVarintPositions().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecQuicVarintPositions{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecQuicVarintPositions() *CodecQuicVarintPositions {
	return &CodecQuicVarintPositions{
	}
}

// DecodeCodecQuicVarintPositions decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecQuicVarintPositions(cursor *codec.SceCursor) (*CodecQuicVarintPositions, error) {
	// RFC §synth-5-B peek-byte / streaming-prefix:
	// streaming prefix decode (variable-length fields supported via
	// per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
	// mode additionally peeks the cursor's next byte for variant tag
	// without advancing — arm body decoder reads it as own header.
	Offset, err := cursor.ReadQuicVarintU64()
	if err != nil { return nil, err }
	PayloadLen, err := cursor.ReadQuicVarintU16()
	if err != nil { return nil, err }
	var Payload []byte
	{
		_len := PayloadLen
		if _len > 100 {
			return nil, codec.ErrLengthOutOfRange
		}
		_n := int(_len)
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		Payload = append([]byte(nil), raw...)
		if err := cursor.Advance(_n); err != nil {
			return nil, err
		}
	}
	Count, err := cursor.ReadQuicVarintU8()
	if err != nil { return nil, err }
	if Count > 4 {
		return nil, codec.ErrTooManyElements
	}
	Items := make([]codec_repeat_elem.CodecRepeatElem, 0, cursor.EntriesBacked(uint64(Count)))
	for _i := 0; _i < int(Count); _i++ {
		_elem, err := codec_repeat_elem.DecodeCodecRepeatElem(cursor)
		if err != nil {
			return nil, err
		}
		Items = append(Items, *_elem)
	}
	InnerLen, err := cursor.ReadQuicVarintU32()
	if err != nil { return nil, err }
	var Inner codec_repeat_elem.CodecRepeatElem
	{
		_len := int(InnerLen)
		_raw, err := cursor.PeekSlice(_len)
		if err != nil {
			return nil, err
		}
		_inner := codec.NewSceCursor(_raw)
		_emb, err := codec_repeat_elem.DecodeCodecRepeatElem(&_inner)
		if err != nil {
			return nil, err
		}
		if err := cursor.Advance(_len); err != nil {
			return nil, err
		}
		Inner = *_emb
	}
	Kind, err := cursor.ReadQuicVarintU32()
	if err != nil { return nil, err }
	_bPayload, err := codec.MakeBytes[CodecQuicVarintPositionsPayloadBound](Payload)
	if err != nil {
		return nil, err
	}
	_lItems, err := codec.MakeList[CodecQuicVarintPositionsItemsBound](codec.SourcesOf(Items, func(e *codec_repeat_elem.CodecRepeatElem) codec_repeat_elem.CodecRepeatElemSource { return e }))
	if err != nil {
		return nil, err
	}
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecQuicVarintPositionsVariant
	switch Kind {
	case 1:
		_arm, err := codec_variant_session_open.DecodeCodecVariantSessionOpen(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecQuicVarintPositionsVariantCodecVariantSessionOpen(_arm)
	case 16384:
		_arm, err := codec_variant_session_close.DecodeCodecVariantSessionClose(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecQuicVarintPositionsVariantCodecVariantSessionClose(_arm)
	default:
		_arm, err := codec_variant_session_close.DecodeCodecVariantSessionClose(cursor)
		if err != nil {
			return nil, err
		}
		_tag := Kind
		body = MakeCodecQuicVarintPositionsVariantDefault(CodecQuicVarintPositionsUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecQuicVarintPositions{
		offset: Offset,
		payload: _bPayload,
		items: _lItems,
		inner: &Inner,
		body: body,
	}, nil
}

// Encode writes the CodecQuicVarintPositions into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecQuicVarintPositions) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice, or the
// error Encode refuses the value with before its first byte: a field's
// presence disagrees with the `sce:present-if` that gates it
// (codec.ErrPresentIfMismatch), or a byte string, text, list or chain lies
// outside its bound (codec.ErrLengthOutOfRange, codec.ErrTooManyElements).
// Callers targeting zero-alloc hot paths should call Encode directly against a caller-owned sink (e.g.
// BoundedSink over a stack buffer).
func (s *CodecQuicVarintPositions) EncodeToBytes() ([]byte, error) {
	_dst := make([]byte, 0, 132)
	if err := s.Encode(codec.NewBytesSink(&_dst)); err != nil {
		return nil, err
	}
	return _dst, nil
}
