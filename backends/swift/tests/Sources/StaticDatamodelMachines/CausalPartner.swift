// SCE-GENERATED — DO NOT EDIT
// source-hash: 0248a7817928b28b35477d7350bb2c61a9d65f343f4a93c30db1f3644eccd919
// source: sce:std/mesh/causal_partner.scxml
// SCE-MAP: causal_partner.scxml:33 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `CausalPartner`, a file of the
// module that calls it: a call is qualified by the enum
// (`CausalPartner.causalPartner(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CausalPartner_0248a7817928b28b {}

public enum CausalPartner {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x0248a7817928b28b

    public static func causalPartner(_ members: [EnvelopeIdPayload], _ own: EnvelopeIdPayload, _ last: EnvelopeIdPayload) -> [EnvelopeIdPayload] {
        var hasAfter: Bool = false
        var afterHi: UInt64 = 0
        var afterLo: UInt64 = 0
        var hasLeast: Bool = false
        var leastHi: UInt64 = 0
        var leastLo: UInt64 = 0
        for member in members {
            if member.hi != own.hi || member.lo != own.lo {
                if !hasLeast || member.hi < leastHi || member.hi == leastHi && member.lo < leastLo {
                    leastHi = member.hi
                    leastLo = member.lo
                    hasLeast = true
                }
                if (member.hi > last.hi || member.hi == last.hi && member.lo > last.lo) && (!hasAfter || member.hi < afterHi || member.hi == afterHi && member.lo < afterLo) {
                    afterHi = member.hi
                    afterLo = member.lo
                    hasAfter = true
                }
            }
        }
        var out: [EnvelopeIdPayload] = []
        out.reserveCapacity(1)
        if hasAfter {
            let next: EnvelopeIdPayload = EnvelopeIdPayload(hi: afterHi, lo: afterLo)
            out.append(next)
        } else {
            if hasLeast {
                let first: EnvelopeIdPayload = EnvelopeIdPayload(hi: leastHi, lo: leastLo)
                out.append(first)
            }
        }
        return out
    }
}
