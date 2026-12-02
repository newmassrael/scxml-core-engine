// SCE-MAP: codec_zenoh_open_body:42 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_open_body

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecZenohOpenBodyCookieBound is the bound of the cookie element of CodecZenohOpenBody: 0 or more bytes, the protocol stating no most
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohOpenBodyCookieBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohOpenBodyCookieBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecZenohOpenBodyCookieBound) Most() int { return codec.Unbounded }

// CodecZenohOpenBodySource is what the encode of CodecZenohOpenBody reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohOpenBody is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohOpenBodySource interface {
	Lease() uint64
	InitialSn() uint64
	Cookie() optional.Of[codec.Bytes[CodecZenohOpenBodyCookieBound]]
}

// CodecZenohOpenBody represents the codec frame layout.
type CodecZenohOpenBody struct {
	lease uint64
	initialSn uint64
	cookie optional.Of[codec.Bytes[CodecZenohOpenBodyCookieBound]]
}

// MakeCodecZenohOpenBody returns the CodecZenohOpenBody that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohOpenBody, or as its zero value, and is read through its methods.
func MakeCodecZenohOpenBody(lease uint64, initialSn uint64, cookie optional.Of[codec.Bytes[CodecZenohOpenBodyCookieBound]]) CodecZenohOpenBody {
	return CodecZenohOpenBody{lease: lease, initialSn: initialSn, cookie: cookie}
}

// Lease returns the element the value presents as Lease.
func (s *CodecZenohOpenBody) Lease() uint64 {
	return s.lease
}

// InitialSn returns the element the value presents as InitialSn.
func (s *CodecZenohOpenBody) InitialSn() uint64 {
	return s.initialSn
}

// Cookie returns the element the value presents as Cookie.
func (s *CodecZenohOpenBody) Cookie() optional.Of[codec.Bytes[CodecZenohOpenBodyCookieBound]] {
	return s.cookie
}

// WireCookieLen returns the cookie_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohOpenBody) WireCookieLen() optional.Of[uint64] {
	if _v, ok := s.Cookie().Get(); ok {
		return optional.Some(uint64(_v.Len()))
	}
	return optional.None[uint64]()
}

// EncodeSource writes any source of CodecZenohOpenBody into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives cookie_len from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohOpenBodySource, w codec.SceSink) error {
	A := CodecZenohOpenBodyInputA(src)
	var _dCookieLen uint64
	if src.Cookie().IsPresent() {
		_dCookieLen = uint64(src.Cookie().Proven().Len())
	}
	if err := codec.WriteVLEU64(w, uint64(src.Lease())); err != nil {
		return err
	}
	if err := codec.WriteVLEU64(w, uint64(src.InitialSn())); err != nil {
		return err
	}
	if A == 0 {
		if err := codec.WriteVLEU64(w, uint64(_dCookieLen)); err != nil {
			return err
		}
	}
	if src.Cookie().IsPresent() {
		if err := w.WriteBytes(src.Cookie().Proven().Bytes()); err != nil {
			return err
		}
	}
	return nil
}
// CodecZenohOpenBodyInputA returns the flag input `A` a source of CodecZenohOpenBody says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 0 where the source presents `cookie`, 1 where it does not.
func CodecZenohOpenBodyInputA(src CodecZenohOpenBodySource) byte {
	if src.Cookie().IsPresent() {
		return 0
	}
	return 1
}


// DecodeCodecZenohOpenBody decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohOpenBody(cursor *codec.SceCursor, A byte) (*CodecZenohOpenBody, error) {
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
	Lease, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	InitialSn, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	var CookieLen optional.Of[uint64]
	if (A & 0x01) == 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		CookieLen = optional.Some(_v)
	}
	var Cookie optional.Of[[]byte]
	if (A & 0x01) == 0 {
		_len := CookieLen.Proven()
		if uint64(_len) > uint64(^uint(0)>>1)-0 {
			return nil, codec.ErrNeedMoreBytes
		}
		_n := int(_len)
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		Cookie = optional.Some(append([]byte(nil), raw...))
		if err := cursor.Advance(_n); err != nil {
			return nil, err
		}
	}
	_bCookie, err := codec.MakeOptionalBytes[CodecZenohOpenBodyCookieBound](Cookie)
	if err != nil {
		return nil, err
	}
	return &CodecZenohOpenBody{
		lease: Lease,
		initialSn: InitialSn,
		cookie: _bCookie,
	}, nil
}

// Encode writes the CodecZenohOpenBody into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohOpenBody) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohOpenBody) EncodeToBytes() []byte {
	_dst := make([]byte, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
