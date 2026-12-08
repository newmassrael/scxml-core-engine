# SCE-MAP: codec_fixed_sync:15 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
# Runtime: none
# Do not edit — regenerate from the source SCXML file.

from __future__ import annotations

from sce_forge_runtime.codec import BytearraySink, CodecError, FixedValueMismatch, NeedMoreBytes, SceCursor, SceSink

from dataclasses import dataclass
from typing import Optional, Protocol


class CodecFixedSyncSource(Protocol):
    """The elements a value of :class:`CodecFixedSync` presents, which its encode
    reads (docs/adr/0081 §2): any object that presents them is a source of it.
    The encode derives every other element of the frame."""


def encode_source(src: CodecFixedSyncSource, w: SceSink) -> None:
    """Write any source of :class:`CodecFixedSync` into ``w``, each element read
    off ``src`` and written where the codec's encode plan lays it out
    (docs/adr/0081). It refuses no value; a bounded sink raises
    :class:`BufferOverflow` where it has no room left."""
    _d_sync = 0xA55A
    _d_mode = 0x2
    w.write_u8((_d_sync >> 8) & 0xFF)
    w.write_u8(_d_sync & 0xFF)
    w.write_u8(_d_mode & 0xFF)


@dataclass
class CodecFixedSync:

    @classmethod
    def decode(cls, cursor: SceCursor) -> CodecFixedSync:
        """Decode the next frame from ``cursor``; on success the cursor
        advances past the consumed bytes. A frame the codec refuses raises
        the ``CodecError`` subclass that names the refusal (docs/adr/0099,
        amendment of 2026-11-16): ``NeedMoreBytes`` when the cursor's tail
        is shorter than the frame (RFC §synth-5-B), which the
        caller resumes after appending bytes, and for a frame no more bytes
        make whole ``VleWidthOverflow``, ``InvalidUtf8``,
        ``UndeclaredEnumValue``, or a length or a count past its bound
        (``LengthOutOfRange``, ``TooManyElements``, docs/adr/0077). A frame
        that holds another value than one its document fixes raises
        ``FixedValueMismatch`` (docs/adr/0100 §3)."""
        raw = cursor.peek_slice(3)
        f_sync = (raw[0] << 8) | raw[1]
        if f_sync != 0xA55A:
            raise FixedValueMismatch()
        f_mode = raw[2]
        if f_mode != 0x2:
            raise FixedValueMismatch()
        value = cls(
        )
        cursor.advance(3)
        return value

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
