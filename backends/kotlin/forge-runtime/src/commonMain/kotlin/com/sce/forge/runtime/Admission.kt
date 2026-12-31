// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Admission of a chain's entries (docs/adr/0229).
//
// A chain that states which entries it admits (docs/adr/0173 decision 5,
// docs/adr/0199) is judged by a participant's read, entry by entry as the read
// reaches it, by the admission set the read names; an observer's read judges
// nothing. The read is a participant's where its cursor holds an admission
// ([SceCursor.admission]), which a codec's `decodeAdmitting` sets for the one
// read. Each chain's rules are a value of its codec's companion ([ChainRules]),
// each set a value of the companion of the codec whose document names it
// ([AdmissionSet]), and one function judges every entry ([chainAdmit]), as the
// C runtime's `sce_forge_chain_admit` and the Rust runtime's
// `ChainAdmit::admit` do. A Kotlin codec keeps every identity a chain knows
// under a build feature in every build, as it keeps every arm (docs/adr/0072).

package com.sce.forge.runtime

/// Why an entry is refused (docs/adr/0199, D5). Mirrors `sce_forge_refusal_t`
/// of C.
enum class Refusal {
    /// An identity the chain does not know, marked mandatory, where the set
    /// refuses such an entry.
    UnknownMandatory,

    /// The value the chain reserves of its carrier, where the set refuses it,
    /// or leaves it to the chain and the chain does (D2).
    Reserved,

    /// A second entry of a known identity whose repeat the chain refuses.
    Repeated,

    /// A known identity's body its codec refuses (D4); the codec's kind is the
    /// refused entry's [RefusedEntry.bodyError].
    MalformedBody,

    /// The bytes a known identity's body leaves unread, where the set refuses
    /// them.
    UnreadBody,
}

/// What a set says of an entry whose carrier holds the value its chain reserves
/// (docs/adr/0199, D2). Mirrors `sce_forge_reserved_rule_t` of C.
enum class ReservedRule {
    /// The entry is judged as if its chain reserved nothing.
    Read,

    /// The entry refuses the frame.
    Refuse,

    /// The entry does what the chain's own document says of it: it refuses the
    /// frame where the chain states `reserved="refuse"`, and is judged as if
    /// nothing were reserved where it does not. The rule of the set of the
    /// document's own rules, and of no set a document names.
    AsStated,
}

/// The read of a known identity's body from a cursor over the bytes of its
/// entry after the identifier carrier (D4): the kind its codec refused the
/// body with, `null` where it read it, the cursor left where it stopped.
fun interface BodyRead {
    fun read(cursor: SceCursor): CodecError?
}

/// The chain of a codec, by the codec's name and the chain's field (D6).
data class ChainSite(val codec: String, val field: String)

/// One identity a chain knows, whole, its mark among its bits
/// (docs/adr/0199, amendment of 2026-12-10): whether a second entry of it
/// refuses the frame, and the read of its body where a codec of the document
/// reads it (`null` where none does).
class KnownIdentity(val id: ULong, val refuseRepeat: Boolean, val body: BodyRead?)

/// The rules of one chain: the identities it knows, ascending; the range of
/// the carrier an identity is read off, the bit that marks an entry mandatory,
/// the reserved value where the chain reserves one ([reservedMask] zero where
/// it does not) and whether the chain's own document refuses it
/// ([refuseReserved]), and the byte a body starts at.
class ChainRules(
    val site: ChainSite,
    val known: List<KnownIdentity>,
    val idShift: Int,
    val idMask: ULong,
    val mandatoryMask: ULong,
    val reservedMask: ULong,
    val reservedBits: ULong,
    val bodyAt: Int,
    val refuseReserved: Boolean = false,
)

/// A known identity whose body an admission set reads by a codec of its own
/// (docs/adr/0199, amendment of 2026-12-10).
class SetBody(val site: ChainSite, val id: ULong, val codec: String, val read: BodyRead)

/// A set of rules a read judges the chains it reads by (D1).
class AdmissionSet(
    val refuseUnknownMandatory: Boolean,
    val reserved: ReservedRule,
    val refuseUnreadBody: Boolean,
    val bodies: List<SetBody>,
) {
    companion object {
        /// The rules every document states where it names no set: an unknown
        /// mandatory entry refused, the reserved value as each chain states it,
        /// a body's unread bytes read past.
        val DOCUMENT: AdmissionSet = AdmissionSet(
            refuseUnknownMandatory = true,
            reserved = ReservedRule.AsStated,
            refuseUnreadBody = false,
            bodies = emptyList(),
        )
    }
}

/// The entry an admission refused: its chain, its place among the chain's
/// entries, counted from zero, its identity, whole, whether it was marked
/// mandatory, why, and the kind its body's codec refused with where that is
/// why.
data class RefusedEntry(
    val site: ChainSite,
    val entry: Int,
    val identity: ULong,
    val mandatory: Boolean,
    val why: Refusal,
    val bodyError: CodecError?,
)

/// A participant's read: the set it judges by, the document's rules where it
/// is handed none, and the entry it refused once it refused one.
class Admission(set: AdmissionSet?) {
    /// The set the read judges by.
    val set: AdmissionSet = set ?: AdmissionSet.DOCUMENT

