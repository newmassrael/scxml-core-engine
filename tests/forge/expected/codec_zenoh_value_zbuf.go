// SCE-MAP: codec_zenoh_value_zbuf:27 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_value_zbuf

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_zenoh_value_slice"
)

// CodecZenohValueZbufSlicesBound is the bound of the slices element of CodecZenohValueZbuf: 0 or more entries, the protocol stating no most
// (docs/adr/0065 §6 R2). A List of it is made only within it.
type CodecZenohValueZbufSlicesBound struct{}

// Least is the fewest entries the element holds.
func (CodecZenohValueZbufSlicesBound) Least() int { return 0 }

// Most is the most entries the element holds.
func (CodecZenohValueZbufSlicesBound) Most() int { return codec.Unbounded }

// CodecZenohValueZbufValueBound is the bound of the value element of CodecZenohValueZbuf: 0 to 4294967295 bytes
// (docs/adr/0077 §3). A Bytes of it is made only within it.
type CodecZenohValueZbufValueBound struct{}

// Least is the fewest bytes the element holds.
func (CodecZenohValueZbufValueBound) Least() int { return 0 }

// Most is the most bytes the element holds.
func (CodecZenohValueZbufValueBound) Most() int { return 4294967295 }

// CodecZenohValueZbufAfterShmAfterShm is the AfterShm group of CodecZenohValueZbuf where `after_shm` holds (docs/adr/0065 §6 R4): the
// members present then.
type CodecZenohValueZbufAfterShmAfterShm struct {
	encoding uint64
	slices codec.List[CodecZenohValueZbufSlicesBound, codec_zenoh_value_slice.CodecZenohValueSliceSource]
	valueLen uint64
}

// MakeCodecZenohValueZbufAfterShmAfterShm returns the arm that holds each member it is handed.
func MakeCodecZenohValueZbufAfterShmAfterShm(encoding uint64, slices codec.List[CodecZenohValueZbufSlicesBound, codec_zenoh_value_slice.CodecZenohValueSliceSource], valueLen uint64) CodecZenohValueZbufAfterShmAfterShm {
	return CodecZenohValueZbufAfterShmAfterShm{encoding: encoding, slices: slices, valueLen: valueLen}
}

// Encoding returns the member the arm presents as Encoding.
func (a CodecZenohValueZbufAfterShmAfterShm) Encoding() uint64 {
	return a.encoding
}

// Slices returns the member the arm presents as Slices.
func (a CodecZenohValueZbufAfterShmAfterShm) Slices() codec.List[CodecZenohValueZbufSlicesBound, codec_zenoh_value_slice.CodecZenohValueSliceSource] {
	return a.slices
}

// ValueLen returns the member the arm presents as ValueLen.
func (a CodecZenohValueZbufAfterShmAfterShm) ValueLen() uint64 {
	return a.valueLen
}

func (CodecZenohValueZbufAfterShmAfterShm) isCodecZenohValueZbufAfterShm() {}

// CodecZenohValueZbufAfterShmNotAfterShm is the AfterShm group of CodecZenohValueZbuf where `after_shm` does not hold (docs/adr/0065 §6 R4): the
// members present then.
type CodecZenohValueZbufAfterShmNotAfterShm struct {
	value codec.Bytes[CodecZenohValueZbufValueBound]
}

// MakeCodecZenohValueZbufAfterShmNotAfterShm returns the arm that holds each member it is handed.
func MakeCodecZenohValueZbufAfterShmNotAfterShm(value codec.Bytes[CodecZenohValueZbufValueBound]) CodecZenohValueZbufAfterShmNotAfterShm {
	return CodecZenohValueZbufAfterShmNotAfterShm{value: value}
}

// Value returns the member the arm presents as Value.
func (a CodecZenohValueZbufAfterShmNotAfterShm) Value() codec.Bytes[CodecZenohValueZbufValueBound] {
	return a.value
}

func (CodecZenohValueZbufAfterShmNotAfterShm) isCodecZenohValueZbufAfterShm() {}

// CodecZenohValueZbufAfterShm is the AfterShm group of CodecZenohValueZbuf: the arm the value holds, each the
// members present while the gates hold its values (docs/adr/0065 §6 R4),
// one of CodecZenohValueZbufAfterShmAfterShm, CodecZenohValueZbufAfterShmNotAfterShm, which only this package declares.
type CodecZenohValueZbufAfterShm interface {
	isCodecZenohValueZbufAfterShm()
}

