// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Admission of a chain's entries (docs/adr/0229).
//
// A chain that states which entries it admits (docs/adr/0173 decision 5, docs/adr/0199) is judged by
// a participant's read, entry by entry as the read reaches it, by the admission set the read names;
// an observer's read judges nothing. The read is a participant's where its cursor holds an admission
// (`SceCursor.admission`), which a codec's `decodeAdmitting` sets for the one read. Each chain's
// rules are a static member of its codec (`ChainRules`), each set a static member of the codec whose
// document names it (`AdmissionSet`), and one function judges every entry (`chainAdmit`), as the C
// runtime's `sce_forge_chain_admit` and the Rust runtime's `ChainAdmit::admit` do. A Swift codec
// knows an identity a chain knows under a build feature unless the build sets the feature's
// condition off, as it builds an arm (docs/adr/0072, amendment of 2026-11-16).

import Synchronization

/// Why an entry is refused (docs/adr/0199, D5). Mirrors `sce_forge_refusal_t` of C.
public enum Refusal: Equatable, Hashable, Sendable {
    /// An identity the chain does not know, marked mandatory, where the set refuses such an entry.
    case unknownMandatory
    /// The value the chain reserves of its carrier, where the set refuses it, or leaves it to the
    /// chain and the chain does (D2).
    case reserved
    /// A second entry of a known identity whose repeat the chain refuses.
    case repeated
    /// A known identity's body its codec refuses (D4); the codec's kind is the refused entry's
    /// `bodyError`.
    case malformedBody
    /// The bytes a known identity's body leaves unread, where the set refuses them.
    case unreadBody
}

/// What a set says of an entry whose carrier holds the value its chain reserves (docs/adr/0199, D2).
/// Mirrors `sce_forge_reserved_rule_t` of C.
public enum ReservedRule: Equatable, Hashable, Sendable {
    /// The entry is judged as if its chain reserved nothing.
    case read
    /// The entry refuses the frame.
    case refuse
    /// The entry does what the chain's own document says of it: it refuses the frame where the chain
    /// states `reserved="refuse"`, and is judged as if nothing were reserved where it does not. The
    /// rule of the set of the document's own rules, and of no set a document names.
    case asStated
}

/// The read of a known identity's body from a cursor over the bytes of its entry after the
/// identifier carrier (D4): it throws the kind its codec refused the body with, and leaves the
/// cursor where it stopped.
public typealias BodyRead = @Sendable (inout SceCursor) throws(CodecError) -> Void

/// The chain of a codec, by the codec's name and the chain's field (D6).
public struct ChainSite: Equatable, Hashable, Sendable {
    /// The codec's name, as its document states it.
    public let codec: String
    /// The chain's field.
    public let field: String

    public init(_ codec: String, _ field: String) {
        self.codec = codec
        self.field = field
    }
}

/// One identity a chain knows, whole, its mark among its bits (docs/adr/0199, amendment of
/// 2026-12-10): whether a second entry of it refuses the frame, and the read of its body where a
/// codec of the document reads it (`nil` where none does).
public struct KnownIdentity: Sendable {
    public let id: UInt64
    public let refuseRepeat: Bool
    public let body: BodyRead?

    public init(id: UInt64, refuseRepeat: Bool, body: BodyRead?) {
        self.id = id
        self.refuseRepeat = refuseRepeat
        self.body = body
    }
}

/// The rules of one chain: the identities it knows, ascending; the range of the carrier an
/// identity is read off, the bit that marks an entry mandatory, the reserved value where the chain
/// reserves one (`reservedMask` zero where it does not) and whether the chain's own document refuses
/// it (`refuseReserved`), and the byte a body starts at.
public struct ChainRules: Sendable {
    public let site: ChainSite
    public let known: [KnownIdentity]
    public let idShift: Int
    public let idMask: UInt64
    public let mandatoryMask: UInt64
    public let reservedMask: UInt64
    public let reservedBits: UInt64
    public let bodyAt: Int
    public let refuseReserved: Bool

