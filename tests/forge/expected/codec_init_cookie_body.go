// SCE-MAP: codec_init_cookie_body:36 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_init_cookie_body

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecInitCookieBodyCookieBound is the bound of the cookie element of CodecInitCookieBody: 0 to 64 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecInitCookieBodyCookieBound struct{}

// Least is the fewest bytes the element holds.
func (CodecInitCookieBodyCookieBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecInitCookieBodyCookieBound) Most() int { return 64 }

// CodecInitCookieBodySource is what the encode of CodecInitCookieBody reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecInitCookieBody is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecInitCookieBodySource interface {
	Version() uint8
	Cookie() optional.Of[codec.Bytes[CodecInitCookieBodyCookieBound]]
}

// CodecInitCookieBody represents the codec frame layout.
type CodecInitCookieBody struct {
	version uint8
	cookie optional.Of[codec.Bytes[CodecInitCookieBodyCookieBound]]
}

// MakeCodecInitCookieBody returns the CodecInitCookieBody that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecInitCookieBody, or as its zero value, and is read through its methods.
func MakeCodecInitCookieBody(version uint8, cookie optional.Of[codec.Bytes[CodecInitCookieBodyCookieBound]]) CodecInitCookieBody {
	return CodecInitCookieBody{version: version, cookie: cookie}
}

// Version returns the element the value presents as Version.
func (s *CodecInitCookieBody) Version() uint8 {
	return s.version
}

// Cookie returns the element the value presents as Cookie.
func (s *CodecInitCookieBody) Cookie() optional.Of[codec.Bytes[CodecInitCookieBodyCookieBound]] {
	return s.cookie
}

// WireCookieSize returns the cookie_size the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecInitCookieBody) WireCookieSize() optional.Of[uint16] {
	if _v, ok := s.Cookie().Get(); ok {
		return optional.Some(uint16(_v.Len()))
	}
	return optional.None[uint16]()
}

// EncodeSource writes any source of CodecInitCookieBody into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives cookie_size from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecInitCookieBodySource, w codec.SceSink) error {
	A := CodecInitCookieBodyInputA(src)
	var _dCookieSize uint16
	if src.Cookie().IsPresent() {
		_dCookieSize = uint16(src.Cookie().Proven().Len())
	}
	if err := w.WriteBytes([]byte{byte(src.Version())}); err != nil {
		return err
	}
	if A != 0 {
		if err := codec.WriteVLEU16(w, uint16(_dCookieSize)); err != nil {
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
// CodecInitCookieBodyInputA returns the flag input `A` a source of CodecInitCookieBody says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `cookie`, 0 where it does not.
func CodecInitCookieBodyInputA(src CodecInitCookieBodySource) byte {
	if src.Cookie().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecInitCookieBody decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecInitCookieBody(cursor *codec.SceCursor, A byte) (*CodecInitCookieBody, error) {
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
	var CookieSize optional.Of[uint16]
	if (A & 0x01) != 0 {
		_v, err := cursor.ReadVLEU16()
	if err != nil { return nil, err }
		CookieSize = optional.Some(_v)
	}
	var Cookie optional.Of[[]byte]
	if (A & 0x01) != 0 {
		_len := CookieSize.Proven()
		if _len > 64 {
			return nil, codec.ErrLengthOutOfRange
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
	_bCookie, err := codec.MakeOptionalBytes[CodecInitCookieBodyCookieBound](Cookie)
	if err != nil {
		return nil, err
	}
	return &CodecInitCookieBody{
		version: Version,
		cookie: _bCookie,
	}, nil
}

// Encode writes the CodecInitCookieBody into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecInitCookieBody) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecInitCookieBody) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 68)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
