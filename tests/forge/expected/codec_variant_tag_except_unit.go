// SCE-MAP: codec_variant_tag_except_unit:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except_unit

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
)

// CodecVariantTagExceptUnitSource is what the encode of CodecVariantTagExceptUnit reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExceptUnit is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptUnitSource interface {
}

// CodecVariantTagExceptUnit represents the codec frame layout.
type CodecVariantTagExceptUnit struct {
}

// MakeCodecVariantTagExceptUnit returns the CodecVariantTagExceptUnit that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExceptUnit, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExceptUnit() CodecVariantTagExceptUnit {
	return CodecVariantTagExceptUnit{}
}

// EncodeSource writes any source of CodecVariantTagExceptUnit into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptUnitSource, w codec.SceSink) error {
	return nil
}

// DecodeCodecVariantTagExceptUnit decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExceptUnit(cursor *codec.SceCursor) (*CodecVariantTagExceptUnit, error) {
	// RFC §synth-5-B empty body — zero-byte payload, no cursor work.
	_ = cursor
	return &CodecVariantTagExceptUnit{}, nil
}

// Encode writes the CodecVariantTagExceptUnit into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExceptUnit) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExceptUnit) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
