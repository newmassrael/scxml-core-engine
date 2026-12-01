// SCE-MAP: codec_variant_tag_except_plain:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except_plain

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_variant_tag_except_qos"
	"example.com/sce-forge/codec_variant_tag_except_timestamp"
	"example.com/sce-forge/codec_variant_tag_except_unit"
)

// CodecVariantTagExceptPlainUnknownTag is the tag the catch-all arm of CodecVariantTagExceptPlain's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x0, the least such tag.
// The tag leaves the bits 0x80 of its field out (`tag-except`,
// docs/adr/0100 §1.1), so no tag of it sets one of them.
type CodecVariantTagExceptPlainUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecVariantTagExceptPlainUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it, or it sets a bit the tag leaves out.
func MakeCodecVariantTagExceptPlainUnknownTag(tag uint8) (CodecVariantTagExceptPlainUnknownTag, bool) {
	if tag == 0x21 || tag == 0x42 || (tag & 0x80) != 0 {
		return CodecVariantTagExceptPlainUnknownTag{}, false
	}
	return CodecVariantTagExceptPlainUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecVariantTagExceptPlainUnknownTag) Value() uint8 {
	if !t.set {
		return 0x0
	}
	return t.tag
}

// CodecVariantTagExceptPlainVariant is the arm of the variant a CodecVariantTagExceptPlain holds (docs/adr/0081 §2):
// one of CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos, CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp, CodecVariantTagExceptPlainVariantDefault, which only this package declares.
type CodecVariantTagExceptPlainVariant interface {
	isCodecVariantTagExceptPlainVariant()
}

// CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos is the arm of CodecVariantTagExceptPlainVariant whose body is a CodecVariantTagExceptQos, chosen by the tag 0x21.
type CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos struct {
	body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource
}

// MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptQos returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptQos(body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos {
	return CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptQos its codec makes by default.
func (a CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos) Body() codec_variant_tag_except_qos.CodecVariantTagExceptQosSource {
	if a.body == nil {
		return &codec_variant_tag_except_qos.CodecVariantTagExceptQos{}
	}
	return a.body
}

func (CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos) isCodecVariantTagExceptPlainVariant() {}

// CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp is the arm of CodecVariantTagExceptPlainVariant whose body is a CodecVariantTagExceptTimestamp, chosen by the tag 0x42.
type CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp struct {
	body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource
}

// MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp(body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource) CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp {
	return CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptTimestamp its codec makes by default.
func (a CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp) Body() codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource {
	if a.body == nil {
		return &codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp{}
	}
	return a.body
}

func (CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp) isCodecVariantTagExceptPlainVariant() {}

// CodecVariantTagExceptPlainVariantDefault is the arm of CodecVariantTagExceptPlainVariant whose body is a CodecVariantTagExceptUnit, chosen by every tag no arm names.
type CodecVariantTagExceptPlainVariantDefault struct {
	tag  CodecVariantTagExceptPlainUnknownTag
	body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource
}

// MakeCodecVariantTagExceptPlainVariantDefault returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptPlainVariantDefault(tag CodecVariantTagExceptPlainUnknownTag, body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) CodecVariantTagExceptPlainVariantDefault {
	return CodecVariantTagExceptPlainVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptUnit its codec makes by default.
func (a CodecVariantTagExceptPlainVariantDefault) Body() codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource {
	if a.body == nil {
		return &codec_variant_tag_except_unit.CodecVariantTagExceptUnit{}
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecVariantTagExceptPlainVariantDefault) Tag() CodecVariantTagExceptPlainUnknownTag {
	return a.tag
}

func (CodecVariantTagExceptPlainVariantDefault) isCodecVariantTagExceptPlainVariant() {}

// CodecVariantTagExceptPlainSource is what the encode of CodecVariantTagExceptPlain reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExceptPlain is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptPlainSource interface {
	Header() uint8
	Body() CodecVariantTagExceptPlainVariant
}

// CodecVariantTagExceptPlain represents the codec frame layout.
type CodecVariantTagExceptPlain struct {
	header uint8
	body CodecVariantTagExceptPlainVariant
}

// MakeCodecVariantTagExceptPlain returns the CodecVariantTagExceptPlain that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExceptPlain, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExceptPlain(header uint8, body CodecVariantTagExceptPlainVariant) CodecVariantTagExceptPlain {
	return CodecVariantTagExceptPlain{header: header, body: body}
}

