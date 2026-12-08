// SCE-MAP: codec_zenoh_network_envelope:60 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package codec_zenoh_network_envelope

import (
	"github.com/newmassrael/sce-forge-runtime/codec"
	"example.com/sce-forge/codec_zenoh_interest"
	"example.com/sce-forge/codec_zenoh_response_final"
	"example.com/sce-forge/codec_zenoh_response"
	"example.com/sce-forge/codec_zenoh_request"
	"example.com/sce-forge/codec_zenoh_push"
	"example.com/sce-forge/codec_zenoh_declare"
	"example.com/sce-forge/codec_zenoh_oam"
)

// CodecZenohNetworkEnvelopeDefault bundles the runtime
// tag value with the catch-all body so encode can round-trip the
// observed tag back onto the wire (RFC §synth-5-B variant primitive).
type CodecZenohNetworkEnvelopeDefault struct {
	Tag uint8
	Body codec_zenoh_oam.CodecZenohOam
}

// CodecZenohNetworkEnvelopeVariant is a discriminated-union body for the codec's
// tag-field suffix (RFC §synth-5-B variant primitive). Exactly one of
// the pointer fields is non-nil at a time; the active arm is the one
// that matches the current tag value.
type CodecZenohNetworkEnvelopeVariant struct {
	CodecZenohInterest *codec_zenoh_interest.CodecZenohInterest
	CodecZenohResponseFinal *codec_zenoh_response_final.CodecZenohResponseFinal
	CodecZenohResponse *codec_zenoh_response.CodecZenohResponse
	CodecZenohRequest *codec_zenoh_request.CodecZenohRequest
	CodecZenohPush *codec_zenoh_push.CodecZenohPush
	CodecZenohDeclare *codec_zenoh_declare.CodecZenohDeclare
	CodecZenohOam *codec_zenoh_oam.CodecZenohOam
	Default *CodecZenohNetworkEnvelopeDefault
}

// CodecZenohNetworkEnvelope represents the codec frame layout.
type CodecZenohNetworkEnvelope struct {
	Body CodecZenohNetworkEnvelopeVariant
}

// NewCodecZenohNetworkEnvelope returns a CodecZenohNetworkEnvelope initialized with the
// declared wire-MID defaults. Go has no Default trait — round-trip
// safety (`NewCodecZenohNetworkEnvelope().Encode()` decodes back to the same
// arm) requires using this constructor rather than the bare struct
// literal `CodecZenohNetworkEnvelope{}`, which would zero-init every field
// (and leave every Variant arm pointer nil for variant codecs).
// RFC variant-default-uniformity (Go).
func NewCodecZenohNetworkEnvelope() *CodecZenohNetworkEnvelope {
	return &CodecZenohNetworkEnvelope{
		Body: CodecZenohNetworkEnvelopeVariant{
			CodecZenohOam: codec_zenoh_oam.NewCodecZenohOam(),
		},
	}
}

