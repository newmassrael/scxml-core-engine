# SCE-MAP: codec_variant_tag_except_by_enc:8 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, NeedMoreBytes, SceCursor, SceSink
from sce_forge_runtime.bounded import UnknownTag
from .codec_variant_tag_except_unit import CodecVariantTagExceptUnit
from .codec_variant_tag_except_qos import CodecVariantTagExceptQos
from .codec_variant_tag_except_timestamp import CodecVariantTagExceptTimestamp
from . import codec_variant_tag_except_qos as sce_codec_variant_tag_except_qos
from . import codec_variant_tag_except_timestamp as sce_codec_variant_tag_except_timestamp
from . import codec_variant_tag_except_unit as sce_codec_variant_tag_except_unit

from dataclasses import dataclass, field
from typing import Optional, Protocol, Union


class CodecVariantTagExceptByEncUnknownTag(UnknownTag):
    """The tag the default arm of :class:`CodecVariantTagExceptByEnc`'s variant keeps: at
    most 255, and none an arm names (docs/adr/0065 §6 R3)."""

    MOST = 255
    KNOWN = frozenset({0, 1, 2})


@dataclass
class CodecVariantTagExceptByEncDefault:
    """The default arm of :class:`CodecVariantTagExceptByEnc`'s variant: the tag no arm
    names, which it keeps, and its body."""

    tag: CodecVariantTagExceptByEncUnknownTag = CodecVariantTagExceptByEncUnknownTag(3)
    body: sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit = field(default_factory=lambda: sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit())

    def __setattr__(self, name: str, value: object) -> None:
        # The tag is held to the tags no arm names wherever it is set,
        # where the arm is made and after (docs/adr/0065 §6 R3).
        if name == "tag":
            value = CodecVariantTagExceptByEncUnknownTag(value)
        object.__setattr__(self, name, value)


CodecVariantTagExceptByEncVariant = Union[sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, sce_codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp, CodecVariantTagExceptByEncDefault]
"""The arm a value of :class:`CodecVariantTagExceptByEnc` holds: a value of the arm's codec,
or the default arm."""


ARM_CLASSES = {0x0: sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit, 0x1: sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, 0x2: sce_codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp}
"""The class of the arm of :class:`CodecVariantTagExceptByEnc`'s variant each tag names."""


class CodecVariantTagExceptByEncSource(Protocol):
    """The elements a value of :class:`CodecVariantTagExceptByEnc` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def body(self) -> CodecVariantTagExceptByEncVariant: ...


def encode_source(src: CodecVariantTagExceptByEncSource, w: SceSink) -> None:
    """Write any source of :class:`CodecVariantTagExceptByEnc` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It refuses no value; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _v_body = src.body
    if not isinstance(_v_body, (sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, sce_codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp, CodecVariantTagExceptByEncDefault,)):
        raise TypeError(f"{type(_v_body).__name__} is no arm of CodecVariantTagExceptByEnc's variant")
    if isinstance(_v_body, sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit):
        sce_codec_variant_tag_except_unit.encode_source(_v_body, w)
    elif isinstance(_v_body, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos):
        sce_codec_variant_tag_except_qos.encode_source(_v_body, w)
    elif isinstance(_v_body, sce_codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp):
        sce_codec_variant_tag_except_timestamp.encode_source(_v_body, w)
    else:
        sce_codec_variant_tag_except_unit.encode_source(_v_body.body, w)


def tag(src: CodecVariantTagExceptByEncSource) -> int:
    """The tag of the arm a source of :class:`CodecVariantTagExceptByEnc` holds: the one the
    arm names, or the one the default arm keeps. It is what a parent writes
    where the arm says its bits, and the tag a caller hands the decode.
    Raises :class:`TypeError` for a source whose ``body`` is no arm."""
    _v = src.body
    if isinstance(_v, sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit):
        return 0
    if isinstance(_v, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos):
        return 1
    if isinstance(_v, sce_codec_variant_tag_except_timestamp.CodecVariantTagExceptTimestamp):
        return 2
    if isinstance(_v, CodecVariantTagExceptByEncDefault):
        return _v.tag
    raise TypeError(f"{type(_v).__name__} is no arm of CodecVariantTagExceptByEnc's variant")


@dataclass
class CodecVariantTagExceptByEnc:
    body: CodecVariantTagExceptByEncVariant = field(default_factory=lambda: sce_codec_variant_tag_except_unit.CodecVariantTagExceptUnit())

    @classmethod
    def decode(cls, cursor: SceCursor, tag: int) -> CodecVariantTagExceptByEnc:
        """Decode the next frame from ``cursor``; on success the cursor
        advances past the consumed bytes. A frame the codec refuses raises
        the ``CodecError`` subclass that names the refusal (docs/adr/0099,
        amendment of 2026-11-16): ``NeedMoreBytes`` when the cursor's tail
        is shorter than the frame (RFC §synth-5-B L494-519), which the
        caller resumes after appending bytes, and for a frame no more bytes
        make whole ``VleWidthOverflow``, ``InvalidUtf8``,
        ``UndeclaredEnumValue``, or a length or a count past its bound
        (``LengthOutOfRange``, ``TooManyElements``, docs/adr/0077)."""
        # Dispatch on the tag field; each arm decodes its body codec
        # from the cursor. The default arm (when declared) carries the
        # runtime tag value so encode can round-trip it back onto the
        # wire.
        if tag == 0:
            _arm = CodecVariantTagExceptUnit.decode(cursor)
            body = _arm
        elif tag == 1:
            _arm = CodecVariantTagExceptQos.decode(cursor)
            body = _arm
        elif tag == 2:
            _arm = CodecVariantTagExceptTimestamp.decode(cursor)
            body = _arm
        else:
            _arm = CodecVariantTagExceptUnit.decode(cursor)
            body = CodecVariantTagExceptByEncDefault(tag=tag, body=_arm)
        return cls(
            body=body,
        )

    def tag(self) -> int:
        """The tag of the arm this value holds: the one the arm declares, or
        the one the default arm keeps. It is the ``tag`` the decode of a value
        of this arm takes. The module's :func:`tag` says it of any source."""
        return tag(self)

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
