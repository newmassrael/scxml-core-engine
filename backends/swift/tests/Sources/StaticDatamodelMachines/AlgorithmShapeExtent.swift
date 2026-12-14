// SCE-GENERATED — DO NOT EDIT
// source-hash: 4e43dd4e8624aaf07b0cbd7f1881ceb7379bfe8ab761493e85e30e333f28ee88
// source: algorithm_shape_extent.scxml
// SCE-MAP: algorithm_shape_extent.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmShapeExtent`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmShapeExtent.algorithmShapeExtent(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmShapeExtent_4e43dd4e8624aaf0 {}

public enum AlgorithmShapeExtent {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x4e43dd4e8624aaf0

    public static func algorithmShapeExtent(_ shape: UnionShapeMinimal) -> UInt16 {
        if shape.kind == ShapeKind.dot {
            return 0
        }
        if shape.kind == ShapeKind.circle {
            return shape.provenCircle.radius
        }
        if shape.kind == ShapeKind.rect {
            return shape.provenRect.width < shape.provenRect.height ? shape.provenRect.height : shape.provenRect.width
        }
        Swift.preconditionFailure("algorithm_shape_extent: its tests returned on every variant before the end of its body")
    }
}
