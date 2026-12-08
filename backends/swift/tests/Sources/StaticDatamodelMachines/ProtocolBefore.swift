// SCE-GENERATED — DO NOT EDIT
// source-hash: 1dbd4bc3a953b7d21c94073f142a8ac2fcbebba8f6ac8742ce1de3314e7ee957
// source: algorithm_protocol_before.scxml
// SCE-MAP: algorithm_protocol_before.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `ProtocolBefore`, a file of the
// module that calls it: a call is qualified by the enum
// (`ProtocolBefore.protocolBefore(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ProtocolBefore_1dbd4bc3a953b7d2 {}

public enum ProtocolBefore {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x1dbd4bc3a953b7d2

    public static func protocolBefore(_ a: UInt16, _ b: UInt16) -> Bool {
        return a < b
    }
}
