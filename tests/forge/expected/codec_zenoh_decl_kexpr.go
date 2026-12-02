// SCE-MAP: codec_zenoh_decl_kexpr:47 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_decl_kexpr

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_zenoh_wireexpr"
)

// CodecZenohDeclKexprSource is what the encode of CodecZenohDeclKexpr reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohDeclKexpr is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohDeclKexprSource interface {
	Id() uint16
	Wireexpr() codec_zenoh_wireexpr.CodecZenohWireexprSource
}

// CodecZenohDeclKexpr represents the codec frame layout.
type CodecZenohDeclKexpr struct {
	id uint16
	wireexpr codec_zenoh_wireexpr.CodecZenohWireexprSource
}

// MakeCodecZenohDeclKexpr returns the CodecZenohDeclKexpr that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohDeclKexpr, or as its zero value, and is read through its methods.
func MakeCodecZenohDeclKexpr(id uint16, wireexpr codec_zenoh_wireexpr.CodecZenohWireexprSource) CodecZenohDeclKexpr {
	return CodecZenohDeclKexpr{id: id, wireexpr: wireexpr}
}

// Id returns the element the value presents as Id.
func (s *CodecZenohDeclKexpr) Id() uint16 {
	return s.id
}

// Wireexpr returns the element the value presents as Wireexpr.
func (s *CodecZenohDeclKexpr) Wireexpr() codec_zenoh_wireexpr.CodecZenohWireexprSource {
	if s.wireexpr == nil {
		return &codec_zenoh_wireexpr.CodecZenohWireexpr{}
	}
	return s.wireexpr
}

// EncodeSource writes any source of CodecZenohDeclKexpr into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohDeclKexprSource, w codec.SceSink) error {
	if err := codec.WriteVLEU16(w, uint16(src.Id())); err != nil {
		return err
	}
	if err := codec_zenoh_wireexpr.EncodeSource(src.Wireexpr(), w); err != nil {
		return err
	}
	return nil
}

// DecodeCodecZenohDeclKexpr decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohDeclKexpr(cursor *codec.SceCursor, N byte) (*CodecZenohDeclKexpr, error) {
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
	Id, err := cursor.ReadVLEU16()
	if err != nil { return nil, err }
	var Wireexpr codec_zenoh_wireexpr.CodecZenohWireexpr
	{
		_emb, err := codec_zenoh_wireexpr.DecodeCodecZenohWireexpr(cursor, N)
		if err != nil {
			return nil, err
		}
		Wireexpr = *_emb
	}
	return &CodecZenohDeclKexpr{
		id: Id,
		wireexpr: &Wireexpr,
	}, nil
}

// Encode writes the CodecZenohDeclKexpr into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohDeclKexpr) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohDeclKexpr) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 65556)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
