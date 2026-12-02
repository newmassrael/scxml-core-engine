// SCE-GENERATED — DO NOT EDIT
// source-hash: 19461e3b36deb3f9cd4e66a8fef0cb8f666162655edf02f93184be04394551a1
// source: sce:std/http/precondition.scxml
// SCE-MAP: precondition.scxml:40 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `Precondition`, a file of the
// module that calls it: a call is qualified by the enum
// (`Precondition.precondition(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_Precondition_19461e3b36deb3f9 {}

public enum Precondition {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x19461e3b36deb3f9

    public static func precondition(_ exists: Bool, _ readOnly: Bool, _ ifMatch: UInt8, _ ifUnmodifiedSince: UInt8, _ ifNoneMatch: UInt8, _ ifModifiedSince: UInt8) throws(AlgorithmError) -> UInt16 {
        if !(ifMatch <= 3 && ifUnmodifiedSince <= 2 && ifNoneMatch <= 3 && ifModifiedSince <= 2) {
            throw AlgorithmError.precondition
        }
        if ifMatch != 0 {
            if !exists || ifMatch == 3 {
                return 412
            }
        } else {
            if ifUnmodifiedSince == 2 {
                return 412
            }
        }
        if ifNoneMatch != 0 {
            if ifNoneMatch == 1 && exists || ifNoneMatch == 2 {
                return readOnly ? 304 : 412
            }
        } else {
            if readOnly && ifModifiedSince == 2 {
                return 304
            }
        }
        return 0
    }
}
