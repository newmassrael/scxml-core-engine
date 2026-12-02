// SCE-MAP: codec_zenoh_wireexpr:55 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_wireexpr

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"unicode/utf8"
)

// CodecZenohWireexprSuffixBound is the bound of the suffix element of CodecZenohWireexpr: 0 to 65535 UTF-8 bytes
// (docs/adr/0077 §3). A Text of it is made only within it.
type CodecZenohWireexprSuffixBound struct{}

// Least is the fewest UTF-8 bytes the element holds.
func (CodecZenohWireexprSuffixBound) Least() int { return 0 }

// Most is the most UTF-8 bytes the element holds.
func (CodecZenohWireexprSuffixBound) Most() int { return 65535 }

// CodecZenohWireexprSource is what the encode of CodecZenohWireexpr reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohWireexpr is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohWireexprSource interface {
	Id() uint64
	Suffix() optional.Of[codec.Text[CodecZenohWireexprSuffixBound]]
}

// CodecZenohWireexpr represents the codec frame layout.
type CodecZenohWireexpr struct {
	id uint64
	suffix optional.Of[codec.Text[CodecZenohWireexprSuffixBound]]
}

// MakeCodecZenohWireexpr returns the CodecZenohWireexpr that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohWireexpr, or as its zero value, and is read through its methods.
func MakeCodecZenohWireexpr(id uint64, suffix optional.Of[codec.Text[CodecZenohWireexprSuffixBound]]) CodecZenohWireexpr {
	return CodecZenohWireexpr{id: id, suffix: suffix}
}

// Id returns the element the value presents as Id.
func (s *CodecZenohWireexpr) Id() uint64 {
	return s.id
}

// Suffix returns the element the value presents as Suffix.
func (s *CodecZenohWireexpr) Suffix() optional.Of[codec.Text[CodecZenohWireexprSuffixBound]] {
	return s.suffix
}

// WireSuffixLen returns the suffix_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohWireexpr) WireSuffixLen() optional.Of[uint64] {
	if _v, ok := s.Suffix().Get(); ok {
		return optional.Some(uint64(_v.Len()))
	}
	return optional.None[uint64]()
}

// EncodeSource writes any source of CodecZenohWireexpr into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives suffix_len from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohWireexprSource, w codec.SceSink) error {
	N := CodecZenohWireexprInputN(src)
	var _dSuffixLen uint64
	if src.Suffix().IsPresent() {
		_dSuffixLen = uint64(src.Suffix().Proven().Len())
	}
	if err := codec.WriteVLEU64(w, uint64(src.Id())); err != nil {
		return err
	}
	if N != 0 {
		if err := codec.WriteVLEU64(w, uint64(_dSuffixLen)); err != nil {
			return err
		}
	}
	if src.Suffix().IsPresent() {
		if err := w.WriteBytes([]byte(src.Suffix().Proven().String())); err != nil {
			return err
		}
	}
	return nil
}
// CodecZenohWireexprInputN returns the flag input `N` a source of CodecZenohWireexpr says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `suffix`, 0 where it does not.
func CodecZenohWireexprInputN(src CodecZenohWireexprSource) byte {
	if src.Suffix().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecZenohWireexpr decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohWireexpr(cursor *codec.SceCursor, N byte) (*CodecZenohWireexpr, error) {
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
	Id, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	var SuffixLen optional.Of[uint64]
	if (N & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		SuffixLen = optional.Some(_v)
	}
	var Suffix optional.Of[string]
	if (N & 0x01) != 0 {
		_len := SuffixLen.Proven()
		if _len > 65535 {
			return nil, codec.ErrLengthOutOfRange
		}
		_n := int(_len)
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		if !utf8.Valid(raw) {
			return nil, codec.ErrInvalidUTF8
		}
		Suffix = optional.Some(string(raw))
		if err := cursor.Advance(_n); err != nil {
			return nil, err
		}
	}
	_bSuffix, err := codec.MakeOptionalText[CodecZenohWireexprSuffixBound](Suffix)
	if err != nil {
		return nil, err
	}
	return &CodecZenohWireexpr{
		id: Id,
		suffix: _bSuffix,
	}, nil
}

// Encode writes the CodecZenohWireexpr into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohWireexpr) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohWireexpr) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 65553)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
