// SCE-MAP: codec_fixed_sync:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_fixed_sync

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink

/// The elements a value of [CodecFixedSync] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecFixedSync.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecFixedSyncSource

// docs/adr/0100 §3: every field of the frame is one its document fixes, so
// the value presents no element and holds no property. It is the plain class
// a codec of no field is, and every instance of it is the one value of the
// codec, as two values of a data class that hold the same are one.
class CodecFixedSync : CodecFixedSyncSource {
    override fun equals(other: Any?): Boolean = other is CodecFixedSync

    override fun hashCode(): Int = 0

    override fun toString(): String = "CodecFixedSync()"

    /// RFC §synth-5-B encode-side primary: write `self` into the
    /// caller-owned `w` sink. Returns `null` on success;
    /// `CodecError.BufferOverflow` from a bounded sink when the
    /// destination has insufficient remaining capacity; growable
    /// sinks (e.g. `MutableListSink`) are effectively infallible.
    fun encode(w: SceSink): CodecError? {
        // docs/adr/0081 step 4: the encode over any source, which derives
        // every element the value does not present. It is handed the flag
        // inputs the value does not say; one the value says is read off it,
        // and what a caller hands this `encode` for it is held to that
        // (docs/adr/0065 §6 R4a).
        return encodeSource(this, w)
    }

    /// Heap-backed convenience facade. Runs `encode` over a
    /// `MutableListSink` and returns the freshly-encoded ByteArray.
    /// Callers targeting zero-alloc hot paths should call `encode`
    /// directly against a caller-owned sink (e.g. `ByteArraySink`).
    fun encodeToByteArray(): ByteArray {
        val _list = mutableListOf<Byte>()
        encode(MutableListSink(_list))
        return _list.toByteArray()
    }

    companion object {
        /// Write any source of [CodecFixedSync] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It refuses no value: it answers `null`, or
        /// [CodecError.BufferOverflow] from a bounded sink with no room left.
        @Suppress("UNUSED_PARAMETER")
        fun encodeSource(src: CodecFixedSyncSource, w: SceSink): CodecError? {
            val _d_sync = 0xA55Au.toUShort()
            val _d_mode = 0x2u.toUByte()
            w.writeU8((_d_sync.toInt() ushr 8 and 0xFF).toByte())?.let { return it }
            w.writeU8((_d_sync.toInt() and 0xFF).toByte())?.let { return it }
            w.writeU8(_d_mode.toByte())?.let { return it }
            return null
        }

        /// Decode the next frame from `cursor`. On success the cursor
        /// advances past the consumed bytes and the value is `Decoded.Ok`;
        /// a refused frame is `Decoded.Refused` with the kind that refused
        /// it (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
        /// the cursor's tail is shorter than the frame (RFC
        /// §synth-5-B), which the caller resumes after appending
        /// bytes, and another kind for a frame no more bytes make whole.
        fun decode(cursor: SceCursor): Decoded<CodecFixedSync> {
            val raw = cursor.peekSlice(3) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
            val sync = (((raw[0].toInt() and 0xFF) shl 8) or (raw[1].toInt() and 0xFF)).toUShort()
            if (sync.toULong() != 0xA55AuL) return Decoded.Refused(CodecError.FixedValueMismatch)
            val mode = raw[2].toUByte()
            if (mode.toULong() != 0x2uL) return Decoded.Refused(CodecError.FixedValueMismatch)
            if (!cursor.advance(3)) return Decoded.Refused(CodecError.NeedMoreBytes)
            // Construct in the `return` (no intermediate local) so a field
            // literally named `value` cannot shadow a result-struct local.
            return Decoded.Ok(
                CodecFixedSync(
                )
            )
        }
    }
}
