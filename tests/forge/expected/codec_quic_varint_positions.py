# SCE-MAP: codec_quic_varint_positions:22 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, LengthOutOfRange, NeedMoreBytes, SceCursor, SceSink, TooManyElements
from sce_forge_runtime.bounded import BoundedBytes, BoundedInt, BoundedTuple, UnknownTag
from .codec_repeat_elem import CodecRepeatElem
from .codec_variant_session_open import CodecVariantSessionOpen
from .codec_variant_session_close import CodecVariantSessionClose
from . import codec_repeat_elem as sce_codec_repeat_elem
from . import codec_variant_session_close as sce_codec_variant_session_close
from . import codec_variant_session_open as sce_codec_variant_session_open

from dataclasses import dataclass, field
from typing import Optional, List, Protocol, Union


class CodecQuicVarintPositionsOffsetInt(BoundedInt):
    """The ``offset`` element of :class:`CodecQuicVarintPositions`, an unsigned integer of
    64 bits, held to them where a value of it is made (docs/adr/0081 §2)."""

    BITS = 64
    SIGNED = False


class CodecQuicVarintPositionsPayloadBytes(BoundedBytes):
    """The ``payload`` element of :class:`CodecQuicVarintPositions`, 0 to 100 bytes,
    held to that bound where a value of it is made (docs/adr/0077 §3)."""

    LEAST = 0
    MOST = 100


class CodecQuicVarintPositionsItemsList(BoundedTuple):
    """The ``items`` element of :class:`CodecQuicVarintPositions`, 0 to 4 entries,
    held to that bound where a value of it is made (docs/adr/0077 §3)."""

    LEAST = 0
    MOST = 4


class CodecQuicVarintPositionsUnknownTag(UnknownTag):
    """The tag the default arm of :class:`CodecQuicVarintPositions`'s variant keeps: at
    most 4294967295, and none an arm names (docs/adr/0065 §6 R3)."""

    MOST = 4294967295
    KNOWN = frozenset({1, 16384})


@dataclass
class CodecQuicVarintPositionsDefault:
    """The default arm of :class:`CodecQuicVarintPositions`'s variant: the tag no arm
    names, which it keeps, and its body."""

    tag: CodecQuicVarintPositionsUnknownTag = CodecQuicVarintPositionsUnknownTag(0)
    body: sce_codec_variant_session_close.CodecVariantSessionClose = field(default_factory=lambda: sce_codec_variant_session_close.CodecVariantSessionClose())

    def __setattr__(self, name: str, value: object) -> None:
        # The tag is held to the tags no arm names wherever it is set,
        # where the arm is made and after (docs/adr/0065 §6 R3).
        if name == "tag":
            value = CodecQuicVarintPositionsUnknownTag(value)
        object.__setattr__(self, name, value)


CodecQuicVarintPositionsVariant = Union[sce_codec_variant_session_open.CodecVariantSessionOpen, sce_codec_variant_session_close.CodecVariantSessionClose, CodecQuicVarintPositionsDefault]
"""The arm a value of :class:`CodecQuicVarintPositions` holds: a value of the arm's codec,
or the default arm."""


ARM_CLASSES = {0x1: sce_codec_variant_session_open.CodecVariantSessionOpen, 0x4000: sce_codec_variant_session_close.CodecVariantSessionClose}
"""The class of the arm of :class:`CodecQuicVarintPositions`'s variant each tag names."""


