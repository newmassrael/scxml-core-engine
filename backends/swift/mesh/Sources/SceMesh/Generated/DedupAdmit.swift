// SCE-GENERATED — DO NOT EDIT
// source-hash: 6a36d2762ffe9f8e6667e1fc0fa2419fa35f96f5100d2d0994988176d6a9ff7b
// source: dedup_admit.scxml
// SCE-MAP: dedup_admit.scxml:26 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `DedupAdmit`, a file of the
// module that calls it: a call is qualified by the enum
// (`DedupAdmit.dedupAdmit(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_DedupAdmit_6a36d2762ffe9f8e {}

public enum DedupAdmit {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6a36d2762ffe9f8e

    public static func dedupAdmit(_ window: [EnvelopeIdPayload], _ id: EnvelopeIdPayload, _ capacity: UInt32) throws(AlgorithmError) -> [EnvelopeIdPayload] {
        if !(capacity > 0 && UInt32(truncatingIfNeeded: window.count) <= capacity) {
            throw AlgorithmError.precondition
        }
        var held: Bool = false
        for x in window {
            if x.hi == id.hi && x.lo == id.lo {
                held = true
            }
        }
        var out: [EnvelopeIdPayload] = []
        out.reserveCapacity(256)
        let skip: UInt32 = held || UInt32(truncatingIfNeeded: window.count) < capacity ? 0 : 1
        var i: UInt32 = 0
        for kept in window {
            if i >= skip {
                out.append(kept)
            }
            i = (try Checked.add(i, 1))
        }
        if !held {
            out.append(id)
        }
        return out
    }
}
