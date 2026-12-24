# SCE-MAP: codec_tlv_chain_basic:16 :: _forge_body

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


class CodecTlvChainBasicHeaderFlagsInt(BoundedInt):
    """The ``header_flags`` element of :class:`CodecTlvChainBasic`, an unsigned integer of
    8 bits, held to them where a value of it is made (docs/adr/0081 §2)."""

    BITS = 8
    SIGNED = False


class CodecTlvChainBasicExtensionsList(BoundedTuple):
    """The ``extensions`` element of :class:`CodecTlvChainBasic`, 0 to 8 entries,
    held to that bound where a value of it is made (docs/adr/0077 §3)."""

    LEAST = 0
    MOST = 8


class CodecTlvChainBasicSource(Protocol):
    """The elements a value of :class:`CodecTlvChainBasic` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""

    @property
    def header_flags(self) -> CodecTlvChainBasicHeaderFlagsInt: ...

    @property
    def extensions(self) -> CodecTlvChainBasicExtensionsList: ...


def encode_source(src: CodecTlvChainBasicSource, w: SceSink) -> None:
    """Write any source of :class:`CodecTlvChainBasic` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It refuses no value; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    w.write_u8(src.header_flags & 0xFF)
    for _entry in src.extensions:
        sce_codec_tlv_entry.encode_source(_entry, w)


def reads_to_end(src: CodecTlvChainBasicSource) -> bool:
    """Whether the frame :func:`encode_source` writes for ``src`` ends with a
    read to the end of the frame, which a codec that holds the value before
    another read refuses (docs/adr/0102, amendment of 2026-12-22)."""
    return True


@dataclass
class CodecTlvChainBasic:
    header_flags: CodecTlvChainBasicHeaderFlagsInt = 0
    extensions: CodecTlvChainBasicExtensionsList = CodecTlvChainBasicExtensionsList()

    def __setattr__(self, name: str, value: object) -> None:
        # Each integer, byte string and text is held to its bound
        # wherever it is set, where the value is made and after
        # (docs/adr/0081 §2), whatever it was handed.
        if name == "header_flags":
            value = CodecTlvChainBasicHeaderFlagsInt(value)
        elif name == "extensions":
            value = CodecTlvChainBasicExtensionsList(value)
        object.__setattr__(self, name, value)

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecTlvChainBasic:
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
        f_header_flags = raw[0]
        cursor.advance(1)
        f_extensions = []
        for _ in range(8):
            if cursor.remaining() == 0:
                break
            f_extensions.append(CodecTlvEntry.decode(cursor))
        if cursor.remaining() > 0:
            raise TooManyElements()
        return cls(
            header_flags=f_header_flags,
            extensions=f_extensions,
        )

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
