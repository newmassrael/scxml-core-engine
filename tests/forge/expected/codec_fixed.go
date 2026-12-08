// SCE-MAP: codec_fixed:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_fixed

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecFixedSource is what the encode of CodecFixed reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecFixed is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecFixedSource interface {
	Header() uint8
	Payload() uint8
}

// CodecFixed represents the codec frame layout.
type CodecFixed struct {
	header uint8
	payload uint8
}

// MakeCodecFixed returns the CodecFixed that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecFixed, or as its zero value, and is read through its methods.
func MakeCodecFixed(header uint8, payload uint8) CodecFixed {
	return CodecFixed{header: header, payload: payload}
}

// Header returns the element the value presents as Header.
func (s *CodecFixed) Header() uint8 {
	return s.header
}

// Payload returns the element the value presents as Payload.
func (s *CodecFixed) Payload() uint8 {
	return s.payload
}

// CodecFixedOverrides holds the one-bit flags of CodecFixed a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecFixed ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecFixedOverrides struct {
	// HeaderAck is the `ack` flag of `header`, where a parent sets it.
	HeaderAck optional.Of[bool]
}

// EncodeSource writes any source of CodecFixed into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecFixedSource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecFixedOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecFixedSource, w codec.SceSink, overrides CodecFixedOverrides) error {
	_dVersion := uint16(0x12C)
	_cHeader := src.Header()
	_cHeader = (_cHeader &^ 0x1) | (uint8(0x0 & 0x1) << 0)
	_cHeader = (_cHeader &^ 0x1E) | (uint8(0xA & 0xF) << 1)
	if _o, ok := overrides.HeaderAck.Get(); ok {
		_cHeader &^= 0x20
		if _o {
			_cHeader |= 0x20
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	if err := codec.WriteVLEU16(w, uint16(_dVersion)); err != nil {
		return err
	}
	if err := w.WriteBytes([]byte{byte(src.Payload())}); err != nil {
		return err
	}
	return nil
}

// NewCodecFixed returns a CodecFixed initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecFixed().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecFixed{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecFixed() *CodecFixed {
	return &CodecFixed{
		header: uint8(0x14),
	}
}

// DecodeCodecFixed decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecFixed(cursor *codec.SceCursor) (*CodecFixed, error) {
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
	var Header uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Header = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	if (Header & 0x1F) != 0x14 {
		return nil, codec.ErrFixedValueMismatch
	}
	Version, err := cursor.ReadVLEU16()
	if err != nil { return nil, err }
	if Version != 0x12C {
		return nil, codec.ErrFixedValueMismatch
	}
	var Payload uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Payload = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	return &CodecFixed{
		header: Header,
		payload: Payload,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecFixed) Ack() bool {
	return (s.header & 0x20) != 0
}

func (s *CodecFixed) SetAck(v bool) {
	if v {
		s.header |= 0x20
	} else {
		s.header &^= 0x20
	}
}

// Encode writes the CodecFixed into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecFixed) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecFixed) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 5)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
