// SCE-GENERATED — DO NOT EDIT
// source-hash: b1def00e3ac7bf977af90754a215f733bf46d6b4b3ae8ee00f9b3f1cb9fe9e11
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
public enum SceDocumentDigest_MerkleInsert_b1def00e3ac7bf97 {}

public enum MerkleInsert {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb1def00e3ac7bf97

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
                let created: MerkleNodePayload = MerkleNodePayload(depth: (try Checked.narrow(pd, to: UInt8.self)), prefix: pp, hash: hash)
                out.append(created)
                pd = (try Checked.add(pd, 1))
                pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
                if div > 1 {
                    div = (try Checked.div(div, 3))
                }
            }
            if pd <= 30 && pd == UInt32(x.depth) && pp == x.prefix {
                let merged: MerkleNodePayload = MerkleNodePayload(depth: x.depth, prefix: x.prefix, hash: x.hash ^ hash)
                out.append(merged)
                pd = (try Checked.add(pd, 1))
                pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
                if div > 1 {
                    div = (try Checked.div(div, 3))
                }
            } else {
                out.append(x)
            }
        }
        while pd <= 30 {
            let tail: MerkleNodePayload = MerkleNodePayload(depth: (try Checked.narrow(pd, to: UInt8.self)), prefix: pp, hash: hash)
            out.append(tail)
            pd = (try Checked.add(pd, 1))
            pp = (try Checked.narrow(try Checked.div(minute, div), to: UInt64.self))
            if div > 1 {
                div = (try Checked.div(div, 3))
            }
        }
        return out
    }
}
