// SCE-MAP: codec_variant_tag_except_timestamp:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except_timestamp

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
)

// CodecVariantTagExceptTimestampValueBound is the bound of the value element of CodecVariantTagExceptTimestamp: 0 to 16 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecVariantTagExceptTimestampValueBound struct{}

// Least is the fewest bytes the element holds.
func (CodecVariantTagExceptTimestampValueBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecVariantTagExceptTimestampValueBound) Most() int { return 16 }

// CodecVariantTagExceptTimestampSource is what the encode of CodecVariantTagExceptTimestamp reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExceptTimestamp is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptTimestampSource interface {
	Value() codec.Bytes[CodecVariantTagExceptTimestampValueBound]
}

// CodecVariantTagExceptTimestamp represents the codec frame layout.
type CodecVariantTagExceptTimestamp struct {
	value codec.Bytes[CodecVariantTagExceptTimestampValueBound]
}

// MakeCodecVariantTagExceptTimestamp returns the CodecVariantTagExceptTimestamp that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExceptTimestamp, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExceptTimestamp(value codec.Bytes[CodecVariantTagExceptTimestampValueBound]) CodecVariantTagExceptTimestamp {
	return CodecVariantTagExceptTimestamp{value: value}
}

// Value returns the element the value presents as Value.
func (s *CodecVariantTagExceptTimestamp) Value() codec.Bytes[CodecVariantTagExceptTimestampValueBound] {
	return s.value
}

// WireValueLen returns the value_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecVariantTagExceptTimestamp) WireValueLen() uint64 {
	return uint64(s.Value().Len())
}

// EncodeSource writes any source of CodecVariantTagExceptTimestamp into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives value_len from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptTimestampSource, w codec.SceSink) error {
	_dValueLen := uint64(src.Value().Len())
	if err := codec.WriteVLEU64(w, uint64(_dValueLen)); err != nil {
		return err
	}
	if err := w.WriteBytes(src.Value().Bytes()); err != nil {
		return err
	}
	return nil
}

// DecodeCodecVariantTagExceptTimestamp decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExceptTimestamp(cursor *codec.SceCursor) (*CodecVariantTagExceptTimestamp, error) {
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
	ValueLen, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	var Value []byte
	{
		_len := ValueLen
		if _len > 16 {
			return nil, codec.ErrLengthOutOfRange
		}
		_n := int(_len)
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		Value = append([]byte(nil), raw...)
		if err := cursor.Advance(_n); err != nil {
			return nil, err
		}
	}
	_bValue, err := codec.MakeBytes[CodecVariantTagExceptTimestampValueBound](Value)
	if err != nil {
		return nil, err
	}
	return &CodecVariantTagExceptTimestamp{
		value: _bValue,
	}, nil
}

// Encode writes the CodecVariantTagExceptTimestamp into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExceptTimestamp) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExceptTimestamp) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 25)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
