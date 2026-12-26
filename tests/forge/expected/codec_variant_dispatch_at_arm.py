# SCE-MAP: codec_variant_dispatch_at_arm:13 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, LengthOutOfRange, NeedMoreBytes, SceCursor, SceSink
from sce_forge_runtime.bounded import BoundedInt, UnknownTag
from .codec_variant_tag_except_qos import CodecVariantTagExceptQos
from .codec_variant_tag_except_by_enc import CodecVariantTagExceptByEnc
from . import codec_variant_tag_except_by_enc as sce_codec_variant_tag_except_by_enc
from . import codec_variant_tag_except_qos as sce_codec_variant_tag_except_qos

from dataclasses import dataclass, field
from typing import Optional, Protocol, Union


class CodecVariantDispatchAtArmHeaderInt(BoundedInt):
    """The ``header`` element of :class:`CodecVariantDispatchAtArm`, an unsigned integer of
    8 bits, held to them where a value of it is made (docs/adr/0081 §2)."""

    BITS = 8
    SIGNED = False


class CodecVariantDispatchAtArmUnknownTag(UnknownTag):
    """The tag the default arm of :class:`CodecVariantDispatchAtArm`'s variant keeps: at
    most 7, and none an arm names (docs/adr/0065 §6 R3)."""

    MOST = 7
    KNOWN = frozenset({1, 2})


@dataclass
class CodecVariantDispatchAtArmDefault:
    """The default arm of :class:`CodecVariantDispatchAtArm`'s variant: the tag no arm
    names, which it keeps, and its body."""

    tag: CodecVariantDispatchAtArmUnknownTag = CodecVariantDispatchAtArmUnknownTag(0)
    body: sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc = field(default_factory=lambda: sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc())

    def __setattr__(self, name: str, value: object) -> None:
        # The tag is held to the tags no arm names wherever it is set,
        # where the arm is made and after (docs/adr/0065 §6 R3).
        if name == "tag":
            value = CodecVariantDispatchAtArmUnknownTag(value)
        object.__setattr__(self, name, value)


CodecVariantDispatchAtArmVariant = Union[sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc, CodecVariantDispatchAtArmDefault]
"""The arm a value of :class:`CodecVariantDispatchAtArm` holds: a value of the arm's codec,
or the default arm."""


ARM_CLASSES = {0x1: sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, 0x2: sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc}
"""The class of the arm of :class:`CodecVariantDispatchAtArm`'s variant each tag names."""


class CodecVariantDispatchAtArmSource(Protocol):
    """The elements a value of :class:`CodecVariantDispatchAtArm` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def header(self) -> CodecVariantDispatchAtArmHeaderInt: ...

    @property
    def body(self) -> CodecVariantDispatchAtArmVariant: ...


def encode_source(src: CodecVariantDispatchAtArmSource, w: SceSink, *, override_header_more: Optional[int] = None) -> None:
    """Write any source of :class:`CodecVariantDispatchAtArm` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). A chain that holds it
    sets the flag its entries end on by its keyword, in place of the value's. It raises
    :class:`LengthOutOfRange` for a value no frame carries, before
    it writes a byte to ``w``; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _v_body = src.body
    if not isinstance(_v_body, (sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc, CodecVariantDispatchAtArmDefault,)):
        raise TypeError(f"{type(_v_body).__name__} is no arm of CodecVariantDispatchAtArm's variant")
    _t_body = (1 if isinstance(_v_body, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos) else 2 if isinstance(_v_body, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc) else _v_body.tag)
    _p_header_enc = 0
    if isinstance(_v_body, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc):
        _p_header_enc |= sce_codec_variant_tag_except_by_enc.tag(_v_body)
    if isinstance(_v_body, CodecVariantDispatchAtArmDefault):
        _p_header_enc |= sce_codec_variant_tag_except_by_enc.tag(_v_body.body)
    _c_header = src.header
    _c_header = (_c_header & ~0x7) | ((_t_body & 0x7) << 0)
    if isinstance(_v_body, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc) or isinstance(_v_body, CodecVariantDispatchAtArmDefault):
        if _p_header_enc > 0x3:
            raise LengthOutOfRange("header.enc")
        _c_header = (_c_header & ~0x30) | ((_p_header_enc & 0x3) << 4)
    if override_header_more is not None:
        _c_header = (_c_header & ~0x80) | ((override_header_more & 0x1) << 7)
    w.write_u8(_c_header & 0xFF)
    if isinstance(_v_body, sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos):
        sce_codec_variant_tag_except_qos.encode_source(_v_body, w)
    elif isinstance(_v_body, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc):
        sce_codec_variant_tag_except_by_enc.encode_source(_v_body, w)
    else:
        sce_codec_variant_tag_except_by_enc.encode_source(_v_body.body, w)


