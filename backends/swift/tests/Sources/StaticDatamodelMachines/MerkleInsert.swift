// SCE-GENERATED — DO NOT EDIT
// source-hash: e2262f252bb9858a54714fe54e9109a32e3448b404394cbb0e0c4887cb3865f4
// source: sce:std/merge/merkle_insert.scxml
// SCE-MAP: merkle_insert.scxml:33 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `MerkleInsert`, a file of the
// module that calls it: a call is qualified by the enum
// (`MerkleInsert.merkleInsert(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MerkleInsert_e2262f252bb9858a {}

public enum MerkleInsert {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe2262f252bb9858a

    public static func merkleInsert(_ nodes: [MerkleNodePayload], _ minute: Int64, _ hash: UInt32) throws(AlgorithmError) -> [MerkleNodePayload] {
        if !(minute >= 0 && minute <= 153722867280912) {
            throw AlgorithmError.precondition
        }
        var out: [MerkleNodePayload] = []
        out.reserveCapacity(2048)
        var pd: UInt32 = 0
        var pp: UInt64 = 0
        var div: Int64 = 68630377364883
        var prevDepth: Int32 = -1
        var prevPrefix: UInt64 = 0
        for x in nodes {
            if !(x.depth <= 30 && (Int32(x.depth) > prevDepth || Int32(x.depth) == prevDepth && x.prefix > prevPrefix)) {
                throw AlgorithmError.precondition
            }
            prevDepth = Int32(x.depth)
            prevPrefix = x.prefix
            while pd <= 30 && (pd < UInt32(x.depth) || pd == UInt32(x.depth) && pp < x.prefix) {
                let created: MerkleNodePayload = MerkleNodePayload(depth: UInt8(truncatingIfNeeded: pd), prefix: pp, hash: hash)
                try Checked.append(&out, 2048, created)
                pd = pd + 1
                pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
                if div > 1 {
                    div = div / 3
                }
            }
            if pd <= 30 && pd == UInt32(x.depth) && pp == x.prefix {
                let merged: MerkleNodePayload = MerkleNodePayload(depth: x.depth, prefix: x.prefix, hash: x.hash ^ hash)
                try Checked.append(&out, 2048, merged)
                pd = pd + 1
                pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
                if div > 1 {
                    div = div / 3
                }
            } else {
                try Checked.append(&out, 2048, x)
            }
        }
        while pd <= 30 {
            let tail: MerkleNodePayload = MerkleNodePayload(depth: UInt8(truncatingIfNeeded: pd), prefix: pp, hash: hash)
            try Checked.append(&out, 2048, tail)
            pd = pd + 1
            pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
            if div > 1 {
                div = div / 3
            }
        }
        return out
    }
}
