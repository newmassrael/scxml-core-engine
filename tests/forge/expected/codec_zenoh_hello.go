// SCE-MAP: codec_zenoh_hello:41 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_hello

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_zenoh_locator"
)

// CodecZenohHelloZidBound is the bound of the zid element of CodecZenohHello: 1 to 16 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohHelloZidBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohHelloZidBound) Least() int { return 1 }

// Most is the most bytes the element holds.
func (CodecZenohHelloZidBound) Most() int { return 16 }

// CodecZenohHelloLocatorsBound is the bound of the locators element of CodecZenohHello: 0 or more entries, the protocol stating no most
// (docs/adr/0065 §6 R2). A List of it is made only within it.
type CodecZenohHelloLocatorsBound struct{}

// Least is the fewest entries the element holds.
func (CodecZenohHelloLocatorsBound) Least() int { return 0 }

// Most is the most entries the element holds.
func (CodecZenohHelloLocatorsBound) Most() int { return codec.Unbounded }

// CodecZenohHelloSource is what the encode of CodecZenohHello reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohHello is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohHelloSource interface {
	Version() uint8
	Cbyte() uint8
	Zid() codec.Bytes[CodecZenohHelloZidBound]
	Locators() optional.Of[codec.List[CodecZenohHelloLocatorsBound, codec_zenoh_locator.CodecZenohLocatorSource]]
}

// CodecZenohHello represents the codec frame layout.
type CodecZenohHello struct {
	version uint8
	cbyte uint8
	zid codec.Bytes[CodecZenohHelloZidBound]
	locators optional.Of[codec.List[CodecZenohHelloLocatorsBound, codec_zenoh_locator.CodecZenohLocatorSource]]
}

// MakeCodecZenohHello returns the CodecZenohHello that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohHello, or as its zero value, and is read through its methods.
func MakeCodecZenohHello(version uint8, cbyte uint8, zid codec.Bytes[CodecZenohHelloZidBound], locators optional.Of[codec.List[CodecZenohHelloLocatorsBound, codec_zenoh_locator.CodecZenohLocatorSource]]) CodecZenohHello {
	return CodecZenohHello{version: version, cbyte: cbyte, zid: zid, locators: locators}
}

// Version returns the element the value presents as Version.
func (s *CodecZenohHello) Version() uint8 {
	return s.version
}

// Cbyte returns the element the value presents as Cbyte.
func (s *CodecZenohHello) Cbyte() uint8 {
	return s.cbyte
}

// Zid returns the element the value presents as Zid.
func (s *CodecZenohHello) Zid() codec.Bytes[CodecZenohHelloZidBound] {
	return s.zid
}

// Locators returns the element the value presents as Locators.
func (s *CodecZenohHello) Locators() optional.Of[codec.List[CodecZenohHelloLocatorsBound, codec_zenoh_locator.CodecZenohLocatorSource]] {
	return s.locators
}

// WireNumLocators returns the num_locators the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohHello) WireNumLocators() optional.Of[uint64] {
	if _v, ok := s.Locators().Get(); ok {
		return optional.Some(uint64(_v.Len()))
	}
	return optional.None[uint64]()
}

// EncodeSource writes any source of CodecZenohHello into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives num_locators from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohHelloSource, w codec.SceSink) error {
	L := CodecZenohHelloInputL(src)
	var _dNumLocators uint64
	if src.Locators().IsPresent() {
		_dNumLocators = uint64(src.Locators().Proven().Len())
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
	if L != 0 {
		if err := codec.WriteVLEU64(w, uint64(_dNumLocators)); err != nil {
			return err
		}
	}
	if src.Locators().IsPresent() {
		for _e := range src.Locators().Proven().All() {
			if err := codec_zenoh_locator.EncodeSource(_e, w); err != nil {
				return err
			}
		}
	}
	return nil
}
// CodecZenohHelloInputL returns the flag input `L` a source of CodecZenohHello says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the source presents `locators`, 0 where it does not.
func CodecZenohHelloInputL(src CodecZenohHelloSource) byte {
	if src.Locators().IsPresent() {
		return 1
	}
	return 0
}


// DecodeCodecZenohHello decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohHello(cursor *codec.SceCursor, L byte) (*CodecZenohHello, error) {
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
	var NumLocators optional.Of[uint64]
	if (L & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		NumLocators = optional.Some(_v)
	}
	var Locators optional.Of[[]codec_zenoh_locator.CodecZenohLocator]
	if (L & 0x01) != 0 {
		_n := NumLocators.Proven()
		_list := make([]codec_zenoh_locator.CodecZenohLocator, 0, cursor.EntriesBacked(uint64(_n)))
		for _i := 0; _i < int(_n); _i++ {
			_elem, err := codec_zenoh_locator.DecodeCodecZenohLocator(cursor)
			if err != nil {
				return nil, err
			}
			_list = append(_list, *_elem)
		}
		Locators = optional.Some(_list)
	}
	_bZid, err := codec.MakeBytes[CodecZenohHelloZidBound](Zid)
	if err != nil {
		return nil, err
	}
	_lLocators, err := codec.MakeOptionalList[CodecZenohHelloLocatorsBound](codec.OptionalSourcesOf(Locators, func(e *codec_zenoh_locator.CodecZenohLocator) codec_zenoh_locator.CodecZenohLocatorSource { return e }))
	if err != nil {
		return nil, err
	}
	return &CodecZenohHello{
		version: Version,
		cbyte: Cbyte,
		zid: _bZid,
		locators: _lLocators,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecZenohHello) Whatami() uint8 {
	return uint8((s.cbyte >> 0) & 0x03)
}

func (s *CodecZenohHello) SetWhatami(v uint8) {
	const _shiftedMask uint8 = 0x03 << 0
	_val := (uint8(v) & 0x03) << 0
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

func (s *CodecZenohHello) ZidLenM1() uint8 {
	return uint8((s.cbyte >> 4) & 0x0F)
}

func (s *CodecZenohHello) SetZidLenM1(v uint8) {
	const _shiftedMask uint8 = 0x0F << 4
	_val := (uint8(v) & 0x0F) << 4
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

// Encode writes the CodecZenohHello into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohHello) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohHello) EncodeToBytes() []byte {
	_dst := make([]byte, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
