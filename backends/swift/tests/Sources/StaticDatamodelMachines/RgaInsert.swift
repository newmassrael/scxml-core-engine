// SCE-GENERATED — DO NOT EDIT
// source-hash: 41b59af5497cf320c165819fb31df74e5a97f821086c9d344ae17ad5397c5405
// source: sce:std/merge/rga_insert.scxml
// SCE-MAP: rga_insert.scxml:25 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RgaInsert`, a file of the
// module that calls it: a call is qualified by the enum
// (`RgaInsert.rgaInsert(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RgaInsert_41b59af5497cf320 {}

public enum RgaInsert {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x41b59af5497cf320

    public static func rgaInsert(_ nodes: [RgaNodePayload], _ node: RgaNodePayload) throws(AlgorithmError) -> [RgaNodePayload] {
        var out: [RgaNodePayload] = []
        out.reserveCapacity(256)
        var held: Bool = false
        for probe in nodes {
            if probe.key == node.key {
                held = true
            }
        }
        if held {
            for same in nodes {
                out.append(same)
            }
            return out
        }
        var phase: UInt8 = node.after == 0 ? 1 : 0
        for n in nodes {
            if phase == 0 {
                out.append(n)
                if n.key == node.after {
                    phase = 1
                }
            } else {
                if phase == 1 {
                    if n.key > node.key {
                        out.append(n)
                    } else {
                        out.append(node)
                        out.append(n)
                        phase = 2
                    }
                } else {
                    out.append(n)
                }
            }
        }
        if phase != 2 {
            out.append(node)
        }
        return out
    }
}
