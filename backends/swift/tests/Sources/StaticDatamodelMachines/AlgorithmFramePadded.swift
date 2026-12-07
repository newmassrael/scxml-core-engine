// SCE-GENERATED — DO NOT EDIT
// source-hash: c7ee42da6176b0cd400502d911b8db2229fc680d0549798f0d081bb82057ede6
// source: algorithm_frame_padded.scxml
// SCE-MAP: algorithm_frame_padded.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmFramePadded`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmFramePadded.algorithmFramePadded(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmFramePadded_c7ee42da6176b0cd {}

public enum AlgorithmFramePadded {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc7ee42da6176b0cd

    public static func algorithmFramePadded(_ status: UInt8, _ block: UInt8, _ gap: UInt8) -> [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(8)
        let pci: UInt8 = 48 + status % 16
        out.append(pci)
        out.append(block)
        out.append(gap)
        while out.count < 8 {
            out.append(204)
        }
        return out
    }
}
