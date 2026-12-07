// SCE-GENERATED — DO NOT EDIT
// source-hash: e223f49662f26842a9ae4b82b48052a1f949e68b59eb330182b554e4bdbf08cc
// source: algorithm_list_local_distinct.scxml
// SCE-MAP: algorithm_list_local_distinct.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmListLocalDistinct`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmListLocalDistinct.algorithmListLocalDistinct(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmListLocalDistinct_e223f49662f26842 {}

public enum AlgorithmListLocalDistinct {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe223f49662f26842

    public static func algorithmListLocalDistinct(_ xs: [Int32]) throws(AlgorithmError) -> Int64 {
        var seen: [Int32] = []
        seen.reserveCapacity(8)
        for x in xs {
            var known: Bool = false
            for s in seen {
                if s == x {
                    known = true
                }
            }
            if !known {
                seen.append(x)
            }
        }
        var total: Int64 = 0
        for v in seen {
            total = (try Checked.add(total, Int64(v)))
        }
        let n: UInt32 = UInt32(truncatingIfNeeded: seen.count)
        if n > 0 {
            total = (try Checked.add(total, Int64(try Checked.at(seen, try Checked.sub(n, 1)))))
        }
        return total
    }
}
