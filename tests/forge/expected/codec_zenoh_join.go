// SCE-MAP: codec_zenoh_join:41 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_join

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// CodecZenohJoinZidBound is the bound of the zid element of CodecZenohJoin: 1 to 16 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohJoinZidBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohJoinZidBound) Least() int { return 1 }

// Most is the most bytes the element holds.
func (CodecZenohJoinZidBound) Most() int { return 16 }

// CodecZenohJoinS is the S group of CodecZenohJoin where `S` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecZenohJoinS struct {
	snRes uint8
	batchSize uint16
}

// MakeCodecZenohJoinS returns the arm that holds each member it is handed.
func MakeCodecZenohJoinS(snRes uint8, batchSize uint16) CodecZenohJoinS {
	return CodecZenohJoinS{snRes: snRes, batchSize: batchSize}
}

// SnRes returns the member the arm presents as SnRes.
func (a CodecZenohJoinS) SnRes() uint8 {
	return a.snRes
}

// BatchSize returns the member the arm presents as BatchSize.
func (a CodecZenohJoinS) BatchSize() uint16 {
	return a.batchSize
}

// CodecZenohJoinSource is what the encode of CodecZenohJoin reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohJoin is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohJoinSource interface {
	Version() uint8
	Cbyte() uint8
	Zid() codec.Bytes[CodecZenohJoinZidBound]
	S() optional.Of[CodecZenohJoinS]
	Lease() uint64
	NextSnReliable() uint64
	NextSnBestEffort() uint64
}

// CodecZenohJoin represents the codec frame layout.
type CodecZenohJoin struct {
	version uint8
	cbyte uint8
	zid codec.Bytes[CodecZenohJoinZidBound]
	lease uint64
	nextSnReliable uint64
	nextSnBestEffort uint64
	s optional.Of[CodecZenohJoinS]
}

// MakeCodecZenohJoin returns the CodecZenohJoin that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohJoin, or as its zero value, and is read through its methods.
func MakeCodecZenohJoin(version uint8, cbyte uint8, zid codec.Bytes[CodecZenohJoinZidBound], s optional.Of[CodecZenohJoinS], lease uint64, nextSnReliable uint64, nextSnBestEffort uint64) CodecZenohJoin {
	return CodecZenohJoin{version: version, cbyte: cbyte, zid: zid, s: s, lease: lease, nextSnReliable: nextSnReliable, nextSnBestEffort: nextSnBestEffort}
}

// Version returns the element the value presents as Version.
func (s *CodecZenohJoin) Version() uint8 {
	return s.version
}

// Cbyte returns the element the value presents as Cbyte.
func (s *CodecZenohJoin) Cbyte() uint8 {
	return s.cbyte
}

// Zid returns the element the value presents as Zid.
func (s *CodecZenohJoin) Zid() codec.Bytes[CodecZenohJoinZidBound] {
	return s.zid
}

// S returns the element the value presents as S.
func (s *CodecZenohJoin) S() optional.Of[CodecZenohJoinS] {
	return s.s
}

// Lease returns the element the value presents as Lease.
func (s *CodecZenohJoin) Lease() uint64 {
	return s.lease
}

// NextSnReliable returns the element the value presents as NextSnReliable.
func (s *CodecZenohJoin) NextSnReliable() uint64 {
	return s.nextSnReliable
}

// NextSnBestEffort returns the element the value presents as NextSnBestEffort.
func (s *CodecZenohJoin) NextSnBestEffort() uint64 {
	return s.nextSnBestEffort
}

// EncodeSource writes any source of CodecZenohJoin into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohJoinSource, w codec.SceSink) error {
	_rS := src.S()
	var _mSnRes optional.Of[uint8]
	var _mBatchSize optional.Of[uint16]
	if _h, ok := _rS.Get(); ok {
		_g := _h
		_mSnRes = optional.Some(_g.SnRes())
		_mBatchSize = optional.Some(_g.BatchSize())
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
	if err := codec.WriteVLEU64(w, uint64(src.Lease())); err != nil {
		return err
	}
	if err := codec.WriteVLEU64(w, uint64(src.NextSnReliable())); err != nil {
		return err
	}
	if err := codec.WriteVLEU64(w, uint64(src.NextSnBestEffort())); err != nil {
		return err
	}
	return nil
}
// CodecZenohJoinInputS returns the flag input `S` a source of CodecZenohJoin says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecZenohJoinInputS(src CodecZenohJoinSource) byte {
	_rS := src.S()
	var _iS uint64
	if _rS.IsPresent() {
		_iS = 1
	}
	return byte(_iS)
}


// DecodeCodecZenohJoin decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohJoin(cursor *codec.SceCursor, S byte) (*CodecZenohJoin, error) {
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
	Lease, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	NextSnReliable, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	NextSnBestEffort, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	_bZid, err := codec.MakeBytes[CodecZenohJoinZidBound](Zid)
	if err != nil {
		return nil, err
	}
	var _gS optional.Of[CodecZenohJoinS]
	if (S & 0x1) != 0 {
		_gS = optional.Some[CodecZenohJoinS](MakeCodecZenohJoinS(SnRes.Proven(), BatchSize.Proven()))
	}
	return &CodecZenohJoin{
		version: Version,
		cbyte: Cbyte,
		zid: _bZid,
		lease: Lease,
		nextSnReliable: NextSnReliable,
		nextSnBestEffort: NextSnBestEffort,
		s: _gS,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecZenohJoin) Whatami() uint8 {
	return uint8((s.cbyte >> 0) & 0x03)
}

func (s *CodecZenohJoin) SetWhatami(v uint8) {
	const _shiftedMask uint8 = 0x03 << 0
	_val := (uint8(v) & 0x03) << 0
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

func (s *CodecZenohJoin) ZidLenM1() uint8 {
	return uint8((s.cbyte >> 4) & 0x0F)
}

func (s *CodecZenohJoin) SetZidLenM1(v uint8) {
	const _shiftedMask uint8 = 0x0F << 4
	_val := (uint8(v) & 0x0F) << 4
	s.cbyte = (s.cbyte &^ _shiftedMask) | _val
}

// Encode writes the CodecZenohJoin into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohJoin) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohJoin) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 49)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
