// SCE-GENERATED — DO NOT EDIT
// source-hash: 51f2f38b181ed0b881e802659fd7525e4be46badf60fe5aee6ac4656add12949
// source: sce:std/merge/merkle_prune.scxml
// SCE-MAP: merkle_prune.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MerklePrune`, a file of the
// module that calls it: a call is qualified by the enum
// (`MerklePrune.merklePrune(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MerklePrune_51f2f38b181ed0b8 {}

public enum MerklePrune {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x51f2f38b181ed0b8

    public static func merklePrune(_ nodes: [MerkleNodePayload], _ keep: UInt32) throws(AlgorithmError) -> [MerkleNodePayload] {
        if !(keep >= 1) {
            throw AlgorithmError.precondition
        }
        var startOf: [UInt32] = []
        startOf.reserveCapacity(32)
        var count: UInt32 = 0
        var prevDepth: Int32 = -1
        var prevPrefix: UInt64 = 0
        for entry in nodes {
            if !(entry.depth <= 30 && (Int32(entry.depth) > prevDepth || Int32(entry.depth) == prevDepth && entry.prefix > prevPrefix)) {
                throw AlgorithmError.precondition
            }
            prevDepth = Int32(entry.depth)
            prevPrefix = entry.prefix
            while UInt8(truncatingIfNeeded: startOf.count) <= entry.depth {
                try Checked.append(&startOf, 32, count)
            }
            count = (try Checked.add(count, 1))
        }
        while startOf.count < 32 {
            try Checked.append(&startOf, 32, count)
        }
        var out: [MerkleNodePayload] = []
        out.reserveCapacity(2048)
        var i: UInt32 = 0
        for x in nodes {
            var kept: Bool = true
            let depth: UInt32 = UInt32(x.depth)
            var d: UInt32 = UInt32(x.depth)
            var p: UInt64 = x.prefix
            var at: UInt32 = (try Checked.add(i, 1))
            while kept && d >= 1 {
                let lo: UInt32 = (try Checked.at(startOf, d))
                let hi: UInt32 = (try Checked.at(startOf, d + 1))
                if d < depth {
                    at = lo
                    var top: UInt32 = hi
                    while at < top {
                        let mid: UInt32 = (try Checked.add(at, (try Checked.sub(top, at)) / 2))
                        if (try Checked.at(nodes, mid)).prefix <= p {
                            at = (try Checked.add(mid, 1))
                        } else {
                            top = mid
                        }
                    }
                }
                var after: UInt32 = 0
                if d == 1 {
                    after = (try Checked.sub(hi, at))
                } else {
                    if at < hi {
                        if (try Checked.at(nodes, at)).prefix / 3 == p / 3 {
                            after = after + 1
                        }
                    }
                    if (try Checked.add(at, 1)) < hi {
                        if (try Checked.at(nodes, try Checked.add(at, 1))).prefix / 3 == p / 3 {
                            after = after + 1
                        }
                    }
                }
                if after >= keep {
                    kept = false
                }
                p = d >= 2 ? p / 3 : 0
                d = d - 1
            }
            if kept {
                try Checked.append(&out, 2048, x)
            }
            i = (try Checked.add(i, 1))
        }
        return out
    }
}
