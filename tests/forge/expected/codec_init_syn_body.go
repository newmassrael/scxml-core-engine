// SCE-MAP: codec_init_syn_body:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_init_syn_body

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecInitSynBodyS is the S group of CodecInitSynBody where `S` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecInitSynBodyS struct {
	snRes uint8
	batchSize uint16
}

// MakeCodecInitSynBodyS returns the arm that holds each member it is handed.
func MakeCodecInitSynBodyS(snRes uint8, batchSize uint16) CodecInitSynBodyS {
	return CodecInitSynBodyS{snRes: snRes, batchSize: batchSize}
}

// SnRes returns the member the arm presents as SnRes.
func (a CodecInitSynBodyS) SnRes() uint8 {
	return a.snRes
}

// BatchSize returns the member the arm presents as BatchSize.
func (a CodecInitSynBodyS) BatchSize() uint16 {
	return a.batchSize
}

// CodecInitSynBodySource is what the encode of CodecInitSynBody reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecInitSynBody is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecInitSynBodySource interface {
	Version() uint8
	S() optional.Of[CodecInitSynBodyS]
}

// CodecInitSynBody represents the codec frame layout.
type CodecInitSynBody struct {
	version uint8
	s optional.Of[CodecInitSynBodyS]
}

// MakeCodecInitSynBody returns the CodecInitSynBody that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecInitSynBody, or as its zero value, and is read through its methods.
func MakeCodecInitSynBody(version uint8, s optional.Of[CodecInitSynBodyS]) CodecInitSynBody {
	return CodecInitSynBody{version: version, s: s}
}

// Version returns the element the value presents as Version.
func (s *CodecInitSynBody) Version() uint8 {
	return s.version
}

// S returns the element the value presents as S.
func (s *CodecInitSynBody) S() optional.Of[CodecInitSynBodyS] {
	return s.s
}

// EncodeSource writes any source of CodecInitSynBody into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecInitSynBodySource, w codec.SceSink) error {
	_rS := src.S()
	var _mSnRes optional.Of[uint8]
	var _mBatchSize optional.Of[uint16]
	if _h, ok := _rS.Get(); ok {
		_g := _h
		_mSnRes = optional.Some(_g.SnRes())
		_mBatchSize = optional.Some(_g.BatchSize())
	}
	if err := w.WriteBytes([]byte{byte(src.Version())}); err != nil {
		return err
	}
	if _mSnRes.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mSnRes.Proven())}); err != nil {
			return err
		}
	}
	if _mBatchSize.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mBatchSize.Proven() >> 8 & 0xFF), byte(_mBatchSize.Proven() & 0xFF)}); err != nil {
			return err
		}
	}
	return nil
}
// CodecInitSynBodyInputS returns the flag input `S` a source of CodecInitSynBody says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecInitSynBodyInputS(src CodecInitSynBodySource) byte {
	_rS := src.S()
	var _iS uint64
	if _rS.IsPresent() {
		_iS = 1
	}
	return byte(_iS)
}


// DecodeCodecInitSynBody decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecInitSynBody(cursor *codec.SceCursor, S byte) (*CodecInitSynBody, error) {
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
	var Version uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Version = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	var SnRes optional.Of[uint8]
	if (S & 0x01) != 0 {
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		_v := raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
		SnRes = optional.Some(_v)
	}
	var BatchSize optional.Of[uint16]
	if (S & 0x01) != 0 {
		raw, err := cursor.PeekSlice(2)
		if err != nil {
			return nil, err
		}
		_v := uint16(raw[0])<<8 | uint16(raw[1])
		if err := cursor.Advance(2); err != nil {
			return nil, err
		}
		BatchSize = optional.Some(_v)
	}
	var _gS optional.Of[CodecInitSynBodyS]
	if (S & 0x1) != 0 {
		_gS = optional.Some[CodecInitSynBodyS](MakeCodecInitSynBodyS(SnRes.Proven(), BatchSize.Proven()))
	}
	return &CodecInitSynBody{
		version: Version,
		s: _gS,
	}, nil
}

// Encode writes the CodecInitSynBody into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecInitSynBody) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecInitSynBody) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 4)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