    public init(
        site: ChainSite, known: [KnownIdentity], idShift: Int, idMask: UInt64, mandatoryMask: UInt64,
        reservedMask: UInt64, reservedBits: UInt64, bodyAt: Int, refuseReserved: Bool = false
    ) {
        self.site = site
        self.known = known
        self.idShift = idShift
        self.idMask = idMask
        self.mandatoryMask = mandatoryMask
        self.reservedMask = reservedMask
        self.reservedBits = reservedBits
        self.bodyAt = bodyAt
        self.refuseReserved = refuseReserved
    }
}

/// A known identity whose body an admission set reads by a codec of its own (docs/adr/0199,
/// amendment of 2026-12-10).
public struct SetBody: Sendable {
    public let site: ChainSite
    public let id: UInt64
    /// The name of the codec that reads the body, as its document states it.
    public let codec: String
    public let read: BodyRead

    public init(site: ChainSite, id: UInt64, codec: String, read: @escaping BodyRead) {
        self.site = site
        self.id = id
        self.codec = codec
        self.read = read
    }
}

/// A set of rules a read judges the chains it reads by (D1).
public struct AdmissionSet: Sendable {
    public let refuseUnknownMandatory: Bool
    public let reserved: ReservedRule
    public let refuseUnreadBody: Bool
    public let bodies: [SetBody]

    public init(refuseUnknownMandatory: Bool, reserved: ReservedRule, refuseUnreadBody: Bool, bodies: [SetBody]) {
        self.refuseUnknownMandatory = refuseUnknownMandatory
        self.reserved = reserved
        self.refuseUnreadBody = refuseUnreadBody
        self.bodies = bodies
    }

    /// The rules every document states where it names no set: an unknown mandatory entry refused,
    /// the reserved value as each chain states it, a body's unread bytes read past.
    public static let document = AdmissionSet(
        refuseUnknownMandatory: true, reserved: .asStated, refuseUnreadBody: false, bodies: [])
}

/// The entry an admission refused: its chain, its place among the chain's entries, counted from
/// zero, its identity, whole, whether it was marked mandatory, why, and the kind its body's codec
/// refused with where that is why.
public struct RefusedEntry: Equatable, Sendable {
    public let site: ChainSite
    public let entry: Int
    public let identity: UInt64
    public let mandatory: Bool
    public let why: Refusal
    public let bodyError: CodecError?
}

/// A participant's read: the set it judges by, the document's rules where it is handed none, and
/// the entry it refused once it refused one. Every copy of the read's cursor holds the one
/// admission, so the entry a read of a copy refused is the read's, whichever copy the decode
/// discarded when it threw.
public final class Admission: Sendable {
    /// The set the read judges by.
    public let set: AdmissionSet
    private let refusal = Mutex<RefusedEntry?>(nil)

    public init(_ set: AdmissionSet?) {
        self.set = set ?? .document
    }

    /// The entry the read refused, `nil` while it refused none.
    public var refused: RefusedEntry? {
        refusal.withLock { $0 }
    }

    func refuse(_ entry: RefusedEntry) {
        refusal.withLock { $0 = entry }
    }
}

/// The walk of one chain as its admission judges it: the place of the entry it reads next, counted
/// from zero, and the known identities it has read, a bit for each place of `ChainRules.known`.
public struct ChainWalk: Sendable {
    public internal(set) var place: Int = 0
    public internal(set) var seen: UInt64 = 0

    public init() {}
}

/// The identity, whole, of the entry whose identifier carrier is `carrier`.
public func chainIdentity(_ rules: ChainRules, _ carrier: UInt64) -> UInt64 {
    rules.idShift >= 64 ? 0 : (carrier >> UInt64(rules.idShift)) & rules.idMask
}

/// Whether the chain knows the identity `id` (D3).
public func chainKnows(_ rules: ChainRules, _ id: UInt64) -> Bool {
    rules.known.contains { $0.id == id }
}

