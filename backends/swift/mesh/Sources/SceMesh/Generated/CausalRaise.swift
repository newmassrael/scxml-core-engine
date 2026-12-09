// SCE-GENERATED — DO NOT EDIT
// source-hash: c524f4240313c74a3c9aef6a3effcc8b90cf3b80d6b5a932ece528a4a15e1a8a
// source: causal_raise.scxml
// SCE-MAP: causal_raise.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `CausalRaise`, a file of the
// module that calls it: a call is qualified by the enum
// (`CausalRaise.causalRaise(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CausalRaise_c524f4240313c74a {}

public enum CausalRaise {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc524f4240313c74a

    public static func causalRaise(_ vector: [CausalEntryPayload], _ other: [CausalEntryPayload]) -> [CausalEntryPayload] {
        var out: [CausalEntryPayload] = []
        out.reserveCapacity(64)
        var top: UInt64 = 0
        for mine in vector {
            top = mine.seq
            for theirs in other {
                if theirs.hi == mine.hi && theirs.lo == mine.lo && theirs.seq > top {
                    top = theirs.seq
                }
            }
            let raised: CausalEntryPayload = CausalEntryPayload(hi: mine.hi, lo: mine.lo, seq: top)
            out.append(raised)
        }
        var named: Bool = false
        for added in other {
            named = false
            for known in vector {
                if known.hi == added.hi && known.lo == added.lo {
                    named = true
                }
            }
            if !named {
                out.append(added)
            }
        }
        return out
    }
}
