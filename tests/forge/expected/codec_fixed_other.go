// SCE-MAP: codec_fixed_other:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_fixed_other

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecFixedOtherSource is what the encode of CodecFixedOther reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecFixedOther is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecFixedOtherSource interface {
	Header() uint8
	Code() uint8
}

// CodecFixedOther represents the codec frame layout.
type CodecFixedOther struct {
	header uint8
	code uint8
}

// MakeCodecFixedOther returns the CodecFixedOther that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecFixedOther, or as its zero value, and is read through its methods.
func MakeCodecFixedOther(header uint8, code uint8) CodecFixedOther {
	return CodecFixedOther{header: header, code: code}
}

// Header returns the element the value presents as Header.
func (s *CodecFixedOther) Header() uint8 {
	return s.header
}

// Code returns the element the value presents as Code.
func (s *CodecFixedOther) Code() uint8 {
	return s.code
}

// CodecFixedOtherOverrides holds the one-bit flags of CodecFixedOther a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecFixedOther ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecFixedOtherOverrides struct {
	// HeaderUrgent is the `urgent` flag of `header`, where a parent sets it.
	HeaderUrgent optional.Of[bool]
}

// EncodeSource writes any source of CodecFixedOther into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecFixedOtherSource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecFixedOtherOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecFixedOtherSource, w codec.SceSink, overrides CodecFixedOtherOverrides) error {
	_dMarker := uint16(0xCAFE)
	_cHeader := src.Header()
	_cHeader = (_cHeader &^ 0x1) | (uint8(0x1 & 0x1) << 0)
	if _o, ok := overrides.HeaderUrgent.Get(); ok {
		_cHeader &^= 0x2
		if _o {
			_cHeader |= 0x2
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	if err := w.WriteBytes([]byte{byte(_dMarker >> 8 & 0xFF), byte(_dMarker & 0xFF)}); err != nil {
		return err
	}
	if err := w.WriteBytes([]byte{byte(src.Code())}); err != nil {
		return err
	}
	return nil
}

// NewCodecFixedOther returns a CodecFixedOther initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecFixedOther().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecFixedOther{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecFixedOther() *CodecFixedOther {
	return &CodecFixedOther{
		header: uint8(0x01),
	}
}

// DecodeCodecFixedOther decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecFixedOther(cursor *codec.SceCursor) (*CodecFixedOther, error) {
	raw, err := cursor.PeekSlice(4)
	if err != nil {
		return nil, err
	}
	Header := raw[0]
	if (Header & 0x1) != 0x1 {
		return nil, codec.ErrFixedValueMismatch
	}
	Marker := uint16(raw[1])<<8 | uint16(raw[2])
	if Marker != 0xCAFE {
		return nil, codec.ErrFixedValueMismatch
	}
	Code := raw[3]
	value := &CodecFixedOther{
		header: Header,
		code: Code,
	}
	if err := cursor.Advance(4); err != nil {
		return nil, err
	}
	return value, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecFixedOther) Urgent() bool {
	return (s.header & 0x02) != 0
}

func (s *CodecFixedOther) SetUrgent(v bool) {
	if v {
		s.header |= 0x02
	} else {
		s.header &^= 0x02
	}
}

// Encode writes the CodecFixedOther into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecFixedOther) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecFixedOther) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 4)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