// CodecZenohValueZbufSource is what the encode of CodecZenohValueZbuf reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohValueZbuf is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohValueZbufSource interface {
	AfterShm() CodecZenohValueZbufAfterShm
}

// CodecZenohValueZbuf represents the codec frame layout.
type CodecZenohValueZbuf struct {
	afterShm CodecZenohValueZbufAfterShm
}

// MakeCodecZenohValueZbuf returns the CodecZenohValueZbuf that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohValueZbuf, or as its zero value, and is read through its methods.
func MakeCodecZenohValueZbuf(afterShm CodecZenohValueZbufAfterShm) CodecZenohValueZbuf {
	return CodecZenohValueZbuf{afterShm: afterShm}
}

// AfterShm returns the element the value presents as AfterShm.
func (s *CodecZenohValueZbuf) AfterShm() CodecZenohValueZbufAfterShm {
	if s.afterShm == nil {
		return CodecZenohValueZbufAfterShmAfterShm{}
	}
	return s.afterShm
}

// WireValueLen returns the value_len the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohValueZbuf) WireValueLen() uint64 {
	_rAfterShm := s.AfterShm()
	var _mValueLen optional.Of[uint64]
	var _mValue optional.Of[codec.Bytes[CodecZenohValueZbufValueBound]]
	switch _g := _rAfterShm.(type) {
	case CodecZenohValueZbufAfterShmAfterShm:
		_mValueLen = optional.Some(_g.ValueLen())
	case CodecZenohValueZbufAfterShmNotAfterShm:
		_mValue = optional.Some(_g.Value())
	}
	if _v, ok := _mValue.Get(); ok {
		return uint64(_v.Len())
	}
	if _s, ok := _mValueLen.Get(); ok {
		return _s
	}
	return 0
}

// WireSliceCount returns the slice_count the frame of the value carries, which the
// encode derives from what it measures (docs/adr/0081 §3).
func (s *CodecZenohValueZbuf) WireSliceCount() optional.Of[uint64] {
	_rAfterShm := s.AfterShm()
	var _mSlices optional.Of[codec.List[CodecZenohValueZbufSlicesBound, codec_zenoh_value_slice.CodecZenohValueSliceSource]]
	switch _g := _rAfterShm.(type) {
	case CodecZenohValueZbufAfterShmAfterShm:
		_mSlices = optional.Some(_g.Slices())
	}
	if _v, ok := _mSlices.Get(); ok {
		return optional.Some(uint64(_v.Len()))
	}
	return optional.None[uint64]()
}

// EncodeSource writes any source of CodecZenohValueZbuf into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It derives slice_count, value_len from
// what each measures, and never reads it off the source. It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohValueZbufSource, w codec.SceSink) error {
	_rAfterShm := src.AfterShm()
	var _mEncoding optional.Of[uint64]
	var _mSlices optional.Of[codec.List[CodecZenohValueZbufSlicesBound, codec_zenoh_value_slice.CodecZenohValueSliceSource]]
	var _mValueLen optional.Of[uint64]
	var _mValue optional.Of[codec.Bytes[CodecZenohValueZbufValueBound]]
	switch _g := _rAfterShm.(type) {
	case CodecZenohValueZbufAfterShmAfterShm:
		_mEncoding = optional.Some(_g.Encoding())
		_mSlices = optional.Some(_g.Slices())
		_mValueLen = optional.Some(_g.ValueLen())
	case CodecZenohValueZbufAfterShmNotAfterShm:
		_mValue = optional.Some(_g.Value())
	}
	var _iAfterShm uint64
	switch _rAfterShm.(type) {
	case CodecZenohValueZbufAfterShmAfterShm:
		_iAfterShm = 1
	}
	afterShm := byte(_iAfterShm)
	var _dValueLen uint64
	if _mValue.IsPresent() {
		_dValueLen = uint64(_mValue.Proven().Len())
	} else if _s, ok := _mValueLen.Get(); ok {
		_dValueLen = _s
	}
	var _dSliceCount uint64
	if _mSlices.IsPresent() {
		_dSliceCount = uint64(_mSlices.Proven().Len())
	}
	if err := codec.WriteVLEU64(w, uint64(_dValueLen)); err != nil {
		return err
	}
	if _mValue.IsPresent() {
		if err := w.WriteBytes(_mValue.Proven().Bytes()); err != nil {
			return err
		}
	}
	if _mEncoding.IsPresent() {
		if err := codec.WriteVLEU64(w, uint64(_mEncoding.Proven())); err != nil {
			return err
		}
	}
	if afterShm != 0 {
		if err := codec.WriteVLEU64(w, uint64(_dSliceCount)); err != nil {
			return err
		}
	}
	if _mSlices.IsPresent() {
		for _e := range _mSlices.Proven().All() {
			if err := codec_zenoh_value_slice.EncodeSource(_e, w); err != nil {
				return err
			}
		}
	}
	return nil
}
// CodecZenohValueZbufInputAfterShm returns the flag input `after_shm` a source of CodecZenohValueZbuf says,
// which its encode is not handed (docs/adr/0065 §6 R4a): 1 where the arm of the group it decides the source presents sets it.
func CodecZenohValueZbufInputAfterShm(src CodecZenohValueZbufSource) byte {
	_rAfterShm := src.AfterShm()
	var _iAfterShm uint64
	switch _rAfterShm.(type) {
	case CodecZenohValueZbufAfterShmAfterShm:
		_iAfterShm = 1
	}
	return byte(_iAfterShm)
}


