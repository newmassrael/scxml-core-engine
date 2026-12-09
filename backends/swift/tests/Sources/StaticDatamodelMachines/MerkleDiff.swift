// SCE-GENERATED — DO NOT EDIT
// source-hash: 6ff89f73c8b07c4c745d1853140c8e3ff03b86e4e2fa74973667a20d2a8a75e3
// source: sce:std/merge/merkle_diff.scxml
// SCE-MAP: merkle_diff.scxml:41 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MerkleDiff`, a file of the
// module that calls it: a call is qualified by the enum
// (`MerkleDiff.merkleDiff(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MerkleDiff_6ff89f73c8b07c4c {}

public enum MerkleDiff {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6ff89f73c8b07c4c

    public static func merkleDiff(_ a: [MerkleNodePayload], _ b: [MerkleNodePayload]) throws(AlgorithmError) -> MerkleDivergencePayload {
        var rootA: UInt32 = 0
        for rootOfA in a {
            if rootOfA.depth == 0 {
                rootA = rootOfA.hash
            }
        }
        var rootB: UInt32 = 0
        for rootOfB in b {
            if rootOfB.depth == 0 {
                rootB = rootOfB.hash
            }
        }
        var result: MerkleDivergencePayload = MerkleDivergencePayload(differs: rootA != rootB, millis: 0)
        if !result.differs {
            return result
        }
        var d: UInt32 = 0
        var k: UInt64 = 0
        var span: UInt64 = 205891132094649
        var descending: Bool = true
        while descending && d < 30 {
            descending = false
            var digit: UInt64 = 0
            var scanning: Bool = true
            while scanning && digit < 3 {
                let next: UInt64 = (try Checked.add(try Checked.mul(k, 3), digit))
                var inA: Bool = false
                var hashA: UInt32 = 0
                for matchInA in a {
                    if UInt32(matchInA.depth) == d + 1 && matchInA.prefix == next {
                        inA = true
                        hashA = matchInA.hash
                    }
                }
                var inB: Bool = false
                var hashB: UInt32 = 0
                for matchInB in b {
                    if UInt32(matchInB.depth) == d + 1 && matchInB.prefix == next {
                        inB = true
                        hashB = matchInB.hash
                    }
                }
                if inA || inB {
                    if !inA || !inB {
                        scanning = false
                    } else {
                        if hashA != hashB {
                            scanning = false
                            descending = true
                            k = next
                        }
                    }
                }
                digit = digit + 1
            }
            if descending {
                d = d + 1
                span = span / 3
            }
        }
        let minute: Int64 = (try Checked.narrow(try Checked.mul(k, span), to: Int64.self))
        result.millis = (try Checked.mul(minute, 60000))
        return result
    }
}