// Header returns the element the value presents as Header.
func (s *CodecVariantTagExceptPlain) Header() uint8 {
	return s.header
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos{}.
func (s *CodecVariantTagExceptPlain) Body() CodecVariantTagExceptPlainVariant {
	if s.body == nil {
		return CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos{}
	}
	return s.body
}

// CodecVariantTagExceptPlainOverrides holds the one-bit flags of CodecVariantTagExceptPlain a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecVariantTagExceptPlain ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecVariantTagExceptPlainOverrides struct {
	// HeaderZ is the `Z` flag of `header`, where a parent sets it.
	HeaderZ optional.Of[bool]
}

// EncodeSource writes any source of CodecVariantTagExceptPlain into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptPlainSource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecVariantTagExceptPlainOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecVariantTagExceptPlainSource, w codec.SceSink, overrides CodecVariantTagExceptPlainOverrides) error {
	_rBody := src.Body()
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos:
		_tBody = 0x21
	case CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp:
		_tBody = 0x42
	case CodecVariantTagExceptPlainVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	_cHeader := src.Header()
	_cHeader = (_cHeader &^ 0x7F) | uint8(_tBody & 0x7F)
	if _o, ok := overrides.HeaderZ.Get(); ok {
		_cHeader &^= 0x80
		if _o {
			_cHeader |= 0x80
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	switch _b := _rBody.(type) {
	case CodecVariantTagExceptPlainVariantCodecVariantTagExceptQos:
		if err := codec_variant_tag_except_qos.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp:
		if err := codec_variant_tag_except_timestamp.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptPlainVariantDefault:
		if err := codec_variant_tag_except_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecVariantTagExceptPlain: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecVariantTagExceptPlain returns a CodecVariantTagExceptPlain initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecVariantTagExceptPlain().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecVariantTagExceptPlain{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecVariantTagExceptPlain() *CodecVariantTagExceptPlain {
	return &CodecVariantTagExceptPlain{
	}
}

// DecodeCodecVariantTagExceptPlain decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExceptPlain(cursor *codec.SceCursor) (*CodecVariantTagExceptPlain, error) {
	// Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
	raw, err := cursor.PeekSlice(1)
	if err != nil {
		return nil, err
	}
	Header := raw[0]
	if err := cursor.Advance(1); err != nil {
		return nil, err
	}
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecVariantTagExceptPlainVariant
	switch Header & 0x7F {
	case 33:
		_arm, err := codec_variant_tag_except_qos.DecodeCodecVariantTagExceptQos(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptQos(_arm)
	case 66:
		_arm, err := codec_variant_tag_except_timestamp.DecodeCodecVariantTagExceptTimestamp(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptPlainVariantCodecVariantTagExceptTimestamp(_arm)
	default:
		_arm, err := codec_variant_tag_except_unit.DecodeCodecVariantTagExceptUnit(cursor)
		if err != nil {
			return nil, err
		}
		_tag := Header & 0x7F
		body = MakeCodecVariantTagExceptPlainVariantDefault(CodecVariantTagExceptPlainUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecVariantTagExceptPlain{
		header: Header,
		body: body,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecVariantTagExceptPlain) ExtId() uint8 {
	return uint8((s.header >> 0) & 0x0F)
}

func (s *CodecVariantTagExceptPlain) SetExtId(v uint8) {
	const _shiftedMask uint8 = 0x0F << 0
	_val := (uint8(v) & 0x0F) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantTagExceptPlain) M() bool {
	return (s.header & 0x10) != 0
}

func (s *CodecVariantTagExceptPlain) SetM(v bool) {
	if v {
		s.header |= 0x10
	} else {
		s.header &^= 0x10
	}
}

func (s *CodecVariantTagExceptPlain) Enc() uint8 {
	return uint8((s.header >> 5) & 0x03)
}

func (s *CodecVariantTagExceptPlain) SetEnc(v uint8) {
	const _shiftedMask uint8 = 0x03 << 5
	_val := (uint8(v) & 0x03) << 5
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantTagExceptPlain) Z() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecVariantTagExceptPlain) SetZ(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecVariantTagExceptPlain into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExceptPlain) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExceptPlain) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 26)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
