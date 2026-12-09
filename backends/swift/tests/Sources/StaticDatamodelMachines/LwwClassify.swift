// SCE-GENERATED — DO NOT EDIT
// source-hash: af15a045f24051360c6147ceba1894703b174b4c624431f85d6187446dcf242c
// source: sce:std/merge/lww_classify.scxml
// SCE-MAP: lww_classify.scxml:24 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `LwwClassify`, a file of the
// module that calls it: a call is qualified by the enum
// (`LwwClassify.lwwClassify(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LwwClassify_af15a045f2405136 {}

public enum LwwClassify {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xaf15a045f2405136

    public static func lwwClassify(_ logged: [HlcTimestampPayload], _ msg: HlcTimestampPayload) -> UInt8 {
        var duplicate: Bool = false
        var later: Bool = false
        for x in logged {
            let c: Int32 = HlcCompare.hlcCompare(x, msg)
            if c == 0 {
                duplicate = true
            }
            if c > 0 {
                later = true
            }
        }
        return duplicate ? 2 : later ? 1 : 0
    }
}
