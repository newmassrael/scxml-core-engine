// SCE-GENERATED — DO NOT EDIT
// source-hash: fadc40e3ade42c5a6d990fea586a457f938f654737b504a2fe6f55fc44ed2b18
// source: algorithm_bytes_squeeze.scxml
// SCE-MAP: algorithm_bytes_squeeze.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmBytesSqueeze`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmBytesSqueeze.algorithmBytesSqueeze(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmBytesSqueeze_fadc40e3ade42c5a {}

public enum AlgorithmBytesSqueeze {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xfadc40e3ade42c5a

    public static func algorithmBytesSqueeze(_ data: [UInt8]) throws(AlgorithmError) -> [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(16)
        for b in data {
            let n: UInt32 = UInt32(truncatingIfNeeded: out.count)
            if (try Checked.or(n == 0, { () throws(AlgorithmError) -> Bool in (try Checked.at(out, try Checked.sub(n, 1))) != b })) {
                out.append(b)
            }
        }
        return out
    }
}
