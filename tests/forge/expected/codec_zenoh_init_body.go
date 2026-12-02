// SCE-MAP: codec_zenoh_init_body:43 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_init_body

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecZenohInitBodyZidBound is the bound of the zid element of CodecZenohInitBody: 1 to 16 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohInitBodyZidBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohInitBodyZidBound) Least() int { return 1 }

// Most is the most bytes the element holds.
func (CodecZenohInitBodyZidBound) Most() int { return 16 }

// CodecZenohInitBodyS is the S group of CodecZenohInitBody where `S` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecZenohInitBodyS struct {
	snRes uint8
	batchSize uint16
}

// MakeCodecZenohInitBodyS returns the arm that holds each member it is handed.
func MakeCodecZenohInitBodyS(snRes uint8, batchSize uint16) CodecZenohInitBodyS {
	return CodecZenohInitBodyS{snRes: snRes, batchSize: batchSize}
}

// SnRes returns the member the arm presents as SnRes.
func (a CodecZenohInitBodyS) SnRes() uint8 {
	return a.snRes
}

// BatchSize returns the member the arm presents as BatchSize.
func (a CodecZenohInitBodyS) BatchSize() uint16 {
	return a.batchSize
}

// CodecZenohInitBodyCookieBound is the bound of the cookie element of CodecZenohInitBody: 0 to 65535 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohInitBodyCookieBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohInitBodyCookieBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecZenohInitBodyCookieBound) Most() int { return 65535 }

// CodecZenohInitBodySource is what the encode of CodecZenohInitBody reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohInitBody is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohInitBodySource interface {
	Version() uint8
	Cbyte() uint8
	Zid() codec.Bytes[CodecZenohInitBodyZidBound]
	S() optional.Of[CodecZenohInitBodyS]
	Cookie() optional.Of[codec.Bytes[CodecZenohInitBodyCookieBound]]
}

// CodecZenohInitBody represents the codec frame layout.
type CodecZenohInitBody struct {
	version uint8
	cbyte uint8
	zid codec.Bytes[CodecZenohInitBodyZidBound]
	cookie optional.Of[codec.Bytes[CodecZenohInitBodyCookieBound]]
	s optional.Of[CodecZenohInitBodyS]
}

// MakeCodecZenohInitBody returns the CodecZenohInitBody that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohInitBody, or as its zero value, and is read through its methods.
func MakeCodecZenohInitBody(version uint8, cbyte uint8, zid codec.Bytes[CodecZenohInitBodyZidBound], s optional.Of[CodecZenohInitBodyS], cookie optional.Of[codec.Bytes[CodecZenohInitBodyCookieBound]]) CodecZenohInitBody {
	return CodecZenohInitBody{version: version, cbyte: cbyte, zid: zid, s: s, cookie: cookie}
}

// Version returns the element the value presents as Version.
func (s *CodecZenohInitBody) Version() uint8 {
	return s.version
}

// Cbyte returns the element the value presents as Cbyte.
func (s *CodecZenohInitBody) Cbyte() uint8 {
	return s.cbyte
}

// Zid returns the element the value presents as Zid.
func (s *CodecZenohInitBody) Zid() codec.Bytes[CodecZenohInitBodyZidBound] {
	return s.zid
}

// S returns the element the value presents as S.
func (s *CodecZenohInitBody) S() optional.Of[CodecZenohInitBodyS] {
	return s.s
}

// Cookie returns the element the value presents as Cookie.
func (s *CodecZenohInitBody) Cookie() optional.Of[codec.Bytes[CodecZenohInitBodyCookieBound]] {
	return s.cookie
}

// WireCookieLen returns the cookie_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohInitBody) WireCookieLen() optional.Of[uint64] {
	if _v, ok := s.Cookie().Get(); ok {
		return optional.Some(uint64(_v.Len()))
	}
	return optional.None[uint64]()
}

