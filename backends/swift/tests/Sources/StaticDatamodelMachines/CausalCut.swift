// SCE-GENERATED — DO NOT EDIT
// source-hash: 69b9c77e5caaf527200a15efa21a62891187dbb72663e4cce2d838c4e3c1b151
// source: sce:std/mesh/causal_cut.scxml
// SCE-MAP: causal_cut.scxml:51 :: _forge_body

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
public enum SceDocumentDigest_CausalCut_69b9c77e5caaf527 {}

public enum CausalCut {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x69b9c77e5caaf527

    public static func causalCut(_ members: UInt32, _ known: [CausalKnownPayload]) -> [CausalEntryPayload] {
        var holders: [EnvelopeIdPayload] = []
        holders.reserveCapacity(64)
        var bitOf: [UInt64] = []
        bitOf.reserveCapacity(4096)
        var named: [EnvelopeIdPayload] = []
        named.reserveCapacity(64)
        var everyone: UInt64 = 0
        var firstHi: UInt64 = 0
        var firstLo: UInt64 = 0
        for mark in known {
            let whoHi: UInt64 = mark.holderHi
            let whoLo: UInt64 = mark.holderLo
            var bit: UInt64 = 0
            var probe: UInt64 = 1
            for holder in holders {
                if holder.hi == whoHi && holder.lo == whoLo {
                    bit = probe
                }
                probe = probe << 1
            }
            if bit == 0 {
                if holders.count == 0 {
                    firstHi = whoHi
                    firstLo = whoLo
                }
                bit = probe
                everyone = everyone | bit
                let member: EnvelopeIdPayload = EnvelopeIdPayload(hi: whoHi, lo: whoLo)
                holders.append(member)
            }
            bitOf.append(bit)
            if whoHi == firstHi && whoLo == firstLo {
                let column: EnvelopeIdPayload = EnvelopeIdPayload(hi: mark.hi, lo: mark.lo)
                named.append(column)
            }
        }
        var out: [CausalEntryPayload] = []
        out.reserveCapacity(64)
        if UInt32(truncatingIfNeeded: holders.count) >= members {
            var stable: [CausalEntryPayload] = []
            stable.reserveCapacity(64)
            var firstAt: [UInt32] = []
            firstAt.reserveCapacity(64)
            for author in named {
                let aHi: UInt64 = author.hi
                let aLo: UInt64 = author.lo
                var low: UInt64 = 0
                var first: UInt32 = 0
                var seen: Bool = false
                var naming: UInt64 = 0
                var t: UInt32 = 0
                for entry in known {
                    if t < UInt32(truncatingIfNeeded: bitOf.count) {
                        if entry.hi == aHi && entry.lo == aLo {
                            if !seen {
                                low = entry.seq
                                first = t
                                seen = true
                            } else {
                                if entry.seq < low {
                                    low = entry.seq
                                }
                            }
                            naming = naming | bitOf[Int(t)]
                        }
                        t = t + 1
                    }
                }
                if naming == everyone && low > 0 {
                    let judged: CausalEntryPayload = CausalEntryPayload(hi: aHi, lo: aLo, seq: low)
                    stable.append(judged)
                    firstAt.append(first)
                }
            }
            var after: UInt32 = 0
            var started: Bool = false
            var more: Bool = stable.count > 0
            while more {
                var best: UInt32 = 0
                var chosen: Bool = false
                var bestHi: UInt64 = 0
                var bestLo: UInt64 = 0
                var bestSeq: UInt64 = 0
                var k: UInt32 = 0
                for candidate in stable {
                    if k < UInt32(truncatingIfNeeded: firstAt.count) {
                        let place: UInt32 = firstAt[Int(k)]
                        if (!started || place > after) && (!chosen || place < best) {
                            best = place
                            chosen = true
                            bestHi = candidate.hi
                            bestLo = candidate.lo
                            bestSeq = candidate.seq
                        }
                        k = k + 1
                    }
                }
                if chosen {
                    let taken: CausalEntryPayload = CausalEntryPayload(hi: bestHi, lo: bestLo, seq: bestSeq)
                    out.append(taken)
                    after = best
                    started = true
                }
                more = chosen && out.count < stable.count
            }
        }
        return out
    }
}