// DecodeCodecZenohNetworkEnvelope decodes the next frame from cursor.
// On success the cursor advances past the consumed bytes; returns
// `codec.ErrNeedMoreBytes` (without advancing) when the cursor's tail
// is shorter than the declared minimum frame (RFC §synth-5-B).
// VLE codecs may also return `codec.ErrVLEWidthOverflow`.
func DecodeCodecZenohNetworkEnvelope(cursor *codec.SceCursor) (*CodecZenohNetworkEnvelope, error) {
	// RFC §synth-5-B peek-byte / streaming-prefix:
	// streaming prefix decode (variable-length fields supported via
	// per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
	// mode additionally peeks the cursor's next byte for variant tag
	// without advancing — arm body decoder reads it as own header.
	_peekSlice, err := cursor.PeekSlice(1)
	if err != nil {
		return nil, err
	}
	_peek := _peekSlice[0]
	// Dispatch on the tag field; each arm decodes its body codec from
	// the cursor. The default arm (when declared) carries the runtime
	// tag value so encode can round-trip it back onto the wire.
	body := CodecZenohNetworkEnvelopeVariant{}
	switch uint8((_peek >> 0) & 0x1F) {
	case 25:
		_arm, err := codec_zenoh_interest.DecodeCodecZenohInterest(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohInterest = _arm
	case 26:
		_arm, err := codec_zenoh_response_final.DecodeCodecZenohResponseFinal(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohResponseFinal = _arm
	case 27:
		_arm, err := codec_zenoh_response.DecodeCodecZenohResponse(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohResponse = _arm
	case 28:
		_arm, err := codec_zenoh_request.DecodeCodecZenohRequest(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohRequest = _arm
	case 29:
		_arm, err := codec_zenoh_push.DecodeCodecZenohPush(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohPush = _arm
	case 30:
		_arm, err := codec_zenoh_declare.DecodeCodecZenohDeclare(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohDeclare = _arm
	case 31:
		_arm, err := codec_zenoh_oam.DecodeCodecZenohOam(cursor)
		if err != nil {
			return nil, err
		}
		body.CodecZenohOam = _arm
	default:
		_arm, err := codec_zenoh_oam.DecodeCodecZenohOam(cursor)
		if err != nil {
			return nil, err
		}
		body.Default = &CodecZenohNetworkEnvelopeDefault{
			Tag: uint8((_peek >> 0) & 0x1F),
			Body: *_arm,
		}
	}
	return &CodecZenohNetworkEnvelope{
		Body: body,
	}, nil
}

// CodecZenohNetworkEnvelopeVisitor is what DispatchCodecZenohNetworkEnvelope hands the arm a frame's
// tag names to (docs/adr/0202): one method per arm, handed the body its decode
// read whole. What the method answers is what DispatchCodecZenohNetworkEnvelope answers.
type CodecZenohNetworkEnvelopeVisitor[R any] interface {
	// VisitCodecZenohInterest is handed the body of the arm CodecZenohInterest.
	VisitCodecZenohInterest(body *codec_zenoh_interest.CodecZenohInterest) R
	// VisitCodecZenohResponseFinal is handed the body of the arm CodecZenohResponseFinal.
	VisitCodecZenohResponseFinal(body *codec_zenoh_response_final.CodecZenohResponseFinal) R
	// VisitCodecZenohResponse is handed the body of the arm CodecZenohResponse.
	VisitCodecZenohResponse(body *codec_zenoh_response.CodecZenohResponse) R
	// VisitCodecZenohRequest is handed the body of the arm CodecZenohRequest.
	VisitCodecZenohRequest(body *codec_zenoh_request.CodecZenohRequest) R
	// VisitCodecZenohPush is handed the body of the arm CodecZenohPush.
	VisitCodecZenohPush(body *codec_zenoh_push.CodecZenohPush) R
	// VisitCodecZenohDeclare is handed the body of the arm CodecZenohDeclare.
	VisitCodecZenohDeclare(body *codec_zenoh_declare.CodecZenohDeclare) R
	// VisitCodecZenohOam is handed the body of the arm CodecZenohOam.
	VisitCodecZenohOam(body *codec_zenoh_oam.CodecZenohOam) R
	// Other is handed a tag no arm names and the body of the catch-all.
	Other(tag uint8, body *codec_zenoh_oam.CodecZenohOam) R
}

// DispatchCodecZenohNetworkEnvelope reads the frame at cursor as the arm its tag names and
// hands that arm's body to the arm's method of visitor (docs/adr/0202): its answer
// is the answer. The cursor moves past the frame where the arm's body was
// decoded whole; a frame the arm's decode refuses returns its error, no method
// is handed it, and the cursor stays where the frame starts.
func DispatchCodecZenohNetworkEnvelope[R any](cursor *codec.SceCursor, visitor CodecZenohNetworkEnvelopeVisitor[R]) (R, error) {
	var none R
	_peekSlice, err := cursor.PeekSlice(1)
	if err != nil {
		return none, err
	}
	_peek := _peekSlice[0]
	switch uint8((_peek >> 0) & 0x1F) {
	case 25:
		body, err := codec_zenoh_interest.DecodeCodecZenohInterest(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohInterest(body), nil
	case 26:
		body, err := codec_zenoh_response_final.DecodeCodecZenohResponseFinal(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohResponseFinal(body), nil
	case 27:
		body, err := codec_zenoh_response.DecodeCodecZenohResponse(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohResponse(body), nil
	case 28:
		body, err := codec_zenoh_request.DecodeCodecZenohRequest(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohRequest(body), nil
	case 29:
		body, err := codec_zenoh_push.DecodeCodecZenohPush(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohPush(body), nil
	case 30:
		body, err := codec_zenoh_declare.DecodeCodecZenohDeclare(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohDeclare(body), nil
	case 31:
		body, err := codec_zenoh_oam.DecodeCodecZenohOam(cursor)
		if err != nil {
			return none, err
		}
		return visitor.VisitCodecZenohOam(body), nil
	default:
		body, err := codec_zenoh_oam.DecodeCodecZenohOam(cursor)
		if err != nil {
			return none, err
		}
		return visitor.Other(uint8((_peek >> 0) & 0x1F), body), nil
	}
}

// Encode writes the CodecZenohNetworkEnvelope into the caller-owned sink.
// Returns nil on success; codec.ErrBufferOverflow from a bounded sink
// when the destination has insufficient remaining capacity; growable
// sinks (e.g. BytesSink) are effectively infallible.
func (s *CodecZenohNetworkEnvelope) Encode(w codec.SceSink) error {
	// RFC §synth-5-B peek-byte / streaming-prefix.
	// Append the active arm body's encoded bytes via the same sink.
	switch {
	case s.Body.CodecZenohInterest != nil:
		if err := s.Body.CodecZenohInterest.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohResponseFinal != nil:
		if err := s.Body.CodecZenohResponseFinal.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohResponse != nil:
		if err := s.Body.CodecZenohResponse.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohRequest != nil:
		if err := s.Body.CodecZenohRequest.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohPush != nil:
		if err := s.Body.CodecZenohPush.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohDeclare != nil:
		if err := s.Body.CodecZenohDeclare.Encode(w); err != nil {
			return err
		}
	case s.Body.CodecZenohOam != nil:
		if err := s.Body.CodecZenohOam.Encode(w); err != nil {
			return err
		}
	case s.Body.Default != nil:
		if err := s.Body.Default.Body.Encode(w); err != nil {
			return err
		}
	}
	return nil
}

// EncodeToBytes is the heap-backed convenience facade. Runs Encode
// over a BytesSink and returns the freshly-encoded byte slice.
// Callers targeting zero-alloc hot paths should call Encode directly
// against a caller-owned sink (e.g. BoundedSink over a stack buffer).
func (s *CodecZenohNetworkEnvelope) EncodeToBytes() []byte {
	_dst := make([]byte, 0)
	_ = s.Encode(codec.NewBytesSink(&_dst))
	return _dst
}
