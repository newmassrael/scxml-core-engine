// SCE-GENERATED — DO NOT EDIT
// source-hash: dd514b6fe5f6800a7359456dde6a316a2f1a18dad141add3ea75ffd2e4afcf46
// source: algorithm_shape_grown.scxml
// SCE-MAP: algorithm_shape_grown.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmShapeGrown`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmShapeGrown.algorithmShapeGrown(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmShapeGrown_dd514b6fe5f6800a {}

public enum AlgorithmShapeGrown {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xdd514b6fe5f6800a

    public static func algorithmShapeGrown(_ shape: UnionShapeMinimal, _ radius: UInt16) -> UnionShapeMinimal {
        if shape.kind != ShapeKind.dot {
            return shape
        }
        let grown: UnionShapeMinimal = UnionShapeMinimal.circle(ShapeRadiusMinimalPayload(radius: radius))
        return grown
    }
}
