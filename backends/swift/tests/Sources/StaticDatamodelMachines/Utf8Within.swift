// SCE-GENERATED — DO NOT EDIT
// source-hash: 73eb662e95939cac9db4c48a5869ff12545acceb4383a8702022c134f4b5027b
// source: sce:std/text/utf8_within.scxml
// SCE-MAP: utf8_within.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `Utf8Within`, a file of the
// module that calls it: a call is qualified by the enum
// (`Utf8Within.utf8Within(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_Utf8Within_73eb662e95939cac {}

public enum Utf8Within {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x73eb662e95939cac

    public static func utf8Within(_ data: [UInt8], _ limit: UInt32) throws(AlgorithmError) -> Bool {
        return (try Utf8Length.utf8Length(data)) <= limit
    }
}