// EncodeSource writes any source of CodecZenohInitBody into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives cookie_len from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohInitBodySource, w codec.SceSink) error {
	_rS := src.S()
	var _mSnRes optional.Of[uint8]
	var _mBatchSize optional.Of[uint16]
	if _h, ok := _rS.Get(); ok {
		_g := _h
		_mSnRes = optional.Some(_g.SnRes())
		_mBatchSize = optional.Some(_g.BatchSize())
	}
	A := CodecZenohInitBodyInputA(src)
	var _dCookieLen uint64
	if src.Cookie().IsPresent() {
		_dCookieLen = uint64(src.Cookie().Proven().Len())
	}
	_cCbyte := src.Cbyte()
	_cCbyte = (_cCbyte &^ 0xF0) | (uint8(src.Zid().Len() - 1) << 4)
	if err := w.WriteBytes([]byte{byte(src.Version())}); err != nil {
		return err
	}
	if err := w.WriteBytes([]byte{byte(_cCbyte)}); err != nil {
		return err
	}
	if err := w.WriteBytes(src.Zid().Bytes()); err != nil {
		return err
	}
	if _mSnRes.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mSnRes.Proven())}); err != nil {
			return err
		}
	}
	if _mBatchSize.IsPresent() {
		if err := w.WriteBytes([]byte{byte(_mBatchSize.Proven() & 0xFF), byte(_mBatchSize.Proven() >> 8 & 0xFF)}); err != nil {
			return err
		}
	}
	if A != 0 {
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
// CodecZenohInitBodyInputS returns the flag input `S` a source of CodecZenohInitBody says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecZenohInitBodyInputS(src CodecZenohInitBodySource) byte {
	_rS := src.S()
	var _iS uint64
	if _rS.IsPresent() {
		_iS = 1
	}
	return byte(_iS)
}

// CodecZenohInitBodyInputA returns the flag input `A` a source of CodecZenohInitBody says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `cookie`, 0 where it does not.
func CodecZenohInitBodyInputA(src CodecZenohInitBodySource) byte {
	if src.Cookie().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecZenohInitBody decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohInitBody(cursor *codec.SceCursor, S byte, A byte) (*CodecZenohInitBody, error) {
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
	var Cbyte uint8
	{
		raw, err := cursor.PeekSlice(1)
		if err != nil {
			return nil, err
		}
		Cbyte = raw[0]
		if err := cursor.Advance(1); err != nil {
			return nil, err
		}
	}
	var Zid []byte
	{
		_len := int((Cbyte >> 4) & 0xF)
		_n := _len + 1
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		Zid = append([]byte(nil), raw...)
		if err := cursor.Advance(_n); err != nil {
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
		_v := uint16(raw[0]) | uint16(raw[1])<<8
		if err := cursor.Advance(2); err != nil {
			return nil, err
		}
		BatchSize = optional.Some(_v)
	}
	var CookieLen optional.Of[uint64]
	if (A & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		CookieLen = optional.Some(_v)
	}
	var Cookie optional.Of[[]byte]
	if (A & 0x01) != 0 {
		_len := CookieLen.Proven()
		if _len > 65535 {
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
	_bZid, err := codec.MakeBytes[CodecZenohInitBodyZidBound](Zid)
	if err != nil {
		return nil, err
	}
	var _gS optional.Of[CodecZenohInitBodyS]
	if (S & 0x1) != 0 {
		_gS = optional.Some[CodecZenohInitBodyS](MakeCodecZenohInitBodyS(SnRes.Proven(), BatchSize.Proven()))
	}
	_bCookie, err := codec.MakeOptionalBytes[CodecZenohInitBodyCookieBound](Cookie)
	if err != nil {
		return nil, err
	}
	return &CodecZenohInitBody{
		version: Version,
		cbyte: Cbyte,
		zid: _bZid,
		cookie: _bCookie,
		s: _gS,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecZenohInitBody) Whatami() uint8 {
	return uint8((s.cbyte >> 0) & 0x03)
}

func (s *CodecZenohInitBody) SetWhatami(v uint8) {
	const _shiftedMask uint8 = 0x03 << 0
	_val := (uint8(v) & 0x03) << 0
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

func (s *CodecZenohInitBody) ZidLenM1() uint8 {
	return uint8((s.cbyte >> 4) & 0x0F)
}

func (s *CodecZenohInitBody) SetZidLenM1(v uint8) {
	const _shiftedMask uint8 = 0x0F << 4
	_val := (uint8(v) & 0x0F) << 4
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

// Encode writes the CodecZenohInitBody into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohInitBody) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohInitBody) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 65566)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
