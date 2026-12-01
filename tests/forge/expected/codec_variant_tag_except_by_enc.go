// SCE-MAP: codec_variant_tag_except_by_enc:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except_by_enc

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_variant_tag_except_unit"
	"example.com/sce-forge/codec_variant_tag_except_qos"
	"example.com/sce-forge/codec_variant_tag_except_timestamp"
)

// CodecVariantTagExceptByEncUnknownTag is the tag the catch-all arm of CodecVariantTagExceptByEnc's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x3, the least such tag.
type CodecVariantTagExceptByEncUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecVariantTagExceptByEncUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it.
func MakeCodecVariantTagExceptByEncUnknownTag(tag uint8) (CodecVariantTagExceptByEncUnknownTag, bool) {
	if tag <= 0x2 {
		return CodecVariantTagExceptByEncUnknownTag{}, false
	}
	return CodecVariantTagExceptByEncUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecVariantTagExceptByEncUnknownTag) Value() uint8 {
	if !t.set {
		return 0x3
	}
	return t.tag
}

// CodecVariantTagExceptByEncVariant is the arm of the variant a CodecVariantTagExceptByEnc holds (docs/adr/0081 §2):
// one of CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit, CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos, CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp, CodecVariantTagExceptByEncVariantDefault, which only this package declares.
type CodecVariantTagExceptByEncVariant interface {
	isCodecVariantTagExceptByEncVariant()
}

// CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit is the arm of CodecVariantTagExceptByEncVariant whose body is a CodecVariantTagExceptUnit, chosen by the tag 0x0.
type CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit struct {
	body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource
}

// MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit(body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit {
	return CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptUnit its codec makes by default.
func (a CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit) Body() codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource {
	if a.body == nil {
		return &codec_variant_tag_except_unit.CodecVariantTagExceptUnit{}
	}
	return a.body
}

func (CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit) isCodecVariantTagExceptByEncVariant() {}

// CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos is the arm of CodecVariantTagExceptByEncVariant whose body is a CodecVariantTagExceptQos, chosen by the tag 0x1.
type CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos struct {
	body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource
}

// MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptQos returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptQos(body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos {
	return CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptQos its codec makes by default.
func (a CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos) Body() codec_variant_tag_except_qos.CodecVariantTagExceptQosSource {
	if a.body == nil {
		return &codec_variant_tag_except_qos.CodecVariantTagExceptQos{}
	}
	return a.body
}

func (CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos) isCodecVariantTagExceptByEncVariant() {}

// CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp is the arm of CodecVariantTagExceptByEncVariant whose body is a CodecVariantTagExceptTimestamp, chosen by the tag 0x2.
type CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp struct {
	body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource
}

// MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp(body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource) CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp {
	return CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptTimestamp its codec makes by default.
func (a CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp) Body() codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource {
	if a.body == nil {
		return &codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp{}
	}
	return a.body
}

func (CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp) isCodecVariantTagExceptByEncVariant() {}

// CodecVariantTagExceptByEncVariantDefault is the arm of CodecVariantTagExceptByEncVariant whose body is a CodecVariantTagExceptUnit, chosen by every tag no arm names.
type CodecVariantTagExceptByEncVariantDefault struct {
	tag  CodecVariantTagExceptByEncUnknownTag
	body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource
}

// MakeCodecVariantTagExceptByEncVariantDefault returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptByEncVariantDefault(tag CodecVariantTagExceptByEncUnknownTag, body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) CodecVariantTagExceptByEncVariantDefault {
	return CodecVariantTagExceptByEncVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptUnit its codec makes by default.
func (a CodecVariantTagExceptByEncVariantDefault) Body() codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource {
	if a.body == nil {
		return &codec_variant_tag_except_unit.CodecVariantTagExceptUnit{}
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecVariantTagExceptByEncVariantDefault) Tag() CodecVariantTagExceptByEncUnknownTag {
	return a.tag
}

func (CodecVariantTagExceptByEncVariantDefault) isCodecVariantTagExceptByEncVariant() {}

// CodecVariantTagExceptByEncSource is what the encode of CodecVariantTagExceptByEnc reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExceptByEnc is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptByEncSource interface {
	Body() CodecVariantTagExceptByEncVariant
}

// CodecVariantTagExceptByEnc represents the codec frame layout.
type CodecVariantTagExceptByEnc struct {
	body CodecVariantTagExceptByEncVariant
}

// MakeCodecVariantTagExceptByEnc returns the CodecVariantTagExceptByEnc that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExceptByEnc, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExceptByEnc(body CodecVariantTagExceptByEncVariant) CodecVariantTagExceptByEnc {
	return CodecVariantTagExceptByEnc{body: body}
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit{}.
func (s *CodecVariantTagExceptByEnc) Body() CodecVariantTagExceptByEncVariant {
	if s.body == nil {
		return CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit{}
	}
	return s.body
}

// Tag returns the tag of the arm this value holds: the one the arm declares,
// or, for the catch-all arm, the tag it holds. It is the `tag` that
// DecodeCodecVariantTagExceptByEnc takes for a value of this arm.
func (s *CodecVariantTagExceptByEnc) Tag() byte {
	switch _b := s.Body().(type) {
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit:
		return 0x0
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos:
		return 0x1
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp:
		return 0x2
	case CodecVariantTagExceptByEncVariantDefault:
		return byte(_b.Tag().Value())
	}
	panic("CodecVariantTagExceptByEnc: the value holds no variant arm")
}

// EncodeSource writes any source of CodecVariantTagExceptByEnc into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptByEncSource, w codec.SceSink) error {
	_rBody := src.Body()
	switch _b := _rBody.(type) {
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit:
		if err := codec_variant_tag_except_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos:
		if err := codec_variant_tag_except_qos.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp:
		if err := codec_variant_tag_except_timestamp.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptByEncVariantDefault:
		if err := codec_variant_tag_except_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecVariantTagExceptByEnc: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecVariantTagExceptByEnc returns a CodecVariantTagExceptByEnc initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecVariantTagExceptByEnc().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecVariantTagExceptByEnc{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecVariantTagExceptByEnc() *CodecVariantTagExceptByEnc {
	return &CodecVariantTagExceptByEnc{
	}
}

// DecodeCodecVariantTagExceptByEnc decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExceptByEnc(cursor *codec.SceCursor, tag byte) (*CodecVariantTagExceptByEnc, error) {
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecVariantTagExceptByEncVariant
	switch tag {
	case 0:
		_arm, err := codec_variant_tag_except_unit.DecodeCodecVariantTagExceptUnit(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit(_arm)
	case 1:
		_arm, err := codec_variant_tag_except_qos.DecodeCodecVariantTagExceptQos(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptQos(_arm)
	case 2:
		_arm, err := codec_variant_tag_except_timestamp.DecodeCodecVariantTagExceptTimestamp(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp(_arm)
	default:
		_arm, err := codec_variant_tag_except_unit.DecodeCodecVariantTagExceptUnit(cursor)
		if err != nil {
			return nil, err
		}
		_tag := tag
		body = MakeCodecVariantTagExceptByEncVariantDefault(CodecVariantTagExceptByEncUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecVariantTagExceptByEnc{
		body: body,
	}, nil
}

// Encode writes the CodecVariantTagExceptByEnc into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExceptByEnc) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExceptByEnc) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 25)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