class CodecQuicVarintPositionsSource(Protocol):
    """The elements a value of :class:`CodecQuicVarintPositions` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def offset(self) -> CodecQuicVarintPositionsOffsetInt: ...

    @property
    def payload(self) -> CodecQuicVarintPositionsPayloadBytes: ...

    @property
    def items(self) -> CodecQuicVarintPositionsItemsList: ...

    @property
    def inner(self) -> sce_codec_repeat_elem.CodecRepeatElemSource: ...

    @property
    def body(self) -> CodecQuicVarintPositionsVariant: ...


def encode_source(src: CodecQuicVarintPositionsSource, w: SceSink) -> None:
    """Write any source of :class:`CodecQuicVarintPositions` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It derives ``count``, ``inner_len``, ``payload_len`` from what each measures, and never reads it off
    the source. It raises
    :class:`LengthOutOfRange`, :class:`VleWidthOverflow` for a value no frame carries, before
    it writes a byte to ``w``; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _v_body = src.body
    if not isinstance(_v_body, (sce_codec_variant_session_open.CodecVariantSessionOpen, sce_codec_variant_session_close.CodecVariantSessionClose, CodecQuicVarintPositionsDefault,)):
        raise TypeError(f"{type(_v_body).__name__} is no arm of CodecQuicVarintPositions's variant")
    _d_payload_len = len(src.payload)
    _d_count = len(src.items)
    _t_body = (1 if isinstance(_v_body, sce_codec_variant_session_open.CodecVariantSessionOpen) else 16384 if isinstance(_v_body, sce_codec_variant_session_close.CodecVariantSessionClose) else _v_body.tag)
    _d_kind = _t_body
    _b_inner = bytearray()
    sce_codec_repeat_elem.encode_source(src.inner, BytearraySink(_b_inner))
    if len(_b_inner) > 0xFFFFFFFF:
        raise LengthOutOfRange("inner_len")
    _d_inner_len = len(_b_inner)
    if src.offset > 0x3FFFFFFFFFFFFFFF:
        raise VleWidthOverflow("offset")
    w.write_quic_varint_u64(src.offset)
    w.write_quic_varint_u16(_d_payload_len)
    w.write_bytes(src.payload)
    w.write_quic_varint_u8(_d_count)
    for _entry in src.items:
        sce_codec_repeat_elem.encode_source(_entry, w)
    w.write_quic_varint_u32(_d_inner_len)
    w.write_bytes(_b_inner)
    w.write_quic_varint_u32(_d_kind)
    if isinstance(_v_body, sce_codec_variant_session_open.CodecVariantSessionOpen):
        sce_codec_variant_session_open.encode_source(_v_body, w)
    elif isinstance(_v_body, sce_codec_variant_session_close.CodecVariantSessionClose):
        sce_codec_variant_session_close.encode_source(_v_body, w)
    else:
        sce_codec_variant_session_close.encode_source(_v_body.body, w)


@dataclass
class CodecQuicVarintPositions:
    offset: CodecQuicVarintPositionsOffsetInt = 0
    payload: CodecQuicVarintPositionsPayloadBytes = CodecQuicVarintPositionsPayloadBytes()
    items: CodecQuicVarintPositionsItemsList = CodecQuicVarintPositionsItemsList()
    inner: CodecRepeatElem = field(default_factory=CodecRepeatElem)
    body: CodecQuicVarintPositionsVariant = field(default_factory=lambda: sce_codec_variant_session_close.CodecVariantSessionClose())

    def __setattr__(self, name: str, value: object) -> None:
        # Each integer, byte string and text is held to its bound
        # wherever it is set, where the value is made and after
        # (docs/adr/0081 §2), whatever it was handed.
        if name == "offset":
            value = CodecQuicVarintPositionsOffsetInt(value)
        elif name == "payload":
            value = CodecQuicVarintPositionsPayloadBytes(value)
        elif name == "items":
            value = CodecQuicVarintPositionsItemsList(value)
        object.__setattr__(self, name, value)

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecQuicVarintPositions:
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
        f_offset = cursor.read_quic_varint_u64()
        f_payload_len = cursor.read_quic_varint_u16()
        _len = f_payload_len
        if _len > 100:
            raise LengthOutOfRange()
        _n = _len
        raw = cursor.peek_slice(_n)
        f_payload = bytes(raw)
        cursor.advance(_n)
        f_count = cursor.read_quic_varint_u8()
        if f_count > 4:
            raise TooManyElements()
        f_items = []
        for _ in range(f_count):
            f_items.append(CodecRepeatElem.decode(cursor))
        f_inner_len = cursor.read_quic_varint_u32()
        _len = int(f_inner_len)
        _inner = SceCursor(bytes(cursor.peek_slice(_len)))
        f_inner = CodecRepeatElem.decode(_inner)
        cursor.advance(_len)
        f_kind = cursor.read_quic_varint_u32()
        # Dispatch on the tag field; each arm decodes its body codec
        # from the cursor. The default arm (when declared) carries the
        # runtime tag value so encode can round-trip it back onto the
        # wire.
        if f_kind == 1:
            _arm = CodecVariantSessionOpen.decode(cursor)
            body = _arm
        elif f_kind == 16384:
            _arm = CodecVariantSessionClose.decode(cursor)
            body = _arm
        else:
            _arm = CodecVariantSessionClose.decode(cursor)
            body = CodecQuicVarintPositionsDefault(tag=f_kind, body=_arm)
        return cls(
            offset=f_offset,
            payload=f_payload,
            items=f_items,
            inner=f_inner,
            body=body,
        )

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
