// SCE-MAP: codec_fixed_parent:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_fixed_parent

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_fixed"
	"example.com/sce-forge/codec_fixed_other"
)

// CodecFixedParentVariant is the arm of the variant a CodecFixedParent holds (docs/adr/0081 §2):
// one of CodecFixedParentVariantCodecFixed, CodecFixedParentVariantCodecFixedOther, which only this package declares.
type CodecFixedParentVariant interface {
	isCodecFixedParentVariant()
}

// CodecFixedParentVariantCodecFixed is the arm of CodecFixedParentVariant whose body is a CodecFixed, chosen by the tag 0x0.
type CodecFixedParentVariantCodecFixed struct {
	body codec_fixed.CodecFixedSource
}

// MakeCodecFixedParentVariantCodecFixed returns the arm that holds what it is handed.
func MakeCodecFixedParentVariantCodecFixed(body codec_fixed.CodecFixedSource) CodecFixedParentVariantCodecFixed {
	return CodecFixedParentVariantCodecFixed{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecFixed its codec makes by default.
func (a CodecFixedParentVariantCodecFixed) Body() codec_fixed.CodecFixedSource {
	if a.body == nil {
		return codec_fixed.NewCodecFixed()
	}
	return a.body
}

func (CodecFixedParentVariantCodecFixed) isCodecFixedParentVariant() {}

// CodecFixedParentVariantCodecFixedOther is the arm of CodecFixedParentVariant whose body is a CodecFixedOther, chosen by the tag 0x1.
type CodecFixedParentVariantCodecFixedOther struct {
	body codec_fixed_other.CodecFixedOtherSource
}

// MakeCodecFixedParentVariantCodecFixedOther returns the arm that holds what it is handed.
func MakeCodecFixedParentVariantCodecFixedOther(body codec_fixed_other.CodecFixedOtherSource) CodecFixedParentVariantCodecFixedOther {
	return CodecFixedParentVariantCodecFixedOther{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecFixedOther its codec makes by default.
func (a CodecFixedParentVariantCodecFixedOther) Body() codec_fixed_other.CodecFixedOtherSource {
	if a.body == nil {
		return codec_fixed_other.NewCodecFixedOther()
	}
	return a.body
}

func (CodecFixedParentVariantCodecFixedOther) isCodecFixedParentVariant() {}

// CodecFixedParentSource is what the encode of CodecFixedParent reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecFixedParent is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecFixedParentSource interface {
	Body() CodecFixedParentVariant
}

// CodecFixedParent represents the codec frame layout.
type CodecFixedParent struct {
	body CodecFixedParentVariant
}

// MakeCodecFixedParent returns the CodecFixedParent that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecFixedParent, or as its zero value, and is read through its methods.
func MakeCodecFixedParent(body CodecFixedParentVariant) CodecFixedParent {
	return CodecFixedParent{body: body}
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecFixedParentVariantCodecFixed{}.
func (s *CodecFixedParent) Body() CodecFixedParentVariant {
	if s.body == nil {
		return CodecFixedParentVariantCodecFixed{}
	}
	return s.body
}

// EncodeSource writes any source of CodecFixedParent into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecFixedParentSource, w codec.SceSink) error {
	_rBody := src.Body()
	switch _b := _rBody.(type) {
	case CodecFixedParentVariantCodecFixed:
		if err := codec_fixed.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecFixedParentVariantCodecFixedOther:
		if err := codec_fixed_other.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecFixedParent: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecFixedParent returns a CodecFixedParent initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecFixedParent().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecFixedParent{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecFixedParent() *CodecFixedParent {
	return &CodecFixedParent{
	}
}

// DecodeCodecFixedParent decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecFixedParent(cursor *codec.SceCursor) (*CodecFixedParent, error) {
	// RFC §synth-5-B peek-byte / streaming-prefix:
	// streaming prefix decode (variable-length fields supported via
	// per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
	// mode additionally peeks the cursor's next byte for variant tag
	// without advancing — arm body decoder reads it as own header.
	_peekSlice, err := cursor.PeekSlice(1)
	if err != nil {
		return nil, err
	}
	_peek := _peekSlice[0]
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecFixedParentVariant
	switch uint8((_peek >> 0) & 0x01) {
	case 0:
		_arm, err := codec_fixed.DecodeCodecFixed(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecFixedParentVariantCodecFixed(_arm)
	case 1:
		_arm, err := codec_fixed_other.DecodeCodecFixedOther(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecFixedParentVariantCodecFixedOther(_arm)
	default:
		// codec/variant-arm-unreachable rejected this case at parse time.
		return nil, codec.ErrNeedMoreBytes
	}
	return &CodecFixedParent{
		body: body,
	}, nil
}

// CodecFixedParentVisitor is what DispatchCodecFixedParent hands the arm a frame's
// tag names to (docs/adr/0202): one method per arm, handed the body its decode
// read whole. What the method answers is what DispatchCodecFixedParent answers.
type CodecFixedParentVisitor[R any] interface {
	// VisitCodecFixed is handed the body of the arm CodecFixed.
	VisitCodecFixed(body *codec_fixed.CodecFixed) R
	// VisitCodecFixedOther is handed the body of the arm CodecFixedOther.
	VisitCodecFixedOther(body *codec_fixed_other.CodecFixedOther) R
}

// DispatchCodecFixedParent reads the frame at cursor as the arm its tag names and
// hands that arm's body to the arm's method of visitor (docs/adr/0202): its answer
// is the answer. The cursor moves past the frame where the arm's body was
// decoded whole; a frame the arm's decode refuses returns its error, no method
// is handed it, and the cursor stays where the frame starts.
func DispatchCodecFixedParent[R any](cursor *codec.SceCursor, visitor CodecFixedParentVisitor[R]) (R, error) {
	var none R
	_peekSlice, err := cursor.PeekSlice(1)
	if err != nil {
		return none, err
	}
	_peek := _peekSlice[0]
	switch uint8((_peek >> 0) & 0x01) {
	case 0:
		body, err := codec_fixed.DecodeCodecFixed(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecFixed(body), nil
	case 1:
		body, err := codec_fixed_other.DecodeCodecFixedOther(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecFixedOther(body), nil
	default:
		// codec/variant-arm-unreachable proves the arms cover every tag the
		// bits hold, so no frame reaches here.
		return none, codec.ErrUndeclaredEnumValue
	}
}

// Encode writes the CodecFixedParent into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecFixedParent) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecFixedParent) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 5)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