/// Whether `set` refuses the entry whose identifier carrier is `carrier` for the value the chain
/// `rules` states reserves (docs/adr/0199, D2).
func chainRefusesReserved(_ set: AdmissionSet, _ rules: ChainRules, _ carrier: UInt64) -> Bool {
    let refuses =
        switch set.reserved {
        case .read: false
        case .refuse: true
        case .asStated: rules.refuseReserved
        }
    return refuses && rules.reservedMask != 0 && (carrier & rules.reservedMask) == rules.reservedBits
}

/// Judges the entry of the chain `rules` states whose identifier carrier is `carrier`, whose bytes
/// are `entry` and which is the entry the walk `walk` reads next, by the set of `admission`, the
/// walk holding the known identities the chain has read before it, which this notes, and moving to
/// the next place. The order is fixed (docs/adr/0199, D5): the reserved value, where the set refuses
/// it or leaves it to the chain and the chain does, whatever the entry's mark; then the identity,
/// whole, a known one by its repeat and then its body, read by the codec the set names for it, else
/// the document's, an unknown one by its mark where the set refuses such an entry. A body's codec
/// that refuses for the capacity a deployment gives its value (docs/adr/0077 §7) refuses no entry.
/// Throws `CodecError.chainEntryRefused` with the entry recorded in the admission.
public func chainAdmit(
    _ admission: Admission, _ rules: ChainRules, _ carrier: UInt64, _ entry: [UInt8],
    _ walk: inout ChainWalk
) throws(CodecError) {
    let set = admission.set
    let place = walk.place
    walk.place = place + 1
    let id = chainIdentity(rules, carrier)
    var why: Refusal? = nil
    var bodyError: CodecError? = nil
    if chainRefusesReserved(set, rules, carrier) {
        why = .reserved
    } else if let at = rules.known.firstIndex(where: { $0.id == id }) {
        let bit: UInt64 = 1 << UInt64(at)
        let again = (walk.seen & bit) != 0
        walk.seen |= bit
        let known = rules.known[at]
        if again && known.refuseRepeat {
            why = .repeated
        } else if let read = set.bodies.first(where: { $0.id == id && $0.site == rules.site })?.read ?? known.body {
            var cursor = SceCursor(Array(entry[min(rules.bodyAt, entry.count)...]))
            do throws(CodecError) {
                try read(&cursor)
            } catch {
                if error != .capacityExceeded {
                    why = .malformedBody
                    bodyError = error
                }
            }
            // A body refused for the capacity a deployment gives its value is
            // judged by what it left unread, as one read whole is.
            if why == nil && set.refuseUnreadBody && cursor.remaining != 0 {
                why = .unreadBody
            }
        }
    } else if (carrier & rules.mandatoryMask) != 0 && set.refuseUnknownMandatory {
        why = .unknownMandatory
    }
    guard let why else { return }
    admission.refuse(
        RefusedEntry(
            site: rules.site, entry: place, identity: id, mandatory: (carrier & rules.mandatoryMask) != 0,
            why: why, bodyError: bodyError))
    throw .chainEntryRefused
}

/// Judges the entry of the chain `rules` states that the read of `cursor` has just read, from the
/// byte `from` of the cursor's frame to where it stands, whose identifier carrier is `carrier` and
/// which is the entry `walk` reads next (`chainAdmit`), where the read is a participant's. An
/// observer's read, whose cursor holds no admission, judges nothing. Each chain that states which
/// entries it admits calls it after each entry its walk reads (docs/adr/0229).
public func cursorAdmit(
    _ cursor: SceCursor, _ rules: ChainRules, _ carrier: UInt64, from: Int, _ walk: inout ChainWalk
) throws(CodecError) {
    guard let admission = cursor.admission else { return }
    try chainAdmit(admission, rules, carrier, cursor.since(from), &walk)
}
