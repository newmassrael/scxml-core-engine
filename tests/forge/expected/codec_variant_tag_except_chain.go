// SCE-MAP: codec_variant_tag_except_chain:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_variant_tag_except_chain

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	"example.com/sce-forge/codec_variant_tag_except_plain"
)

// CodecVariantTagExceptChainExtensionsBound is the bound of the extensions element of CodecVariantTagExceptChain: 1 to 4 entries
// (docs/adr/0065 §6 R2). A List of it is made only within it.
type CodecVariantTagExceptChainExtensionsBound struct{}

// Least is the fewest entries the element holds.
func (CodecVariantTagExceptChainExtensionsBound) Least() int { return 1 }

// Most is the most entries the element holds.
func (CodecVariantTagExceptChainExtensionsBound) Most() int { return 4 }

// CodecVariantTagExceptChainSource is what the encode of CodecVariantTagExceptChain reads: one method
// for each element a value presents (docs/adr/0081 §2). CodecVariantTagExceptChain is one,
// and so is any value with these methods. The encode derives every other
// element of the frame.
type CodecVariantTagExceptChainSource interface {
	Extensions() codec.List[CodecVariantTagExceptChainExtensionsBound, codec_variant_tag_except_plain.CodecVariantTagExceptPlainSource]
}

// CodecVariantTagExceptChain represents the codec frame layout.
type CodecVariantTagExceptChain struct {
	extensions codec.List[CodecVariantTagExceptChainExtensionsBound, codec_variant_tag_except_plain.CodecVariantTagExceptPlainSource]
}

// MakeCodecVariantTagExceptChain returns the CodecVariantTagExceptChain that presents each element it
// is handed, in declaration order (docs/adr/0081 §2). Its fields are
// unexported: outside this package a value is made here, by
// DecodeCodecVariantTagExceptChain, or as its zero value, and is read through its methods.
func MakeCodecVariantTagExceptChain(extensions codec.List[CodecVariantTagExceptChainExtensionsBound, codec_variant_tag_except_plain.CodecVariantTagExceptPlainSource]) CodecVariantTagExceptChain {
	return CodecVariantTagExceptChain{extensions: extensions}
}

// Extensions returns the element the value presents as Extensions.
func (s *CodecVariantTagExceptChain) Extensions() codec.List[CodecVariantTagExceptChainExtensionsBound, codec_variant_tag_except_plain.CodecVariantTagExceptPlainSource] {
	return s.extensions
}

// EncodeSource writes any source of CodecVariantTagExceptChain into w, each element read
// off src and written where the codec's encode plan lays it out
// (docs/adr/0081). It refuses no value: it returns only the
// error of w, codec.ErrBufferOverflow from a bounded sink
// that has no room left.
func EncodeSource(src CodecVariantTagExceptChainSource, w codec.SceSink) error {
	{
		_leftExtensions := src.Extensions().Len()
		for _e := range src.Extensions().All() {
			_leftExtensions--
			if err := codec_variant_tag_except_plain.EncodeSourceOverriding(_e, w, codec_variant_tag_except_plain.CodecVariantTagExceptPlainOverrides{HeaderZ: optional.Some(_leftExtensions != 0)}); err != nil {
				return err
			}
		}
	}
	return nil
}

// DecodeCodecVariantTagExceptChain decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B L494-519).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecVariantTagExceptChain(cursor *codec.SceCursor) (*CodecVariantTagExceptChain, error) {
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
	Extensions := make([]codec_variant_tag_except_plain.CodecVariantTagExceptPlain, 0, 4)
	_more := false
	for _i := 0; _i < int(4); _i++ {
		_elem, err := codec_variant_tag_except_plain.DecodeCodecVariantTagExceptPlain(cursor)
		if err != nil {
			return nil, err
		}
		_more = _elem.Z()
		Extensions = append(Extensions, *_elem)
		if !_more {
			break
		}
	}
	if _more && cursor.Remaining() == 0 {
		return nil, codec.ErrNeedMoreBytes
	}
	if _more {
		return nil, codec.ErrTooManyElements
	}
	_lExtensions, err := codec.MakeList[CodecVariantTagExceptChainExtensionsBound](codec.SourcesOf(Extensions, func(e *codec_variant_tag_except_plain.CodecVariantTagExceptPlain) codec_variant_tag_except_plain.CodecVariantTagExceptPlainSource { return e }))
	if err != nil {
		return nil, err
	}
	return &CodecVariantTagExceptChain{
		extensions: _lExtensions,
	}, nil
}

// Encode writes the CodecVariantTagExceptChain into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecVariantTagExceptChain) Encode(w codec.SceSink) error {
	return EncodeSource(s, w)
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecVariantTagExceptChain) EncodeToBytes() []byte {
	_dst := make([]byte, 0, 104)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
