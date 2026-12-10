// SCE-GENERATED — DO NOT EDIT
// source-hash: 43cd4a73260edd2c2c5e5dd64b74cc751c07aaa0555340667d5c69542d017ac4
// source: sce:std/mesh/causal_raise.scxml
// SCE-MAP: causal_raise.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `CausalRaise`, a file of the
// module that calls it: a call is qualified by the enum
// (`CausalRaise.causalRaise(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CausalRaise_43cd4a73260edd2c {}

public enum CausalRaise {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x43cd4a73260edd2c

    public static func causalRaise(_ vector: [CausalEntryPayload], _ other: [CausalEntryPayload]) throws(AlgorithmError) -> [CausalEntryPayload] {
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
            try Checked.append(&out, 64, raised)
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
                try Checked.append(&out, 64, added)
            }
        }
        return out
    }
}
