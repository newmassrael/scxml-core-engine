// SCE-MAP: codec_zenoh_value_entry:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_value_entry

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_zenoh_ext_unit"
	"example.com/sce-forge/codec_zenoh_ext_zint"
	"example.com/sce-forge/codec_zenoh_value_zbuf"
)

// CodecZenohValueEntryUnknownTag is the tag the catch-all arm of CodecZenohValueEntry's variant holds: one
// the bits the tag is read from hold and no arm names, held to that where a
// value of it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all
// a value holds is written and read back as the catch-all. Its zero value
// holds 0x3, the least such tag.
type CodecZenohValueEntryUnknownTag struct {
	tag uint8
	set bool
}

// MakeCodecZenohValueEntryUnknownTag returns tag as the tag of the catch-all, and false where an
// arm names it or the bits the tag is read from do not hold it.
func MakeCodecZenohValueEntryUnknownTag(tag uint8) (CodecZenohValueEntryUnknownTag, bool) {
	if tag <= 0x2 || tag > 0x3 {
		return CodecZenohValueEntryUnknownTag{}, false
	}
	return CodecZenohValueEntryUnknownTag{tag: tag, set: true}, true
}

// Value returns the tag.
func (t CodecZenohValueEntryUnknownTag) Value() uint8 {
	if !t.set {
		return 0x3
	}
	return t.tag
}

// CodecZenohValueEntryVariant is the arm of the variant a CodecZenohValueEntry holds (docs/adr/0081 §2):
// one of CodecZenohValueEntryVariantCodecZenohExtUnit, CodecZenohValueEntryVariantCodecZenohExtZint, CodecZenohValueEntryVariantCodecZenohValueZbuf, CodecZenohValueEntryVariantDefault, which only this package declares.
type CodecZenohValueEntryVariant interface {
	isCodecZenohValueEntryVariant()
}

// CodecZenohValueEntryVariantCodecZenohExtUnit is the arm of CodecZenohValueEntryVariant whose body is a CodecZenohExtUnit, chosen by the tag 0x0.
type CodecZenohValueEntryVariantCodecZenohExtUnit struct {
	body codec_zenoh_ext_unit.CodecZenohExtUnitSource
}

