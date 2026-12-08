// SCE-MAP: codec_fixed_tagged:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_fixed_tagged

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_variant_session_open"
	"example.com/sce-forge/codec_variant_session_close"
)

// CodecFixedTaggedUnknownTag is the tag the catch-all arm of CodecFixedTagged's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x0, the least such tag.
type CodecFixedTaggedUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecFixedTaggedUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it.
func MakeCodecFixedTaggedUnknownTag(tag uint8) (CodecFixedTaggedUnknownTag, bool) {
	if tag >= 0x1 && tag <= 0x2 {
		return CodecFixedTaggedUnknownTag{}, false
	}
	return CodecFixedTaggedUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecFixedTaggedUnknownTag) Value() uint8 {
	if !t.set {
		return 0x0
	}
	return t.tag
}

// CodecFixedTaggedVariant is the arm of the variant a CodecFixedTagged holds (docs/adr/0081 §2):
// one of CodecFixedTaggedVariantCodecVariantSessionOpen, CodecFixedTaggedVariantCodecVariantSessionClose, CodecFixedTaggedVariantDefault, which only this package declares.
type CodecFixedTaggedVariant interface {
	isCodecFixedTaggedVariant()
}

// CodecFixedTaggedVariantCodecVariantSessionOpen is the arm of CodecFixedTaggedVariant whose body is a CodecVariantSessionOpen, chosen by the tag 0x1.
type CodecFixedTaggedVariantCodecVariantSessionOpen struct {
	body codec_variant_session_open.CodecVariantSessionOpenSource
}

