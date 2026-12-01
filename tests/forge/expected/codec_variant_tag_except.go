// SCE-MAP: codec_variant_tag_except:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_variant_tag_except_qos"
	"example.com/sce-forge/codec_variant_tag_except_timestamp"
	"example.com/sce-forge/codec_variant_tag_except_node_id"
	"example.com/sce-forge/codec_variant_tag_except_by_enc"
	"example.com/sce-forge/codec_variant_tag_except_unit"
)

// CodecVariantTagExceptUnknownTag is the tag the catch-all arm of CodecVariantTagExcept's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x0, the least such tag.
// The tag leaves the bits 0x80 of its field out (`tag-except`,
// docs/adr/0100 §1.1), so no tag of it sets one of them.
type CodecVariantTagExceptUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecVariantTagExceptUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it, or it sets a bit the tag leaves out.
func MakeCodecVariantTagExceptUnknownTag(tag uint8) (CodecVariantTagExceptUnknownTag, bool) {
	if tag == 0x4 || tag == 0x21 || tag == 0x33 || tag == 0x42 || (tag & 0x80) != 0 {
		return CodecVariantTagExceptUnknownTag{}, false
	}
	return CodecVariantTagExceptUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecVariantTagExceptUnknownTag) Value() uint8 {
	if !t.set {
		return 0x0
	}
	return t.tag
}

// CodecVariantTagExceptVariant is the arm of the variant a CodecVariantTagExcept holds (docs/adr/0081 §2):
// one of CodecVariantTagExceptVariantCodecVariantTagExceptQos, CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp, CodecVariantTagExceptVariantCodecVariantTagExceptNodeId, CodecVariantTagExceptVariantCodecVariantTagExceptByEnc, CodecVariantTagExceptVariantDefault, which only this package declares.
type CodecVariantTagExceptVariant interface {
	isCodecVariantTagExceptVariant()
}

// CodecVariantTagExceptVariantCodecVariantTagExceptQos is the arm of CodecVariantTagExceptVariant whose body is a CodecVariantTagExceptQos, chosen by the tag 0x21.
type CodecVariantTagExceptVariantCodecVariantTagExceptQos struct {
	body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource
}