// MakeCodecZenohValueEntryVariantCodecZenohExtUnit returns the arm that holds what it is handed.
func MakeCodecZenohValueEntryVariantCodecZenohExtUnit(body codec_zenoh_ext_unit.CodecZenohExtUnitSource) CodecZenohValueEntryVariantCodecZenohExtUnit {
	return CodecZenohValueEntryVariantCodecZenohExtUnit{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecZenohExtUnit its codec makes by default.
func (a CodecZenohValueEntryVariantCodecZenohExtUnit) Body() codec_zenoh_ext_unit.CodecZenohExtUnitSource {
	if a.body == nil {
		return &codec_zenoh_ext_unit.CodecZenohExtUnit{}
	}
	return a.body
}

func (CodecZenohValueEntryVariantCodecZenohExtUnit) isCodecZenohValueEntryVariant() {}

// CodecZenohValueEntryVariantCodecZenohExtZint is the arm of CodecZenohValueEntryVariant whose body is a CodecZenohExtZint, chosen by the tag 0x1.
type CodecZenohValueEntryVariantCodecZenohExtZint struct {
	body codec_zenoh_ext_zint.CodecZenohExtZintSource
}

// MakeCodecZenohValueEntryVariantCodecZenohExtZint returns the arm that holds what it is handed.
func MakeCodecZenohValueEntryVariantCodecZenohExtZint(body codec_zenoh_ext_zint.CodecZenohExtZintSource) CodecZenohValueEntryVariantCodecZenohExtZint {
	return CodecZenohValueEntryVariantCodecZenohExtZint{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecZenohExtZint its codec makes by default.
func (a CodecZenohValueEntryVariantCodecZenohExtZint) Body() codec_zenoh_ext_zint.CodecZenohExtZintSource {
	if a.body == nil {
		return &codec_zenoh_ext_zint.CodecZenohExtZint{}
	}
	return a.body
}

func (CodecZenohValueEntryVariantCodecZenohExtZint) isCodecZenohValueEntryVariant() {}

// CodecZenohValueEntryVariantCodecZenohValueZbuf is the arm of CodecZenohValueEntryVariant whose body is a CodecZenohValueZbuf, chosen by the tag 0x2.
type CodecZenohValueEntryVariantCodecZenohValueZbuf struct {
	body codec_zenoh_value_zbuf.CodecZenohValueZbufSource
}

// MakeCodecZenohValueEntryVariantCodecZenohValueZbuf returns the arm that holds what it is handed.
func MakeCodecZenohValueEntryVariantCodecZenohValueZbuf(body codec_zenoh_value_zbuf.CodecZenohValueZbufSource) CodecZenohValueEntryVariantCodecZenohValueZbuf {
	return CodecZenohValueEntryVariantCodecZenohValueZbuf{body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecZenohValueZbuf its codec makes by default.
func (a CodecZenohValueEntryVariantCodecZenohValueZbuf) Body() codec_zenoh_value_zbuf.CodecZenohValueZbufSource {
	if a.body == nil {
		return &codec_zenoh_value_zbuf.CodecZenohValueZbuf{}
	}
	return a.body
}

func (CodecZenohValueEntryVariantCodecZenohValueZbuf) isCodecZenohValueEntryVariant() {}

// CodecZenohValueEntryVariantDefault is the arm of CodecZenohValueEntryVariant whose body is a CodecZenohExtUnit, chosen by every tag no arm names.
type CodecZenohValueEntryVariantDefault struct {
	tag  CodecZenohValueEntryUnknownTag
	body codec_zenoh_ext_unit.CodecZenohExtUnitSource
}

// MakeCodecZenohValueEntryVariantDefault returns the arm that holds what it is handed.
func MakeCodecZenohValueEntryVariantDefault(tag CodecZenohValueEntryUnknownTag, body codec_zenoh_ext_unit.CodecZenohExtUnitSource) CodecZenohValueEntryVariantDefault {
	return CodecZenohValueEntryVariantDefault{tag: tag, body: body}
}

// Body returns the body the arm holds; an arm that holds none, as the zero
// arm, holds the CodecZenohExtUnit its codec makes by default.
func (a CodecZenohValueEntryVariantDefault) Body() codec_zenoh_ext_unit.CodecZenohExtUnitSource {
	if a.body == nil {
		return &codec_zenoh_ext_unit.CodecZenohExtUnit{}
	}
	return a.body
}

// Tag returns the tag the arm holds, which no arm names.
func (a CodecZenohValueEntryVariantDefault) Tag() CodecZenohValueEntryUnknownTag {
	return a.tag
}

func (CodecZenohValueEntryVariantDefault) isCodecZenohValueEntryVariant() {}

// CodecZenohValueEntrySource is what the encode of CodecZenohValueEntry reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecZenohValueEntry is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecZenohValueEntrySource interface {
	Header() uint8
	Body() CodecZenohValueEntryVariant
}

// CodecZenohValueEntry represents the codec frame layout.
type CodecZenohValueEntry struct {
	header uint8
	body CodecZenohValueEntryVariant
}

// MakeCodecZenohValueEntry returns the CodecZenohValueEntry that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecZenohValueEntry, or as its zero value, and is read through its methods.
func MakeCodecZenohValueEntry(header uint8, body CodecZenohValueEntryVariant) CodecZenohValueEntry {
	return CodecZenohValueEntry{header: header, body: body}
}

// Header returns the element the value presents as Header.
func (s *CodecZenohValueEntry) Header() uint8 {
	return s.header
}

// Body returns the arm of the variant the value holds; a value that
// was handed none, as the zero value, holds CodecZenohValueEntryVariantCodecZenohExtUnit{}.
func (s *CodecZenohValueEntry) Body() CodecZenohValueEntryVariant {
	if s.body == nil {
		return CodecZenohValueEntryVariantCodecZenohExtUnit{}
	}
	return s.body
}

// CodecZenohValueEntryOverrides holds the one-bit flags of CodecZenohValueEntry a parent may
// set in place of the ones a value presents, such as the flag a chain whose
// entries are CodecZenohValueEntry ends them on, which the chain derives from where
// each entry stands. A flag it leaves absent is the one the value presents.
type CodecZenohValueEntryOverrides struct {
	// HeaderM is the `M` flag of `header`, where a parent sets it.
	HeaderM optional.Of[bool]
	// HeaderZ is the `Z` flag of `header`, where a parent sets it.
	HeaderZ optional.Of[bool]
}

// EncodeSource writes any source of CodecZenohValueEntry into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecZenohValueEntrySource, w codec.SceSink) error {
	return EncodeSourceOverriding(src, w, CodecZenohValueEntryOverrides{})
}

// EncodeSourceOverriding is EncodeSource, each flag overrides sets written in
// place of the one src presents.
func EncodeSourceOverriding(src CodecZenohValueEntrySource, w codec.SceSink, overrides CodecZenohValueEntryOverrides) error {
	_rBody := src.Body()
	var _tBody uint64
	switch _b := _rBody.(type) {
	case CodecZenohValueEntryVariantCodecZenohExtUnit:
		_tBody = 0x0
	case CodecZenohValueEntryVariantCodecZenohExtZint:
		_tBody = 0x1
	case CodecZenohValueEntryVariantCodecZenohValueZbuf:
		_tBody = 0x2
	case CodecZenohValueEntryVariantDefault:
		_tBody = uint64(_b.Tag().Value())
	}
	_cHeader := src.Header()
	_cHeader = (_cHeader &^ 0x60) | (uint8(_tBody & 0x3) << 5)
	if _o, ok := overrides.HeaderM.Get(); ok {
		_cHeader &^= 0x10
		if _o {
			_cHeader |= 0x10
		}
	}
	if _o, ok := overrides.HeaderZ.Get(); ok {
		_cHeader &^= 0x80
		if _o {
			_cHeader |= 0x80
		}
	}
	if err := w.WriteBytes([]byte{byte(_cHeader)}); err != nil {
		return err
	}
	switch _b := _rBody.(type) {
	case CodecZenohValueEntryVariantCodecZenohExtUnit:
		if err := codec_zenoh_ext_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecZenohValueEntryVariantCodecZenohExtZint:
		if err := codec_zenoh_ext_zint.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecZenohValueEntryVariantCodecZenohValueZbuf:
		if err := codec_zenoh_value_zbuf.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	case CodecZenohValueEntryVariantDefault:
		if err := codec_zenoh_ext_unit.EncodeSource(_b.Body(), w); err != nil {
			return err
		}
	default:
		panic("CodecZenohValueEntry: the source presents no arm of its variant")
	}
	return nil
}

// NewCodecZenohValueEntry returns a CodecZenohValueEntry initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecZenohValueEntry().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecZenohValueEntry{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecZenohValueEntry() *CodecZenohValueEntry {
	return &CodecZenohValueEntry{
	}
}

// DecodeCodecZenohValueEntry decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohValueEntry(cursor *codec.SceCursor, afterShm byte) (*CodecZenohValueEntry, error) {
	// Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
	raw, err := cursor.PeekSlice(1)
	if err != nil {
		return nil, err
	}
	Header := raw[0]
	if err := cursor.Advance(1); err != nil {
		return nil, err
	}
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	var body CodecZenohValueEntryVariant
	switch uint8((Header >> 5) & 0x03) {
	case 0:
		_arm, err := codec_zenoh_ext_unit.DecodeCodecZenohExtUnit(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecZenohValueEntryVariantCodecZenohExtUnit(_arm)
	case 1:
		_arm, err := codec_zenoh_ext_zint.DecodeCodecZenohExtZint(cursor)
		if err != nil {
			return nil, err
		}
		body = MakeCodecZenohValueEntryVariantCodecZenohExtZint(_arm)
	case 2:
		_arm, err := codec_zenoh_value_zbuf.DecodeCodecZenohValueZbuf(cursor, afterShm)
		if err != nil {
			return nil, err
		}
		body = MakeCodecZenohValueEntryVariantCodecZenohValueZbuf(_arm)
	default:
		_arm, err := codec_zenoh_ext_unit.DecodeCodecZenohExtUnit(cursor)
		if err != nil {
			return nil, err
		}
		_tag := uint8((Header >> 5) & 0x03)
		body = MakeCodecZenohValueEntryVariantDefault(CodecZenohValueEntryUnknownTag{tag: _tag, set: true}, _arm)
	}
	return &CodecZenohValueEntry{
		header: Header,
		body: body,
	}, nil
}

// RFC §synth-5-B flags primitive: per-bit-range accessors over
// the carrier field. Single-bit (width=1) reads as bool; multi-bit
// (width>=2) reads as the smallest unsigned int type that fits. Setters
// mask + shift on the way in so out-of-range callers can't corrupt
// sibling bits. Wire layout is unchanged — the carrier still occupies
// its declared bytes.
func (s *CodecZenohValueEntry) ExtId() uint8 {
	return uint8((s.header >> 0) & 0x0F)
}

func (s *CodecZenohValueEntry) SetExtId(v uint8) {
	const _shiftedMask uint8 = 0x0F << 0
	_val := (uint8(v) & 0x0F) << 0
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecZenohValueEntry) M() bool {
	return (s.header & 0x10) != 0
}

func (s *CodecZenohValueEntry) SetM(v bool) {
	if v {
		s.header |= 0x10
	} else {
		s.header &^= 0x10
	}
}

func (s *CodecZenohValueEntry) Enc() uint8 {
	return uint8((s.header >> 5) & 0x03)
}

func (s *CodecZenohValueEntry) SetEnc(v uint8) {
	const _shiftedMask uint8 = 0x03 << 5
	_val := (uint8(v) & 0x03) << 5
	s.header = (s.header &^ _shiftedMask) | _val
}

func (s *CodecZenohValueEntry) Z() bool {
	return (s.header & 0x80) != 0
}

func (s *CodecZenohValueEntry) SetZ(v bool) {
	if v {
		s.header |= 0x80
	} else {
		s.header &^= 0x80
	}
}

// Encode writes the CodecZenohValueEntry into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohValueEntry) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohValueEntry) EncodeToBytes() []byte {
	_dst := make([]byte, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
