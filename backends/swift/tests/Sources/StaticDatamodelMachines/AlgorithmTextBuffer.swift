// SCE-GENERATED — DO NOT EDIT
// source-hash: 4d22af35f7c418360b0bf88bab49b3b0d4894beeaab479095ef6b9fea0ceaf9b
// source: algorithm_text_buffer.scxml
// SCE-MAP: algorithm_text_buffer.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTextBuffer`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTextBuffer.algorithmTextBuffer(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTextBuffer_4d22af35f7c41836 {}

public enum AlgorithmTextBuffer {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x4d22af35f7c41836

    public static func algorithmTextBuffer(_ cp: UInt32) throws(AlgorithmError) -> String {
        var out: [UInt8] = []
        out.reserveCapacity(8)
        out.append(contentsOf: ("K-").utf8)
        try Checked.appendCodePoint(&out, cp)
        if out.count < 5 {
            out.append(contentsOf: (".").utf8)
        }
        return String(decoding: out, as: UTF8.self)
    }
}
