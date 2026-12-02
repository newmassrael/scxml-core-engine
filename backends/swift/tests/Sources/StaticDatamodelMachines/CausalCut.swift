// SCE-GENERATED — DO NOT EDIT
// source-hash: 8d9da962028ececfaac0647a8d2e7567205f2c75fc2909b67119f5545a9b7f34
// source: sce:std/mesh/causal_cut.scxml
// SCE-MAP: causal_cut.scxml:39 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `CausalCut`, a file of the
// module that calls it: a call is qualified by the enum
// (`CausalCut.causalCut(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CausalCut_8d9da962028ececf {}

public enum CausalCut {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x8d9da962028ececf

    public static func causalCut(_ members: UInt32, _ known: [CausalKnownPayload]) -> [CausalEntryPayload] {
        var holders: [EnvelopeIdPayload] = []
        holders.reserveCapacity(64)
        var named: [EnvelopeIdPayload] = []
        named.reserveCapacity(64)
        var firstHi: UInt64 = 0
        var firstLo: UInt64 = 0
        var found: Bool = false
        for mark in known {
            found = false
            for holder in holders {
                if holder.hi == mark.holderHi && holder.lo == mark.holderLo {
                    found = true
                }
            }
            if !found {
                if holders.count == 0 {
                    firstHi = mark.holderHi
                    firstLo = mark.holderLo
                }
                let member: EnvelopeIdPayload = EnvelopeIdPayload(hi: mark.holderHi, lo: mark.holderLo)
                holders.append(member)
            }
            if mark.holderHi == firstHi && mark.holderLo == firstLo {
                found = false
                for told in named {
                    if told.hi == mark.hi && told.lo == mark.lo {
                        found = true
                    }
                }
                if !found {
                    let column: EnvelopeIdPayload = EnvelopeIdPayload(hi: mark.hi, lo: mark.lo)
                    named.append(column)
                }
            }
        }
        var out: [CausalEntryPayload] = []
        out.reserveCapacity(64)
        if UInt32(truncatingIfNeeded: holders.count) >= members {
            var listed: [EnvelopeIdPayload] = []
            listed.reserveCapacity(64)
            var fresh: Bool = false
            var low: UInt64 = 0
            for author in known {
                fresh = false
                for candidate in named {
                    if candidate.hi == author.hi && candidate.lo == author.lo {
                        fresh = true
                    }
                }
                if fresh {
                    for seen in listed {
                        if seen.hi == author.hi && seen.lo == author.lo {
                            fresh = false
                        }
                    }
                }
                if fresh {
                    let judged: EnvelopeIdPayload = EnvelopeIdPayload(hi: author.hi, lo: author.lo)
                    listed.append(judged)
                    low = author.seq
                    var naming: [EnvelopeIdPayload] = []
                    naming.reserveCapacity(64)
                    for entry in known {
                        if entry.hi == author.hi && entry.lo == author.lo {
                            if entry.seq < low {
                                low = entry.seq
                            }
                            found = false
                            for namer in naming {
                                if namer.hi == entry.holderHi && namer.lo == entry.holderLo {
                                    found = true
                                }
                            }
                            if !found {
                                let signer: EnvelopeIdPayload = EnvelopeIdPayload(hi: entry.holderHi, lo: entry.holderLo)
                                naming.append(signer)
                            }
                        }
                    }
                    if naming.count == holders.count && low > 0 {
                        let stable: CausalEntryPayload = CausalEntryPayload(hi: author.hi, lo: author.lo, seq: low)
                        out.append(stable)
                    }
                }
            }
        }
        return out
    }
}