// MakeCodecFixedTaggedVariantCodecVariantSessionOpen returns the arm that holds what it is handed.
func MakeCodecFixedTaggedVariantCodecVariantSessionOpen(body codec_variant_session_open.CodecVariantSessionOpenSource) CodecFixedTaggedVariantCodecVariantSessionOpen {
	return CodecFixedTaggedVariantCodecVariantSessionOpen{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionOpen its codec makes by default.
func (a CodecFixedTaggedVariantCodecVariantSessionOpen) Body() codec_variant_session_open.CodecVariantSessionOpenSource {
	if a.body == nil {
		return &codec_variant_session_open.CodecVariantSessionOpen{}
	}
	return a.body
}

func (CodecFixedTaggedVariantCodecVariantSessionOpen) isCodecFixedTaggedVariant() {}

// CodecFixedTaggedVariantCodecVariantSessionClose is the arm of CodecFixedTaggedVariant whose body is a CodecVariantSessionClose, chosen by the tag 0x2.
type CodecFixedTaggedVariantCodecVariantSessionClose struct {
	body codec_variant_session_close.CodecVariantSessionCloseSource
}

// MakeCodecFixedTaggedVariantCodecVariantSessionClose returns the arm that holds what it is handed.
func MakeCodecFixedTaggedVariantCodecVariantSessionClose(body codec_variant_session_close.CodecVariantSessionCloseSource) CodecFixedTaggedVariantCodecVariantSessionClose {
	return CodecFixedTaggedVariantCodecVariantSessionClose{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionClose its codec makes by default.
func (a CodecFixedTaggedVariantCodecVariantSessionClose) Body() codec_variant_session_close.CodecVariantSessionCloseSource {
	if a.body == nil {
		return &codec_variant_session_close.CodecVariantSessionClose{}
	}
	return a.body
}

func (CodecFixedTaggedVariantCodecVariantSessionClose) isCodecFixedTaggedVariant() {}

// CodecFixedTaggedVariantDefault is the arm of CodecFixedTaggedVariant whose body is a CodecVariantSessionClose, chosen by every tag no arm names.
type CodecFixedTaggedVariantDefault struct {
	tag  CodecFixedTaggedUnknownTag
	body codec_variant_session_close.CodecVariantSessionCloseSource
}

// MakeCodecFixedTaggedVariantDefault returns the arm that holds what it is handed.
func MakeCodecFixedTaggedVariantDefault(tag CodecFixedTaggedUnknownTag, body codec_variant_session_close.CodecVariantSessionCloseSource) CodecFixedTaggedVariantDefault {
	return CodecFixedTaggedVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantSessionClose its codec makes by default.
func (a CodecFixedTaggedVariantDefault) Body() codec_variant_session_close.CodecVariantSessionCloseSource {
	if a.body == nil {
		return &codec_variant_session_close.CodecVariantSessionClose{}
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecFixedTaggedVariantDefault) Tag() CodecFixedTaggedUnknownTag {
	return a.tag
}

func (CodecFixedTaggedVariantDefault) isCodecFixedTaggedVariant() {}

// CodecFixedTaggedSource is what the encode of CodecFixedTagged reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecFixedTagged is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecFixedTaggedSource interface {
	Body() CodecFixedTaggedVariant
}

// CodecFixedTagged represents the codec frame layout.
type CodecFixedTagged struct {
	body CodecFixedTaggedVariant
}

// MakeCodecFixedTagged returns the CodecFixedTagged that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecFixedTagged, or as its zero value, and is read through its methods.
func MakeCodecFixedTagged(body CodecFixedTaggedVariant) CodecFixedTagged {
	return CodecFixedTagged{body: body}
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecFixedTaggedVariantCodecVariantSessionClose{}.
func (s *CodecFixedTagged) Body() CodecFixedTaggedVariant {
	if s.body == nil {
		return CodecFixedTaggedVariantCodecVariantSessionClose{}
	}
	return s.body
}

// WireKind returns the kind the frame of the value carries: the tag of the
// arm of its variant it holds (docs/adr/0081 §3).
func (s *CodecFixedTagged) WireKind() uint8 {
	var _tBody uint64
	switch _b := s.Body().(type) {
	case CodecFixedTaggedVariantCodecVariantSessionOpen:
		_tBody = 0x1
	case CodecFixedTaggedVariantCodecVariantSessionClose:
		_tBody = 0x2
	case CodecFixedTaggedVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	return uint8(_tBody)
}

// EncodeSource writes any source of CodecFixedTagged into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives kind from
// the arm of the variant the source presents. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecFixedTaggedSource, w codec.SceSink) error {
	_rBody := src.Body()
	_dEpoch := uint16(0x12C)
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecFixedTaggedVariantCodecVariantSessionOpen:
		_tBody = 0x1
	case CodecFixedTaggedVariantCodecVariantSessionClose:
		_tBody = 0x2
	case CodecFixedTaggedVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	_dKind := uint8(_tBody)
	if err := codec.WriteVLEU16(w, uint16(_dEpoch)); err != nil {
		return err
	}
	if err := w.WriteBytes([]byte{byte(_dKind)}); err != nil {
		return err
	}
	switch _b := _rBody.(type) {
	case CodecFixedTaggedVariantCodecVariantSessionOpen:
		if err := codec_variant_session_open.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecFixedTaggedVariantCodecVariantSessionClose:
		if err := codec_variant_session_close.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecFixedTaggedVariantDefault:
		if err := codec_variant_session_close.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecFixedTagged: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecFixedTagged returns a CodecFixedTagged initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecFixedTagged().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecFixedTagged{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecFixedTagged() *CodecFixedTagged {
	return &CodecFixedTagged{
	}
}

// DecodeCodecFixedTagged decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecFixedTagged(cursor *codec.SceCursor) (*CodecFixedTagged, error) {
	// RFC §synth-5-B peek-byte / streaming-prefix:
	// streaming prefix decode (variable-length fields supported via
	// per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
	// mode additionally peeks the cursor's next byte for variant tag
	// without advancing — arm body decoder reads it as own header.
	Epoch, err := cursor.ReadVLEU16()
	if err != nil { return nil, err }
	if Epoch != 0x12C {
		return nil, codec.ErrFixedValueMismatch
	}
	var Kind uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Kind = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecFixedTaggedVariant
	switch Kind {
	case 1:
		_arm, err := codec_variant_session_open.DecodeCodecVariantSessionOpen(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecFixedTaggedVariantCodecVariantSessionOpen(_arm)
	case 2:
		_arm, err := codec_variant_session_close.DecodeCodecVariantSessionClose(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecFixedTaggedVariantCodecVariantSessionClose(_arm)
	default:
		_arm, err := codec_variant_session_close.DecodeCodecVariantSessionClose(cursor)
		if err != nil {
			return nil, err
		}
		_tag := Kind
		body = MakeCodecFixedTaggedVariantDefault(CodecFixedTaggedUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecFixedTagged{
		body: body,
	}, nil
}

// Encode writes the CodecFixedTagged into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecFixedTagged) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecFixedTagged) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 6)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
