// SCE-GENERATED — DO NOT EDIT
// source-hash: bc3e35e6980d218bedde0956a09defcc1c8a78c00fd3153ad55eba114acedd4d
// source: sce:std/time/resolve_date_at.scxml
// SCE-MAP: resolve_date_at.scxml:25 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `ResolveDateAt`, a file of the
// module that calls it: a call is qualified by the enum
// (`ResolveDateAt.resolveDateAt(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ResolveDateAt_bc3e35e6980d218b {}

public enum ResolveDateAt {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xbc3e35e6980d218b

    public static func resolveDateAt(_ today: Int64, _ expressions: [DateExpression], _ at: UInt32) throws(AlgorithmError) -> Int64? {
        let picked: DateExpression = (try Checked.at(expressions, at))
        return (try ResolveDate.resolveDate(today, picked))
    }
}
