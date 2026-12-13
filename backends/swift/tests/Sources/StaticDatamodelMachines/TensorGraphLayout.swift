// SCE-GENERATED — DO NOT EDIT
// source-hash: 73dedb07f5779a8d152fe3d1c857b9048af6060bb037844152b5b7120968e451
// source: tensor_graph_layout.scxml
// SCE-MAP: tensor_graph_layout.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_layout`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphLayout.tensorGraphLayout(…)`).
public enum TensorGraphLayout {
    /// The outputs of the tensor graph `tensor_graph_layout`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `flipped`, i8_t of shape [2, 3].
        public let flipped: [Int8]
        /// `upside`, i8_t of shape [2, 3].
        public let upside: [Int8]
        /// `flipped_p`, bool_t of shape [2, 3].
        public let flipped_p: [Bool]
        /// `swapped`, i8_t of shape [3, 2].
        public let swapped: [Int8]
        /// `rotated`, i16_t of shape [3, 2, 1].
        public let rotated: [Int16]
        /// `cycled`, i32_t of shape [3, 4, 2].
        public let cycled: [Int32]
        /// `middle`, i32_t of shape [2, 3, 4].
        public let middle: [Int32]
    }

    /// The tensor graph `tensor_graph_layout`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `x`: `x`, i8_t of shape [2, 3], 6 elements, each from -100 to 100.
    /// - `p`: `p`, bool_t of shape [2, 3], 6 elements.
    /// - `w`: `w`, i16_t of shape [2, 1, 3], 6 elements.
    /// - `d`: `d`, i32_t of shape [2, 3, 4], 24 elements.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphLayout(_ x: [Int8], _ p: [Bool], _ w: [Int16], _ d: [Int32]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(x.count == 6, "the input x holds 6 elements")
        Swift.precondition(p.count == 6, "the input p holds 6 elements")
        Swift.precondition(w.count == 6, "the input w holds 6 elements")
        Swift.precondition(d.count == 24, "the input d holds 24 elements")
        for sce_e in 0..<6 {
            if x[sce_e] < -100 || x[sce_e] > 100 {
                throw AlgorithmError.precondition
            }
        }
        // REVERSE `flipped`
        var flipped = [Int8](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            flipped[sce_o] = x[sce_o / 3 * 3 + (2 - sce_o % 3)]
        }
        // REVERSE `upside`
        var upside = [Int8](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            upside[sce_o] = x[sce_o % 3 + (1 - sce_o / 3 % 2) * 3]
        }
        // REVERSE `flipped_p`
        var flipped_p = [Bool](repeating: false, count: 6)
        for sce_o in 0..<6 {
            flipped_p[sce_o] = p[sce_o / 3 * 3 + (2 - sce_o % 3)]
        }
        // TRANSPOSE `swapped`
        var swapped = [Int8](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            swapped[sce_o] = x[sce_o / 2 + sce_o % 2 * 3]
        }
        // TRANSPOSE `rotated`
        var rotated = [Int16](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            rotated[sce_o] = w[sce_o / 2 + sce_o % 2 * 3]
        }
        // TRANSPOSE `cycled`
        var cycled = [Int32](repeating: 0, count: 24)
        for sce_o in 0..<24 {
            cycled[sce_o] = d[sce_o / 2 + sce_o % 2 * 12]
        }
        // REVERSE `middle`
        var middle = [Int32](repeating: 0, count: 24)
        for sce_o in 0..<24 {
            middle[sce_o] = d[sce_o / 12 * 12 + sce_o % 4 + (2 - sce_o / 4 % 3) * 4]
        }
        return Outputs(
            flipped: flipped,
            upside: upside,
            flipped_p: flipped_p,
            swapped: swapped,
            rotated: rotated,
            cycled: cycled,
            middle: middle
        )
    }
}
