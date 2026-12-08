# SCE-MAP: codec_fixed_parent:12 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, NeedMoreBytes, SceCursor, SceSink
from .codec_fixed import CodecFixed
from .codec_fixed_other import CodecFixedOther
from . import codec_fixed as sce_codec_fixed
from . import codec_fixed_other as sce_codec_fixed_other

from dataclasses import dataclass, field
from typing import Optional, Protocol, Union


CodecFixedParentVariant = Union[sce_codec_fixed.CodecFixed, sce_codec_fixed_other.CodecFixedOther]
"""The arm a value of :class:`CodecFixedParent` holds: a value of the arm's codec,
or the default arm."""


ARM_CLASSES = {0x0: sce_codec_fixed.CodecFixed, 0x1: sce_codec_fixed_other.CodecFixedOther}
"""The class of the arm of :class:`CodecFixedParent`'s variant each tag names."""


class CodecFixedParentSource(Protocol):
    """The elements a value of :class:`CodecFixedParent` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def body(self) -> CodecFixedParentVariant: ...


def encode_source(src: CodecFixedParentSource, w: SceSink) -> None:
    """Write any source of :class:`CodecFixedParent` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It refuses no value; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _v_body = src.body
    if not isinstance(_v_body, (sce_codec_fixed.CodecFixed, sce_codec_fixed_other.CodecFixedOther,)):
        raise TypeError(f"{type(_v_body).__name__} is no arm of CodecFixedParent's variant")
    if isinstance(_v_body, sce_codec_fixed.CodecFixed):
        sce_codec_fixed.encode_source(_v_body, w)
    else:
        sce_codec_fixed_other.encode_source(_v_body, w)


class CodecFixedParentVisitor(Protocol):
    """What :meth:`CodecFixedParent.dispatch` hands the arm a frame's tag names
    to (docs/adr/0202): one method per arm, handed the body its decode read
    whole. What the method returns is what the dispatch returns."""

    def visit_codec_fixed(self, body: CodecFixed) -> object:
        """The body of the arm ``CodecFixed``."""
        ...

    def visit_codec_fixed_other(self, body: CodecFixedOther) -> object:
        """The body of the arm ``CodecFixedOther``."""
        ...


@dataclass
class CodecFixedParent:
    body: CodecFixedParentVariant = field(default_factory=lambda: sce_codec_fixed.CodecFixed())

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecFixedParent:
        """Decode the next frame from ``cursor``; on success the cursor
        advances past the consumed bytes. A frame the codec refuses raises
        the ``CodecError`` subclass that names the refusal (docs/adr/0099,
        amendment of 2026-11-16): ``NeedMoreBytes`` when the cursor's tail
        is shorter than the frame (RFC §synth-5-B), which the
        caller resumes after appending bytes, and for a frame no more bytes
        make whole ``VleWidthOverflow``, ``InvalidUtf8``,
        ``UndeclaredEnumValue``, or a length or a count past its bound
        (``LengthOutOfRange``, ``TooManyElements``, docs/adr/0077)."""
        # RFC §synth-5-B peek-byte / streaming-prefix:
        # streaming prefix decode (variable-length fields supported via
        # per-field present_if/tlv-chain/embed/repeat helpers). Peek-byte
        # mode additionally peeks the cursor's next byte for variant tag
        # without advancing — arm body decoder reads it as own header.
        _peek = cursor.peek_slice(1)[0]
        # Dispatch on the tag field; each arm decodes its body codec
        # from the cursor. The default arm (when declared) carries the
        # runtime tag value so encode can round-trip it back onto the
        # wire.
        if ((_peek >> 0) & 0x01) == 0:
            _arm = CodecFixed.decode(cursor)
            body = _arm
        elif ((_peek >> 0) & 0x01) == 1:
            _arm = CodecFixedOther.decode(cursor)
            body = _arm
        else:
            # codec/variant-arm-unreachable proves every tag names an arm, so
            # no frame reaches here.
            raise AssertionError("codec/variant-arm-unreachable admitted a tag no arm names")
        return cls(
            body=body,
        )

    @staticmethod
    def dispatch(cursor: SceCursor, visitor: CodecFixedParentVisitor) -> object:
        """Read the frame at ``cursor`` as the arm its tag names and hand that
        arm's body to the arm's method of ``visitor`` (docs/adr/0202): what it
        returns is returned. The cursor advances past the frame where the
        arm's body was decoded whole; a frame the arm's decode refuses raises
        the ``CodecError`` that names the refusal, no method is handed it, and
        the cursor stays where the frame starts."""
        _peek = cursor.peek_slice(1)[0]
        if ((_peek >> 0) & 0x01) == 0:
            return visitor.visit_codec_fixed(CodecFixed.decode(cursor))
        elif ((_peek >> 0) & 0x01) == 1:
            return visitor.visit_codec_fixed_other(CodecFixedOther.decode(cursor))
        # codec/variant-arm-unreachable proves every tag names an arm, so no
        # frame reaches here.
        raise AssertionError("codec/variant-arm-unreachable admitted a tag no arm names")

    def encode(self, w: SceSink) -> None:
        """RFC §synth-5-B encode-side primary: write ``self`` into the
        caller-owned ``w`` sink. Returns ``None`` on success; raises
        :class:`BufferOverflow` from a bounded sink when the destination
        has insufficient remaining capacity; growable sinks (e.g.
        :class:`BytearraySink`) are effectively infallible."""
        encode_source(self, w)

    def encode_to_bytes(self) -> bytes:
        """Heap-backed convenience facade. Runs :meth:`encode` over a
        :class:`BytearraySink` and returns the freshly-encoded bytes.
        Callers targeting zero-alloc hot paths should call :meth:`encode`
        directly against a caller-owned sink."""
        _dst = bytearray()
        self.encode(BytearraySink(_dst))
        return bytes(_dst)