// MakeCodecVariantTagExceptVariantCodecVariantTagExceptQos returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptVariantCodecVariantTagExceptQos(body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) CodecVariantTagExceptVariantCodecVariantTagExceptQos {
	return CodecVariantTagExceptVariantCodecVariantTagExceptQos{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptQos its codec makes by default.
func (a CodecVariantTagExceptVariantCodecVariantTagExceptQos) Body() codec_variant_tag_except_qos.CodecVariantTagExceptQosSource {
	if a.body == nil {
		return &codec_variant_tag_except_qos.CodecVariantTagExceptQos{}
	}
	return a.body
}

func (CodecVariantTagExceptVariantCodecVariantTagExceptQos) isCodecVariantTagExceptVariant() {}

// CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp is the arm of CodecVariantTagExceptVariant whose body is a CodecVariantTagExceptTimestamp, chosen by the tag 0x42.
type CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp struct {
	body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource
}

// MakeCodecVariantTagExceptVariantCodecVariantTagExceptTimestamp returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptVariantCodecVariantTagExceptTimestamp(body codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource) CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp {
	return CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptTimestamp its codec makes by default.
func (a CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp) Body() codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestampSource {
	if a.body == nil {
		return &codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp{}
	}
	return a.body
}

func (CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp) isCodecVariantTagExceptVariant() {}

// CodecVariantTagExceptVariantCodecVariantTagExceptNodeId is the arm of CodecVariantTagExceptVariant whose body is a CodecVariantTagExceptNodeId, chosen by the tag 0x33.
type CodecVariantTagExceptVariantCodecVariantTagExceptNodeId struct {
	body codec_variant_tag_except_node_id.CodecVariantTagExceptNodeIdSource
}

// MakeCodecVariantTagExceptVariantCodecVariantTagExceptNodeId returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptVariantCodecVariantTagExceptNodeId(body codec_variant_tag_except_node_id.CodecVariantTagExceptNodeIdSource) CodecVariantTagExceptVariantCodecVariantTagExceptNodeId {
	return CodecVariantTagExceptVariantCodecVariantTagExceptNodeId{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptNodeId its codec makes by default.
func (a CodecVariantTagExceptVariantCodecVariantTagExceptNodeId) Body() codec_variant_tag_except_node_id.CodecVariantTagExceptNodeIdSource {
	if a.body == nil {
		return &codec_variant_tag_except_node_id.CodecVariantTagExceptNodeId{}
	}
	return a.body
}

func (CodecVariantTagExceptVariantCodecVariantTagExceptNodeId) isCodecVariantTagExceptVariant() {}

// CodecVariantTagExceptVariantCodecVariantTagExceptByEnc is the arm of CodecVariantTagExceptVariant whose body is a CodecVariantTagExceptUnit, chosen by the tag 0x4, whose bits name it among the arms of a CodecVariantTagExceptByEnc
// (docs/adr/0100 §1.2).
type CodecVariantTagExceptVariantCodecVariantTagExceptByEnc struct {
	body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource
}

// MakeCodecVariantTagExceptVariantCodecVariantTagExceptByEnc returns the arm that holds what it is handed.
func MakeCodecVariantTagExceptVariantCodecVariantTagExceptByEnc(body codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) CodecVariantTagExceptVariantCodecVariantTagExceptByEnc {
	return CodecVariantTagExceptVariantCodecVariantTagExceptByEnc{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptUnit its codec makes by default.
func (a CodecVariantTagExceptVariantCodecVariantTagExceptByEnc) Body() codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource {
	if a.body == nil {
		return &codec_variant_tag_except_unit.CodecVariantTagExceptUnit{}
	}
	return a.body
}

func (CodecVariantTagExceptVariantCodecVariantTagExceptByEnc) isCodecVariantTagExceptVariant() {}

// CodecVariantTagExceptVariantDefault is the arm of CodecVariantTagExceptVariant whose body is a CodecVariantTagExceptByEnc, chosen by every tag no arm names. Its tag and its body are one pair: the
// arm of the body is the one the bits of header.enc inside the tag name
// (docs/adr/0100 §1.2).
type CodecVariantTagExceptVariantDefault struct {
	tag  CodecVariantTagExceptUnknownTag
	body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource
}

// MakeCodecVariantTagExceptVariantDefault returns the arm that holds tag and body, and false where the arm
// body holds is not the one the bits of header.enc in tag name, so no
// arm holds a tag and a body that disagree (docs/adr/0100 §1.2). A nil body
// is the CodecVariantTagExceptByEnc its codec makes by default.
func MakeCodecVariantTagExceptVariantDefault(tag CodecVariantTagExceptUnknownTag, body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) (CodecVariantTagExceptVariantDefault, bool) {
	if body == nil {
		body = codec_variant_tag_except_by_enc.NewCodecVariantTagExceptByEnc()
	}
	var _n uint64
	switch _b := body.Body().(type) {
	case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit:
		_n |= 0x0
	case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos:
		_n |= 0x1
	case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp:
		_n |= 0x2
	case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantDefault:
		_n |= uint64(_b.Tag().Value())
	}
	if _n != (uint64(tag.Value()) >> 5) & 0x3 {
		return CodecVariantTagExceptVariantDefault{}, false
	}
	return CodecVariantTagExceptVariantDefault{tag: tag, body: body}, true
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptByEnc its codec makes by default.
func (a CodecVariantTagExceptVariantDefault) Body() codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource {
	if a.body == nil {
		return codec_variant_tag_except_by_enc.NewCodecVariantTagExceptByEnc()
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names; an arm that holds no
// body, as the zero arm, holds 0x0, whose bits name the arm of
// the CodecVariantTagExceptByEnc its codec makes by default.
func (a CodecVariantTagExceptVariantDefault) Tag() CodecVariantTagExceptUnknownTag {
	if a.body == nil {
		return CodecVariantTagExceptUnknownTag{tag: 0x0, set: true}
	}
	return a.tag
}

func (CodecVariantTagExceptVariantDefault) isCodecVariantTagExceptVariant() {}

// CodecVariantTagExceptSource is what the encode of CodecVariantTagExcept reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExcept is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptSource interface {
	Header() uint8
	Body() CodecVariantTagExceptVariant
}

// CodecVariantTagExcept represents the codec frame layout.
type CodecVariantTagExcept struct {
	header uint8
	body CodecVariantTagExceptVariant
}

// MakeCodecVariantTagExcept returns the CodecVariantTagExcept that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExcept, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExcept(header uint8, body CodecVariantTagExceptVariant) CodecVariantTagExcept {
	return CodecVariantTagExcept{header: header, body: body}
}

// Header returns the element the value presents as Header.
func (s *CodecVariantTagExcept) Header() uint8 {
	return s.header
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecVariantTagExceptVariantCodecVariantTagExceptQos{}.
func (s *CodecVariantTagExcept) Body() CodecVariantTagExceptVariant {
	if s.body == nil {
		return CodecVariantTagExceptVariantCodecVariantTagExceptQos{}
	}
	return s.body
}

// CodecVariantTagExceptOverrides holds the one-bit flags of CodecVariantTagExcept a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecVariantTagExcept ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecVariantTagExceptOverrides struct {
	// HeaderZ is the `Z` flag of `header`, where a parent sets it.
	HeaderZ optional.Of[bool]
}

// EncodeSource writes any source of CodecVariantTagExcept into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptSource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecVariantTagExceptOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecVariantTagExceptSource, w codec.SceSink, overrides CodecVariantTagExceptOverrides) error {
	_rBody := src.Body()
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecVariantTagExceptVariantCodecVariantTagExceptQos:
		_tBody = 0x21
	case CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp:
		_tBody = 0x42
	case CodecVariantTagExceptVariantCodecVariantTagExceptNodeId:
		_tBody = 0x33
	case CodecVariantTagExceptVariantCodecVariantTagExceptByEnc:
		_tBody = 0x4
	case CodecVariantTagExceptVariantDefault:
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
	case CodecVariantTagExceptVariantCodecVariantTagExceptQos:
		if err := codec_variant_tag_except_qos.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptVariantCodecVariantTagExceptTimestamp:
		if err := codec_variant_tag_except_timestamp.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptVariantCodecVariantTagExceptNodeId:
		if err := codec_variant_tag_except_node_id.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptVariantCodecVariantTagExceptByEnc:
		if err := codec_variant_tag_except_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantTagExceptVariantDefault:
		if err := codec_variant_tag_except_by_enc.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecVariantTagExcept: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecVariantTagExcept returns a CodecVariantTagExcept initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecVariantTagExcept().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecVariantTagExcept{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecVariantTagExcept() *CodecVariantTagExcept {
	return &CodecVariantTagExcept{
	}
}

// DecodeCodecVariantTagExcept decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExcept(cursor *codec.SceCursor) (*CodecVariantTagExcept, error) {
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
	var body CodecVariantTagExceptVariant
	switch Header & 0x7F {
	case 33:
		_arm, err := codec_variant_tag_except_qos.DecodeCodecVariantTagExceptQos(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptVariantCodecVariantTagExceptQos(_arm)
	case 66:
		_arm, err := codec_variant_tag_except_timestamp.DecodeCodecVariantTagExceptTimestamp(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptVariantCodecVariantTagExceptTimestamp(_arm)
	case 51:
		_arm, err := codec_variant_tag_except_node_id.DecodeCodecVariantTagExceptNodeId(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptVariantCodecVariantTagExceptNodeId(_arm)
	case 4:
		_arm, err := codec_variant_tag_except_unit.DecodeCodecVariantTagExceptUnit(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantTagExceptVariantCodecVariantTagExceptByEnc(_arm)
	default:
		_arm, err := codec_variant_tag_except_by_enc.DecodeCodecVariantTagExceptByEnc(cursor, byte((Header >> 5) & 0x3))
		if err != nil {
			return nil, err
		}
		_tag := Header & 0x7F
		body = CodecVariantTagExceptVariantDefault{tag: CodecVariantTagExceptUnknownTag{tag: _tag, set: true}, body: _arm}
	}
	return &CodecVariantTagExcept{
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
func (s *CodecVariantTagExcept) ExtId() uint8 {
	return uint8((s.header >> 0) & 0x0F)
}

func (s *CodecVariantTagExcept) SetExtId(v uint8) {
	const _shiftedMask uint8 = 0x0F << 0
	_val := (uint8(v) & 0x0F) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantTagExcept) M() bool {
	return (s.header & 0x10) != 0
}

func (s *CodecVariantTagExcept) SetM(v bool) {
	if v {
		s.header |= 0x10
	} else {
		s.header &^= 0x10
	}
}

func (s *CodecVariantTagExcept) Enc() uint8 {
	return uint8((s.header >> 5) & 0x03)
}

func (s *CodecVariantTagExcept) SetEnc(v uint8) {
	const _shiftedMask uint8 = 0x03 << 5
	_val := (uint8(v) & 0x03) << 5
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantTagExcept) Z() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecVariantTagExcept) SetZ(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecVariantTagExcept into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExcept) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExcept) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 26)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
