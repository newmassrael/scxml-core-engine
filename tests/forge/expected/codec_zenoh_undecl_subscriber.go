// SCE-MAP: codec_zenoh_undecl_subscriber:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_undecl_subscriber

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_zenoh_decl_ext_keyexpr"
)

// CodecZenohUndeclSubscriberSource is what the encode of CodecZenohUndeclSubscriber reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohUndeclSubscriber is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohUndeclSubscriberSource interface {
	Id() uint32
	ExtKeyexpr() optional.Of[codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexprSource]
}

// CodecZenohUndeclSubscriber represents the codec frame layout.
type CodecZenohUndeclSubscriber struct {
	id uint32
	extKeyexpr optional.Of[codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexprSource]
}

// MakeCodecZenohUndeclSubscriber returns the CodecZenohUndeclSubscriber that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohUndeclSubscriber, or as its zero value, and is read through its methods.
func MakeCodecZenohUndeclSubscriber(id uint32, extKeyexpr optional.Of[codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexprSource]) CodecZenohUndeclSubscriber {
	return CodecZenohUndeclSubscriber{id: id, extKeyexpr: extKeyexpr}
}

// Id returns the element the value presents as Id.
func (s *CodecZenohUndeclSubscriber) Id() uint32 {
	return s.id
}

// ExtKeyexpr returns the element the value presents as ExtKeyexpr.
func (s *CodecZenohUndeclSubscriber) ExtKeyexpr() optional.Of[codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexprSource] {
	return s.extKeyexpr
}

// EncodeSource writes any source of CodecZenohUndeclSubscriber into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohUndeclSubscriberSource, w codec.SceSink) error {
	if err := codec.WriteVLEU32(w, uint32(src.Id())); err != nil {
		return err
	}
	if src.ExtKeyexpr().IsPresent() {
		if err := codec_zenoh_decl_ext_keyexpr.EncodeSource(src.ExtKeyexpr().Proven(), w); err != nil {
			return err
		}
	}
	return nil
}
// CodecZenohUndeclSubscriberInputZ returns the flag input `Z` a source of CodecZenohUndeclSubscriber says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `ext_keyexpr`, 0 where it does not.
func CodecZenohUndeclSubscriberInputZ(src CodecZenohUndeclSubscriberSource) byte {
	if src.ExtKeyexpr().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecZenohUndeclSubscriber decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohUndeclSubscriber(cursor *codec.SceCursor, Z byte) (*CodecZenohUndeclSubscriber, error) {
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
	Id, err := cursor.ReadVLEU32()
	if err != nil { return nil, err }
	var ExtKeyexpr optional.Of[codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexpr]
	if (Z & 0x01) != 0 {
		_emb, err := codec_zenoh_decl_ext_keyexpr.DecodeCodecZenohDeclExtKeyexpr(cursor)
		if err != nil {
			return nil, err
		}
		ExtKeyexpr = optional.Some(*_emb)
	}
	return &CodecZenohUndeclSubscriber{
		id: Id,
		extKeyexpr: optional.Convert(ExtKeyexpr, func(b codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexpr) codec_zenoh_decl_ext_keyexpr.CodecZenohDeclExtKeyexprSource { return &b }),
	}, nil
}

// Encode writes the CodecZenohUndeclSubscriber into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohUndeclSubscriber) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohUndeclSubscriber) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 65560)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
