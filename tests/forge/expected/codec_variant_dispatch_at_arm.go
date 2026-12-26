// SCE-MAP: codec_variant_dispatch_at_arm:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_dispatch_at_arm

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_variant_tag_except_qos"
	"example.com/sce-forge/codec_variant_tag_except_by_enc"
)

// CodecVariantDispatchAtArmUnknownTag is the tag the catch-all arm of CodecVariantDispatchAtArm's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x0, the least such tag.
type CodecVariantDispatchAtArmUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecVariantDispatchAtArmUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it.
func MakeCodecVariantDispatchAtArmUnknownTag(tag uint8) (CodecVariantDispatchAtArmUnknownTag, bool) {
	if tag >= 0x1 && tag <= 0x2 || tag > 0x7 {
		return CodecVariantDispatchAtArmUnknownTag{}, false
	}
	return CodecVariantDispatchAtArmUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecVariantDispatchAtArmUnknownTag) Value() uint8 {
	if !t.set {
		return 0x0
	}
	return t.tag
}

// CodecVariantDispatchAtArmVariant is the arm of the variant a CodecVariantDispatchAtArm holds (docs/adr/0081 §2):
// one of CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos, CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc, CodecVariantDispatchAtArmVariantDefault, which only this package declares.
type CodecVariantDispatchAtArmVariant interface {
	isCodecVariantDispatchAtArmVariant()
}

// CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos is the arm of CodecVariantDispatchAtArmVariant whose body is a CodecVariantTagExceptQos, chosen by the tag 0x1.
type CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos struct {
	body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource
}

// MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptQos returns the arm that holds what it is handed.
func MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptQos(body codec_variant_tag_except_qos.CodecVariantTagExceptQosSource) CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos {
	return CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptQos its codec makes by default.
func (a CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos) Body() codec_variant_tag_except_qos.CodecVariantTagExceptQosSource {
	if a.body == nil {
		return &codec_variant_tag_except_qos.CodecVariantTagExceptQos{}
	}
	return a.body
}

func (CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos) isCodecVariantDispatchAtArmVariant() {}

// CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc is the arm of CodecVariantDispatchAtArmVariant whose body is a CodecVariantTagExceptByEnc, chosen by the tag 0x2.
type CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc struct {
	body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource
}

// MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc returns the arm that holds what it is handed.
func MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc(body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc {
	return CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptByEnc its codec makes by default.
func (a CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc) Body() codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource {
	if a.body == nil {
		return codec_variant_tag_except_by_enc.NewCodecVariantTagExceptByEnc()
	}
	return a.body
}

func (CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc) isCodecVariantDispatchAtArmVariant() {}

// CodecVariantDispatchAtArmVariantDefault is the arm of CodecVariantDispatchAtArmVariant whose body is a CodecVariantTagExceptByEnc, chosen by every tag no arm names.
type CodecVariantDispatchAtArmVariantDefault struct {
	tag  CodecVariantDispatchAtArmUnknownTag
	body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource
}

// MakeCodecVariantDispatchAtArmVariantDefault returns the arm that holds what it is handed.
func MakeCodecVariantDispatchAtArmVariantDefault(tag CodecVariantDispatchAtArmUnknownTag, body codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) CodecVariantDispatchAtArmVariantDefault {
	return CodecVariantDispatchAtArmVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecVariantTagExceptByEnc its codec makes by default.
func (a CodecVariantDispatchAtArmVariantDefault) Body() codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource {
	if a.body == nil {
		return codec_variant_tag_except_by_enc.NewCodecVariantTagExceptByEnc()
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecVariantDispatchAtArmVariantDefault) Tag() CodecVariantDispatchAtArmUnknownTag {
	return a.tag
}

func (CodecVariantDispatchAtArmVariantDefault) isCodecVariantDispatchAtArmVariant() {}

// CodecVariantDispatchAtArmSource is what the encode of CodecVariantDispatchAtArm reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantDispatchAtArm is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantDispatchAtArmSource interface {
	Header() uint8
	Body() CodecVariantDispatchAtArmVariant
}

// CodecVariantDispatchAtArm represents the codec frame layout.
type CodecVariantDispatchAtArm struct {
	header uint8
	body CodecVariantDispatchAtArmVariant
}

// MakeCodecVariantDispatchAtArm returns the CodecVariantDispatchAtArm that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantDispatchAtArm, or as its zero value, and is read through its methods.
func MakeCodecVariantDispatchAtArm(header uint8, body CodecVariantDispatchAtArmVariant) CodecVariantDispatchAtArm {
	return CodecVariantDispatchAtArm{header: header, body: body}
}

// Header returns the element the value presents as Header.
func (s *CodecVariantDispatchAtArm) Header() uint8 {
	return s.header
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos{}.
func (s *CodecVariantDispatchAtArm) Body() CodecVariantDispatchAtArmVariant {
	if s.body == nil {
		return CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos{}
	}
	return s.body
}

// CodecVariantDispatchAtArmOverrides holds the one-bit flags of CodecVariantDispatchAtArm a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecVariantDispatchAtArm ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecVariantDispatchAtArmOverrides struct {
	// HeaderMore is the `more` flag of `header`, where a parent sets it.
	HeaderMore optional.Of[bool]
}

// EncodeSource writes any source of CodecVariantDispatchAtArm into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It returns codec.ErrLengthOutOfRange for
// a value no frame carries, before it writes a byte to w, and otherwise only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantDispatchAtArmSource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecVariantDispatchAtArmOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecVariantDispatchAtArmSource, w codec.SceSink, overrides CodecVariantDispatchAtArmOverrides) error {
	_rBody := src.Body()
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos:
		_tBody = 0x1
	case CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc:
		_tBody = 0x2
	case CodecVariantDispatchAtArmVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	var _pHeaderEnc uint64
	_pHeaderEncSaid := false
	switch _a := _rBody.(type) {
	case CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc:
		_pHeaderEncSaid = true
		switch _b := _a.Body().Body().(type) {
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit:
			_pHeaderEnc |= 0x0
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos:
			_pHeaderEnc |= 0x1
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp:
			_pHeaderEnc |= 0x2
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantDefault:
			_pHeaderEnc |= uint64(_b.Tag().Value())
		}
	case CodecVariantDispatchAtArmVariantDefault:
		_pHeaderEncSaid = true
		switch _b := _a.Body().Body().(type) {
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptUnit:
			_pHeaderEnc |= 0x0
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptQos:
			_pHeaderEnc |= 0x1
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantCodecVariantTagExceptTimestamp:
			_pHeaderEnc |= 0x2
		case codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariantDefault:
			_pHeaderEnc |= uint64(_b.Tag().Value())
		}
	}
	_cHeader := src.Header()
	_cHeader = (_cHeader &^ 0x7) | (uint8(_tBody & 0x7) << 0)
	if _pHeaderEncSaid {
		if _pHeaderEnc > 0x3 {
			return codec.ErrLengthOutOfRange
		}
		_cHeader = (_cHeader &^ 0x30) | (uint8(_pHeaderEnc & 0x3) << 4)
	}
	if _o, ok := overrides.HeaderMore.Get(); ok {
		_cHeader &^= 0x80
		if _o {
			_cHeader |= 0x80
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	switch _b := _rBody.(type) {
	case CodecVariantDispatchAtArmVariantCodecVariantTagExceptQos:
		if err := codec_variant_tag_except_qos.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc:
		if err := codec_variant_tag_except_by_enc.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecVariantDispatchAtArmVariantDefault:
		if err := codec_variant_tag_except_by_enc.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecVariantDispatchAtArm: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecVariantDispatchAtArm returns a CodecVariantDispatchAtArm initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecVariantDispatchAtArm().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecVariantDispatchAtArm{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecVariantDispatchAtArm() *CodecVariantDispatchAtArm {
	return &CodecVariantDispatchAtArm{
	}
}

// DecodeCodecVariantDispatchAtArm decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantDispatchAtArm(cursor *codec.SceCursor) (*CodecVariantDispatchAtArm, error) {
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
	var body CodecVariantDispatchAtArmVariant
	switch uint8((Header >> 0) & 0x07) {
	case 1:
		_arm, err := codec_variant_tag_except_qos.DecodeCodecVariantTagExceptQos(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptQos(_arm)
	case 2:
		_arm, err := codec_variant_tag_except_by_enc.DecodeCodecVariantTagExceptByEnc(cursor, byte((Header >> 4) & 0x3))
		if err != nil {
			return nil, err
		}
		body = MakeCodecVariantDispatchAtArmVariantCodecVariantTagExceptByEnc(_arm)
	default:
		_arm, err := codec_variant_tag_except_by_enc.DecodeCodecVariantTagExceptByEnc(cursor, byte((Header >> 4) & 0x3))
		if err != nil {
			return nil, err
		}
		_tag := uint8((Header >> 0) & 0x07)
		body = MakeCodecVariantDispatchAtArmVariantDefault(CodecVariantDispatchAtArmUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecVariantDispatchAtArm{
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
func (s *CodecVariantDispatchAtArm) Kind() uint8 {
	return uint8((s.header >> 0) & 0x07)
}

func (s *CodecVariantDispatchAtArm) SetKind(v uint8) {
	const _shiftedMask uint8 = 0x07 << 0
	_val := (uint8(v) & 0x07) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantDispatchAtArm) Enc() uint8 {
	return uint8((s.header >> 4) & 0x03)
}

func (s *CodecVariantDispatchAtArm) SetEnc(v uint8) {
	const _shiftedMask uint8 = 0x03 << 4
	_val := (uint8(v) & 0x03) << 4
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecVariantDispatchAtArm) More() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecVariantDispatchAtArm) SetMore(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecVariantDispatchAtArm into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantDispatchAtArm) Encode(w codec.SceSink) error {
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
func (s *CodecVariantDispatchAtArm) EncodeToBytes() ([]byte, error) {
	_dst := make([]byte, 0, 26)
	if err := s.Encode(codec.NewBytesSink(&_dst)); err != nil {
		return nil, err
	}
	return _dst, nil
}
