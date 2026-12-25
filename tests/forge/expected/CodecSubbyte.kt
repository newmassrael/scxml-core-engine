// SCE-MAP: codec_subbyte:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_subbyte

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink

/// The elements a value of [CodecSubbyte] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecSubbyte.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecSubbyteSource {
    val priority: UByte
    val channel: UByte
    val direction: UByte
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecSubbyte()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecSubbyte(
    override var priority: UByte = 0.toUByte(),
    override var channel: UByte = 0.toUByte(),
    override var direction: UByte = 0.toUByte()
) : CodecSubbyteSource {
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
    /// `MutableListSink` and returns the freshly-encoded ByteArray, or
    /// `null` when `encode` refuses the value before its first byte: a
    /// gated field and the `sce:present-if` that gates it contradict each
    /// other (`CodecError.PresentIfMismatch`), or a byte string, text or
    /// list lies outside its bound (`CodecError.LengthOutOfRange`,
    /// `CodecError.TooManyElements`). Callers that need the reason, and
    /// zero-alloc hot paths, call `encode` directly against a caller-owned
    /// sink (e.g. `ByteArraySink`).
    fun encodeToByteArray(): ByteArray? {
        val _list = mutableListOf<Byte>()
        if (encode(MutableListSink(_list)) != null) return null
        return _list.toByteArray()
    }

    companion object {
        /// Write any source of [CodecSubbyte] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It answers
        /// [CodecError.ValueOutOfRange] for a value no frame carries,
        /// before it writes a byte to `w`; otherwise `null`, or [CodecError.BufferOverflow]
        /// from a bounded sink with no room left.
        fun encodeSource(src: CodecSubbyteSource, w: SceSink): CodecError? {
            val _e_priority = src.priority
            val _e_channel = src.channel
            val _e_direction = src.direction
            if (_e_priority > 7u) {
                return CodecError.ValueOutOfRange
            }
            if (_e_channel > 7u) {
                return CodecError.ValueOutOfRange
            }
            if (_e_direction > 3u) {
                return CodecError.ValueOutOfRange
            }
            w.writeU8(((_e_priority.toInt() and 0x07 shl 5) or (_e_channel.toInt() and 0x07 shl 2) or (_e_direction.toInt() and 0x03 shl 0)).toByte())?.let { return it }
            return null
        }

        /// Decode the next frame from `cursor`. On success the cursor
        /// advances past the consumed bytes and the value is `Decoded.Ok`;
        /// a refused frame is `Decoded.Refused` with the kind that refused
        /// it (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
        /// the cursor's tail is shorter than the frame (RFC
        /// §synth-5-B), which the caller resumes after appending
        /// bytes, and another kind for a frame no more bytes make whole.
        fun decode(cursor: SceCursor): Decoded<CodecSubbyte> {
            val raw = cursor.peekSlice(1) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
            val priority = ((raw[0].toInt() ushr 5) and 0x07).toUByte()
            val channel = ((raw[0].toInt() ushr 2) and 0x07).toUByte()
            val direction = ((raw[0].toInt() ushr 0) and 0x03).toUByte()
            if (!cursor.advance(1)) return Decoded.Refused(CodecError.NeedMoreBytes)
            // Construct in the `return` (no intermediate local) so a field
            // literally named `value` cannot shadow a result-struct local.
            return Decoded.Ok(
                CodecSubbyte(
                    priority = priority,
                    channel = channel,
                    direction = direction
                )
            )
        }
    }
}