@dataclass
class CodecVariantDispatchAtArm:
    header: CodecVariantDispatchAtArmHeaderInt = 0
    body: CodecVariantDispatchAtArmVariant = field(default_factory=lambda: sce_codec_variant_tag_except_qos.CodecVariantTagExceptQos())

    def __setattr__(self, name: str, value: object) -> None:
        # Each integer, byte string and text is held to its bound
        # wherever it is set, where the value is made and after
        # (docs/adr/0081 §2), whatever it was handed.
        if name == "header":
            value = CodecVariantDispatchAtArmHeaderInt(value)
        object.__setattr__(self, name, value)

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecVariantDispatchAtArm:
        """Decode the next frame from ``cursor``; on success the cursor
        advances past the consumed bytes. A frame the codec refuses raises
        the ``CodecError`` subclass that names the refusal (docs/adr/0099,
        amendment of 2026-11-16): ``NeedMoreBytes`` when the cursor's tail
        is shorter than the frame (RFC §synth-5-B), which the
        caller resumes after appending bytes, and for a frame no more bytes
        make whole ``VleWidthOverflow``, ``InvalidUtf8``,
        ``UndeclaredEnumValue``, or a length or a count past its bound
        (``LengthOutOfRange``, ``TooManyElements``, docs/adr/0077)."""
        # Decode fixed prefix (RFC §synth-5-B variant: fields before tag suffix).
        raw = cursor.peek_slice(1)
        f_header = raw[0]
        cursor.advance(1)
        # Dispatch on the tag field; each arm decodes its body codec
        # from the cursor. The default arm (when declared) carries the
        # runtime tag value so encode can round-trip it back onto the
        # wire.
        if ((f_header >> 0) & 0x07) == 1:
            _arm = CodecVariantTagExceptQos.decode(cursor)
            body = _arm
        elif ((f_header >> 0) & 0x07) == 2:
            _arm = CodecVariantTagExceptByEnc.decode(cursor, ((f_header >> 4) & 0x3))
            body = _arm
        else:
            _arm = CodecVariantTagExceptByEnc.decode(cursor, ((f_header >> 4) & 0x3))
            body = CodecVariantDispatchAtArmDefault(tag=((f_header >> 0) & 0x07), body=_arm)
        return cls(
            header=f_header,
            body=body,
        )

    # RFC §synth-5-B flags primitive: per-bit-range accessors over
    # the carrier field. Single-bit (width=1) reads as bool; multi-bit
    # (width>=2) reads as ``int`` (Python ints are unbounded, so a single
    # ``int`` covers every result-type width). Setters mask + shift on
    # the way in so out-of-range callers can't corrupt sibling bits.
    # Plain methods (rather than @property) for API symmetry with
    # Rust / Cpp / Kotlin / Go / C11. Wire layout is unchanged.
    def kind(self) -> int:
        return (self.header >> 0) & 0x07

    def set_kind(self, v: int) -> None:
        _shifted_mask = 0x07 << 0
        _val = (v & 0x07) << 0
        self.header = ((self.header & (0xFF ^ _shifted_mask)) | _val) & 0xFF

    def enc(self) -> int:
        return (self.header >> 4) & 0x03

    def set_enc(self, v: int) -> None:
        _shifted_mask = 0x03 << 4
        _val = (v & 0x03) << 4
        self.header = ((self.header & (0xFF ^ _shifted_mask)) | _val) & 0xFF

    def more(self) -> bool:
        return (self.header & 0x80) != 0

    def set_more(self, v: bool) -> None:
        if v:
            self.header = (self.header | 0x80) & 0xFF
        else:
            self.header = self.header & (0xFF ^ 0x80)

    def encode(self, w: SceSink) -> None:
        """RFC §synth-5-B encode-side primary: write ``self`` into the
        caller-owned ``w`` sink. Returns ``None`` on success; raises
        :class:`BufferOverflow` from a bounded sink when the destination
        has insufficient remaining capacity; growable sinks (e.g.
        :class:`BytearraySink`) are effectively infallible. Raises,
        before the first byte, the error a decode of the frame would give
        for a value it cannot carry: a byte string, text or list outside its
        bound, or a gated field its gate disagrees with."""
        encode_source(self, w)

    def encode_to_bytes(self) -> bytes:
        """Heap-backed convenience facade. Runs :meth:`encode` over a
        :class:`BytearraySink` and returns the freshly-encoded bytes.
        Callers targeting zero-alloc hot paths should call :meth:`encode`
        directly against a caller-owned sink."""
        _dst = bytearray()
        self.encode(BytearraySink(_dst))
        return bytes(_dst)
