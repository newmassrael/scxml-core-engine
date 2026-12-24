// SCE-MAP: codec_tlv_chain_present_if_basic:37 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.codec_tlv_chain_present_if_basic

import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_tlv_entry.*
import kotlin.jvm.JvmInline

/// The `entries` element of [CodecTlvChainPresentIfBasic], 0 to 4 entries, held to that bound where a
/// value of it is made (docs/adr/0065 §6 R2, docs/adr/0081 §2): its constructor is
/// private and [of] makes a value only of entries within the bound, which it
/// copies, so no list it was made of can grow it past its bound after.
@JvmInline
value class CodecTlvChainPresentIfBasicEntriesList private constructor(val entries: List<CodecTlvEntrySource>) : com.sce.forge.runtime.Counted {
    /// How many entries the list holds, the count a frame writes of it.
    override val size: Int
        get() = entries.size

    companion object {
        /// The most entries a value holds.
        const val MOST: Int = 4

        /// `entries` as a value of the bound, or `null` where they lie outside it.
        fun of(entries: List<CodecTlvEntrySource>): CodecTlvChainPresentIfBasicEntriesList? =
            if (entries.size <= MOST) CodecTlvChainPresentIfBasicEntriesList(entries.toList()) else null

        /// No entry: what a value made by default holds.
        fun fewest(): CodecTlvChainPresentIfBasicEntriesList = CodecTlvChainPresentIfBasicEntriesList(emptyList())
    }
}

/// The elements a value of [CodecTlvChainPresentIfBasic] presents, which its encode reads
/// (docs/adr/0081 §2): any object that presents them is a source of it, which
/// [CodecTlvChainPresentIfBasic.encodeSource] writes. The encode derives every other element
/// of the frame.
interface CodecTlvChainPresentIfBasicSource {
    val carrier: UByte
    val entries: CodecTlvChainPresentIfBasicEntriesList?
}

// Default-valued primary constructor: the generated procedure_l2 code
// holds codec instances as owned members and initializes them with
// `CodecTlvChainPresentIfBasic()` before any encode()/decode() call. Each default
// is a value of that field's own type, which decode() then fills in on
// success — the carrier's zero for a number, and for an enum the first
// variant its document declares, since a closed set does not hold a
// value it never declared.
data class CodecTlvChainPresentIfBasic(
    override var carrier: UByte = 0.toUByte(),
    override var entries: CodecTlvChainPresentIfBasicEntriesList? = null
) : CodecTlvChainPresentIfBasicSource {
    // RFC §synth-5-B flags primitive: per-bit-range accessors over
    // the carrier field. Single-bit (width=1) reads as Boolean; multi-
    // bit (width>=2) reads as the smallest unsigned Kotlin type that
    // fits (UByte / UShort / UInt / ULong). UByte/UShort widen through
    // `.toInt()` and UInt/ULong through `.toLong()` for the bitwise
    // ops; the result narrows back via the carrier's `toU*` ctor.
    fun hasChain(): Boolean = (this.carrier.toInt() and 0x01) != 0

    fun setHasChain(v: Boolean) {
        this.carrier = if (v) {
            (this.carrier.toInt() or 0x01).toUByte()
        } else {
            (this.carrier.toInt() and 0x01.inv()).toUByte()
        }
    }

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
        /// Write any source of [CodecTlvChainPresentIfBasic] into `w`: each element read once off
        /// `src` and written where the codec's encode plan lays it out
        /// (docs/adr/0081). It refuses no value: it answers `null`, or
        /// [CodecError.BufferOverflow] from a bounded sink with no room left.
        fun encodeSource(src: CodecTlvChainPresentIfBasicSource, w: SceSink): CodecError? {
            val _e_carrier = src.carrier
            val _e_entries = src.entries
            var _u_carrier = _e_carrier.toUInt()
            _u_carrier = (_u_carrier and 0x1u.inv()) or (if (_e_entries != null) 0x1u else 0x0u)
            val _c_carrier = _u_carrier.toUByte()
            w.writeU8(_c_carrier.toByte())?.let { return it }
            if (_e_entries != null) {
                for (_entry in _e_entries.entries) {
                    CodecTlvEntry.encodeSource(_entry, w)?.let { return it }
                }
            }
            return null
        }

        /// Whether the frame [encodeSource] writes for `src` ends with a read to the
        /// end of the frame, which a codec that holds the value before another
        /// read refuses (docs/adr/0102, amendment of 2026-12-22).
        fun readsToEnd(src: CodecTlvChainPresentIfBasicSource): Boolean {
            val _r_entries = src.entries
            return _r_entries != null
        }

        /// Decode the next frame from `cursor`. On success the cursor
        /// advances past the consumed bytes and the value is `Decoded.Ok`;
        /// a refused frame is `Decoded.Refused` with the kind that refused
        /// it (docs/adr/0099, amendment of 2026-11-16): `NeedMoreBytes` when
        /// the cursor's tail is shorter than the frame (RFC
        /// §synth-5-B), which the caller resumes after appending
        /// bytes, and another kind for a frame no more bytes make whole.
        fun decode(cursor: SceCursor): Decoded<CodecTlvChainPresentIfBasic> {
            // Streaming cursor decode (SSOT selection: `needs_streaming`).
            // The positional `raw[byte_off]` path is valid only when every
            // field's absolute offset is fixed at codegen time; this branch
            // handles every codec where it is not — present-if-gated fields
            // (runtime presence), VLE / repeat / TLV-chain / embed fields
            // (runtime width), string fields (UTF-8 decode), and a fixed
            // field after a variable-length payload (offset depends on the
            // payload length). Each field reads its own bytes from the
            // cursor and advances past what it consumed. Per-field
            // `is_repeat` / `is_tlv_chain` / `is_embed` route to their
            // dedicated helpers; every other field flows through
            // `present_if_decode_stmt`.
            val carrier = run {
                val raw = cursor.peekSlice(1) ?: return Decoded.Refused(CodecError.NeedMoreBytes)
                val _v = raw[0].toUByte()
                if (!cursor.advance(1)) return Decoded.Refused(CodecError.NeedMoreBytes)
                _v
            }
            val entries: MutableList<CodecTlvEntry>? = if ((carrier.toInt() and 0x01) != 0) {
            mutableListOf<CodecTlvEntry>().also {
                for (_i in 0 until 4) {
                    if (cursor.remaining() == 0) break
                    it.add(CodecTlvEntry.decode(cursor).valueOr { _refused -> return _refused })
                }
                if (cursor.remaining() > 0) { return Decoded.Refused(CodecError.TooManyElements) }
            }
        } else {
            null
        }
            return Decoded.Ok(
                CodecTlvChainPresentIfBasic(
                    carrier = carrier,
                    entries = entries?.let { CodecTlvChainPresentIfBasicEntriesList.of(it) ?: return Decoded.Refused(CodecError.TooManyElements) }
                )
            )
        }
    }
}