    /// The entry the read refused, `null` while it refused none.
    var refused: RefusedEntry? = null
        private set

    internal fun refuse(entry: RefusedEntry) {
        refused = entry
    }
}

/// What a participant's read answers (docs/adr/0229): what the decode
/// answered, `Decoded.Refused(CodecError.ChainEntryRefused)` where the set
/// refused an entry, and that entry.
data class Admitted<out T>(val decoded: Decoded<T>, val refused: RefusedEntry?)

/// The walk of one chain as its admission judges it: the place of the entry
/// it reads next, counted from zero, and the known identities it has read, a
/// bit for each place of [ChainRules.known].
class ChainWalk {
    var place: Int = 0
        internal set

    var seen: ULong = 0uL
        internal set
}

/// The identity, whole, of the entry whose identifier carrier is `carrier`.
fun chainIdentity(rules: ChainRules, carrier: ULong): ULong =
    if (rules.idShift >= 64) 0uL else (carrier shr rules.idShift) and rules.idMask

/// Whether the chain knows the identity `id` (D3).
fun chainKnows(rules: ChainRules, id: ULong): Boolean = rules.known.any { it.id == id }

/// Whether `set` refuses the entry whose identifier carrier is `carrier` for
/// the value the chain `rules` states reserves (docs/adr/0199, D2).
internal fun chainRefusesReserved(set: AdmissionSet, rules: ChainRules, carrier: ULong): Boolean {
    val refuses = when (set.reserved) {
        ReservedRule.Read -> false
        ReservedRule.Refuse -> true
        ReservedRule.AsStated -> rules.refuseReserved
    }
    return refuses && rules.reservedMask != 0uL &&
        (carrier and rules.reservedMask) == rules.reservedBits
}

/// Judges the entry of the chain `rules` states whose identifier carrier is
/// `carrier`, whose bytes are `entry` and which is the entry the walk `walk`
/// reads next, by the set of `admission`, the walk holding the known
/// identities the chain has read before it, which this notes, and moving to
/// the next place. The order is fixed (docs/adr/0199, D5): the reserved value,
/// where the set refuses it or leaves it to the chain and the chain does,
/// whatever the entry's mark; then the identity,
/// whole, a known one by its repeat and then its body, read by the codec the
/// set names for it, else the document's, an unknown one by its mark where the
/// set refuses such an entry. A body's codec that refuses for the capacity a
/// deployment gives its value (docs/adr/0077 §7) refuses no entry. Answers
/// `null`, or [CodecError.ChainEntryRefused] with the entry recorded in the
/// admission.
fun chainAdmit(
    admission: Admission,
    rules: ChainRules,
    carrier: ULong,
    entry: ByteArray,
    walk: ChainWalk,
): CodecError? {
    val set = admission.set
    val place = walk.place
    walk.place = place + 1
    val id = chainIdentity(rules, carrier)
    val at = rules.known.indexOfFirst { it.id == id }
    var why: Refusal? = null
    var bodyError: CodecError? = null
    if (chainRefusesReserved(set, rules, carrier)) {
        why = Refusal.Reserved
    } else if (at < 0) {
        if ((carrier and rules.mandatoryMask) != 0uL && set.refuseUnknownMandatory) {
            why = Refusal.UnknownMandatory
        }
    } else {
        val bit = 1uL shl at
        val again = (walk.seen and bit) != 0uL
        walk.seen = walk.seen or bit
        val known = rules.known[at]
        if (again && known.refuseRepeat) {
            why = Refusal.Repeated
        } else {
            val read = set.bodies.firstOrNull { it.id == id && it.site == rules.site }?.read ?: known.body
            if (read != null) {
                val from = minOf(rules.bodyAt, entry.size)
                val cursor = SceCursor(entry.copyOfRange(from, entry.size))
                val error = read.read(cursor)
                if (error != null && error != CodecError.CapacityExceeded) {
                    why = Refusal.MalformedBody
                    bodyError = error
                } else if (set.refuseUnreadBody && cursor.remaining() != 0) {
                    why = Refusal.UnreadBody
                }
            }
        }
    }
    if (why == null) return null
    admission.refuse(
        RefusedEntry(
            site = rules.site,
            entry = place,
            identity = id,
            mandatory = (carrier and rules.mandatoryMask) != 0uL,
            why = why,
            bodyError = bodyError,
        ),
    )
    return CodecError.ChainEntryRefused
}

/// Judges the entry of the chain `rules` states that the read of `cursor` has
/// just read, from the byte `from` of the cursor's frame to where it stands,
/// whose identifier carrier is `carrier` and which is the entry `walk` reads
/// next ([chainAdmit]), where the read is a participant's. An observer's read,
/// whose cursor holds no admission, judges nothing and answers `null`. Each
/// chain that states which entries it admits calls it after each entry its
/// walk reads (docs/adr/0229).
fun cursorAdmit(cursor: SceCursor, rules: ChainRules, carrier: ULong, from: Int, walk: ChainWalk): CodecError? {
    val admission = cursor.admission ?: return null
    return chainAdmit(admission, rules, carrier, cursor.since(from), walk)
}
