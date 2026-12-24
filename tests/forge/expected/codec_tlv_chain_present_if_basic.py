# SCE-MAP: codec_tlv_chain_present_if_basic:37 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, NeedMoreBytes, SceCursor, SceSink, TooManyElements
from sce_forge_runtime.bounded import BoundedInt, BoundedTuple
from .codec_tlv_entry import CodecTlvEntry
from . import codec_tlv_entry as sce_codec_tlv_entry

from dataclasses import dataclass, field
from typing import Optional, List, Protocol


class CodecTlvChainPresentIfBasicCarrierInt(BoundedInt):
    """The ``carrier`` element of :class:`CodecTlvChainPresentIfBasic`, an unsigned integer of
    8 bits, held to them where a value of it is made (docs/adr/0081 §2)."""

    BITS = 8
    SIGNED = False


class CodecTlvChainPresentIfBasicEntriesList(BoundedTuple):
    """The ``entries`` element of :class:`CodecTlvChainPresentIfBasic`, 0 to 4 entries,
    held to that bound where a value of it is made (docs/adr/0077 §3)."""

    LEAST = 0
    MOST = 4


class CodecTlvChainPresentIfBasicSource(Protocol):
    """The elements a value of :class:`CodecTlvChainPresentIfBasic` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def carrier(self) -> CodecTlvChainPresentIfBasicCarrierInt: ...

    @property
    def entries(self) -> Optional[CodecTlvChainPresentIfBasicEntriesList]: ...


def encode_source(src: CodecTlvChainPresentIfBasicSource, w: SceSink) -> None:
    """Write any source of :class:`CodecTlvChainPresentIfBasic` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It refuses no value; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _c_carrier = src.carrier
    _c_carrier = (_c_carrier & ~0x1) | (0x1 if src.entries is not None else 0)
    w.write_u8(_c_carrier & 0xFF)
    if src.entries is not None:
        for _entry in src.entries:
            sce_codec_tlv_entry.encode_source(_entry, w)


def reads_to_end(src: CodecTlvChainPresentIfBasicSource) -> bool:
    """Whether the frame :func:`encode_source` writes for ``src`` ends with a
    read to the end of the frame, which a codec that holds the value before
    another read refuses (docs/adr/0102, amendment of 2026-12-22)."""
    return src.entries is not None


@dataclass
class CodecTlvChainPresentIfBasic:
    carrier: CodecTlvChainPresentIfBasicCarrierInt = 0
    entries: Optional[CodecTlvChainPresentIfBasicEntriesList] = None

    def __setattr__(self, name: str, value: object) -> None:
        # Each integer, byte string and text is held to its bound
        # wherever it is set, where the value is made and after
        # (docs/adr/0081 §2), whatever it was handed.
        if name == "carrier":
            value = CodecTlvChainPresentIfBasicCarrierInt(value)
        elif name == "entries":
            value = None if value is None else CodecTlvChainPresentIfBasicEntriesList(value)
        object.__setattr__(self, name, value)

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecTlvChainPresentIfBasic:
        """Decode the next frame from ``cursor``; on success the cursor
        advances past the consumed bytes. A frame the codec refuses raises
        the ``CodecError`` subclass that names the refusal (docs/adr/0099,
        amendment of 2026-11-16): ``NeedMoreBytes`` when the cursor's tail
        is shorter than the frame (RFC §synth-5-B), which the
        caller resumes after appending bytes, and for a frame no more bytes
        make whole ``VleWidthOverflow``, ``InvalidUtf8``,
        ``UndeclaredEnumValue``, or a length or a count past its bound
        (``LengthOutOfRange``, ``TooManyElements``, docs/adr/0077)."""
        # Streaming cursor decode (SSOT selection: `needs_streaming`).
        # The positional `raw[byte_off]` path is valid only when every
        # field's absolute offset is fixed at codegen time; this branch
        # handles every codec where it is not — present-if-gated fields
        # (runtime presence), VLE / repeat / TLV-chain / embed fields
        # (runtime width), string fields (UTF-8 decode), and a fixed field
        # after a variable-length payload (offset depends on the payload
        # length). Each field reads its own bytes and advances past what it
        # consumed; a refusal raises the `CodecError` that names it.
        raw = cursor.peek_slice(1)
        f_carrier = raw[0]
        cursor.advance(1)
        if (f_carrier & 0x01) != 0:
            f_entries = []
            for _ in range(4):
                if cursor.remaining() == 0:
                    break
                f_entries.append(CodecTlvEntry.decode(cursor))
            if cursor.remaining() > 0:
                raise TooManyElements()
        else:
            f_entries = None
        return cls(
            carrier=f_carrier,
            entries=f_entries,
        )

    # RFC §synth-5-B flags primitive: per-bit-range accessors over
    # the carrier field. Single-bit (width=1) reads as bool; multi-bit
    # (width>=2) reads as ``int`` (Python ints are unbounded, so a single
    # ``int`` covers every result-type width). Setters mask + shift on
    # the way in so out-of-range callers can't corrupt sibling bits.
    # Plain methods (rather than @property) for API symmetry with
    # Rust / Cpp / Kotlin / Go / C11. Wire layout is unchanged.
    def has_chain(self) -> bool:
        return (self.carrier & 0x01) != 0

    def set_has_chain(self, v: bool) -> None:
        if v:
            self.carrier = (self.carrier | 0x01) & 0xFF
        else:
            self.carrier = self.carrier & (0xFF ^ 0x01)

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