// DecodeCodecZenohValueZbuf decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohValueZbuf(cursor *codec.SceCursor, afterShm byte) (*CodecZenohValueZbuf, error) {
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
	ValueLen, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
	var Value optional.Of[[]byte]
	if (afterShm & 0x01) == 0 {
		_len := ValueLen
		if _len > 4294967295 {
			return nil, codec.ErrLengthOutOfRange
		}
		if uint64(_len) > uint64(^uint(0)>>1)-0 {
			return nil, codec.ErrNeedMoreBytes
		}
		_n := int(_len)
		raw, err := cursor.PeekSlice(_n)
		if err != nil {
			return nil, err
		}
		Value = optional.Some(append([]byte(nil), raw...))
		if err := cursor.Advance(_n); err != nil {
			return nil, err
		}
	}
	var Encoding optional.Of[uint64]
	if (afterShm & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		Encoding = optional.Some(_v)
	}
	var SliceCount optional.Of[uint64]
	if (afterShm & 0x01) != 0 {
		_v, err := cursor.ReadVLEU64()
	if err != nil { return nil, err }
		SliceCount = optional.Some(_v)
	}
	var Slices optional.Of[[]codec_zenoh_value_slice.CodecZenohValueSlice]
	if (afterShm & 0x01) != 0 {
		_n := SliceCount.Proven()
		_list := make([]codec_zenoh_value_slice.CodecZenohValueSlice, 0, cursor.EntriesBacked(uint64(_n)))
		for _i := 0; _i < int(_n); _i++ {
			_elem, err := codec_zenoh_value_slice.DecodeCodecZenohValueSlice(cursor)
			if err != nil {
				return nil, err
			}
			_list = append(_list, *_elem)
		}
		Slices = optional.Some(_list)
	}
	_lSlices, err := codec.MakeOptionalList[CodecZenohValueZbufSlicesBound](codec.OptionalSourcesOf(Slices, func(e *codec_zenoh_value_slice.CodecZenohValueSlice) codec_zenoh_value_slice.CodecZenohValueSliceSource { return e }))
	if err != nil {
		return nil, err
	}
	_bValue, err := codec.MakeOptionalBytes[CodecZenohValueZbufValueBound](Value)
	if err != nil {
		return nil, err
	}
	var _gAfterShm CodecZenohValueZbufAfterShm
	if (afterShm & 0x1) != 0 {
		_gAfterShm = MakeCodecZenohValueZbufAfterShmAfterShm(Encoding.Proven(), _lSlices.Proven(), ValueLen)
	} else {
		_gAfterShm = MakeCodecZenohValueZbufAfterShmNotAfterShm(_bValue.Proven())
	}
	return &CodecZenohValueZbuf{
		afterShm: _gAfterShm,
	}, nil
}

// Encode writes the CodecZenohValueZbuf into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohValueZbuf) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohValueZbuf) EncodeToBytes() []byte {
	_dst := make([]byte, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
