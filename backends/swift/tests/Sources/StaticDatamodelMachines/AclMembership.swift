// SCE-GENERATED — DO NOT EDIT
// source-hash: aece439f98546df11bc9909c14618af029ba4b7e4914346b90380b06d4c3d9e9
// source: sce:std/acl/acl_membership.scxml
// SCE-MAP: acl_membership.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AclMembership`, a file of the
// module that calls it: a call is qualified by the enum
// (`AclMembership.aclMembership(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AclMembership_aece439f98546df1 {}

public enum AclMembership {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xaece439f98546df1

    public static func aclMembership(_ edges: [AclEdgePayload], _ user: UInt32) throws(AlgorithmError) -> [UInt32] {
        var found: [UInt32] = []
        found.reserveCapacity(256)
        var next: UInt32 = 0
        var current: UInt32 = user
        var more: Bool = user != 0
        while more {
            for e in edges {
                if e.member == current && e.group != user && e.group != 0 {
                    var seen: Bool = false
                    var k: UInt32 = 0
                    while k < UInt32(truncatingIfNeeded: found.count) {
                        if (try Checked.at(found, k)) == e.group {
                            seen = true
                        }
                        k = (try Checked.add(k, 1))
                    }
                    if !seen {
                        found.append(e.group)
                    }
                }
            }
            more = next < UInt32(truncatingIfNeeded: found.count)
            if more {
                current = (try Checked.at(found, next))
                next = (try Checked.add(next, 1))
            }
        }
        return found
    }
}
