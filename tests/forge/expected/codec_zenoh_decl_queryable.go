// SCE-MAP: codec_zenoh_decl_queryable:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_decl_queryable

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_zenoh_wireexpr"
)

// CodecZenohDeclQueryableZ is the Z group of CodecZenohDeclQueryable where `Z` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecZenohDeclQueryableZ struct {
	extType uint8
	extValue uint64
}

// MakeCodecZenohDeclQueryableZ returns the arm that holds each member it is handed.
func MakeCodecZenohDeclQueryableZ(extType uint8, extValue uint64) CodecZenohDeclQueryableZ {
	return CodecZenohDeclQueryableZ{extType: extType, extValue: extValue}
}

// ExtType returns the member the arm presents as ExtType.
func (a CodecZenohDeclQueryableZ) ExtType() uint8 {
	return a.extType
}

// ExtValue returns the member the arm presents as ExtValue.
func (a CodecZenohDeclQueryableZ) ExtValue() uint64 {
	return a.extValue
}

// CodecZenohDeclQueryableSource is what the encode of CodecZenohDeclQueryable reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohDeclQueryable is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohDeclQueryableSource interface {
	Id() uint32
	Wireexpr() codec_zenoh_wireexpr.CodecZenohWireexprSource
	Z() optional.Of[CodecZenohDeclQueryableZ]
}

// CodecZenohDeclQueryable represents the codec frame layout.
type CodecZenohDeclQueryable struct {
	id uint32
	wireexpr codec_zenoh_wireexpr.CodecZenohWireexprSource
	z optional.Of[CodecZenohDeclQueryableZ]
}

// MakeCodecZenohDeclQueryable returns the CodecZenohDeclQueryable that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohDeclQueryable, or as its zero value, and is read through its methods.
func MakeCodecZenohDeclQueryable(id uint32, wireexpr codec_zenoh_wireexpr.CodecZenohWireexprSource, z optional.Of[CodecZenohDeclQueryableZ]) CodecZenohDeclQueryable {
	return CodecZenohDeclQueryable{id: id, wireexpr: wireexpr, z: z}
}

// Id returns the element the value presents as Id.
func (s *CodecZenohDeclQueryable) Id() uint32 {
	return s.id
}

// Wireexpr returns the element the value presents as Wireexpr.
func (s *CodecZenohDeclQueryable) Wireexpr() codec_zenoh_wireexpr.CodecZenohWireexprSource {
	if s.wireexpr == nil {
		return &codec_zenoh_wireexpr.CodecZenohWireexpr{}
	}
	return s.wireexpr
}

// Z returns the element the value presents as Z.
func (s *CodecZenohDeclQueryable) Z() optional.Of[CodecZenohDeclQueryableZ] {
	return s.z
}

// EncodeSource writes any source of CodecZenohDeclQueryable into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohDeclQueryableSource, w codec.SceSink) error {
	_rZ := src.Z()
	var _mExtType optional.Of[uint8]
	var _mExtValue optional.Of[uint64]
	if _h, ok := _rZ.Get(); ok {
		_g := _h
		_mExtType = optional.Some(_g.ExtType())
		_mExtValue = optional.Some(_g.ExtValue())
	}
	if err := codec.WriteVLEU32(w, uint32(src.Id())); err != nil {
		return err
	}
	if err := codec_zenoh_wireexpr.EncodeSource(src.Wireexpr(), w); err != nil {
		return err
	}
	if _mExtType.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mExtType.Proven())}); err != nil {
			return err
		}
	}
	if _mExtValue.IsPresent() {
		if err := codec.WriteVLEU64(w, uint64(_mExtValue.Proven())); err != nil {
			return err
		}
	}
	return nil
}
// CodecZenohDeclQueryableInputZ returns the flag input `Z` a source of CodecZenohDeclQueryable says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecZenohDeclQueryableInputZ(src CodecZenohDeclQueryableSource) byte {
	_rZ := src.Z()
	var _iZ uint64
	if _rZ.IsPresent() {
		_iZ = 1
	}
	return byte(_iZ)
}


// DecodeCodecZenohDeclQueryable decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohDeclQueryable(cursor *codec.SceCursor, N byte, Z byte) (*CodecZenohDeclQueryable, error) {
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
	var Wireexpr codec_zenoh_wireexpr.CodecZenohWireexpr
	{
		_emb, err := codec_zenoh_wireexpr.DecodeCodecZenohWireexpr(cursor, N)
		if err != nil {
			return nil, err
		}
		Wireexpr = *_emb
	}
	var ExtType optional.Of[uint8]
	if (Z & 0x01) != 0 {
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		_v := raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
		ExtType = optional.Some(_v)
	}
	var ExtValue optional.Of[uint64]
	if (Z & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		ExtValue = optional.Some(_v)
	}
	var _gZ optional.Of[CodecZenohDeclQueryableZ]
	if (Z & 0x1) != 0 {
		_gZ = optional.Some[CodecZenohDeclQueryableZ](MakeCodecZenohDeclQueryableZ(ExtType.Proven(), ExtValue.Proven()))
	}
	return &CodecZenohDeclQueryable{
		id: Id,
		wireexpr: &Wireexpr,
		z: _gZ,
	}, nil
}

// Encode writes the CodecZenohDeclQueryable into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohDeclQueryable) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohDeclQueryable) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 65570)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
