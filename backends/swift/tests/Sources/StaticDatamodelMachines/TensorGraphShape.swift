// SCE-GENERATED — DO NOT EDIT
// source-hash: 2c50b61a2195c6cbcf2b7823bf320da6adb403949cdab9401c3e1cbc61680047
// source: tensor_graph_shape.scxml
// SCE-MAP: tensor_graph_shape.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_shape`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphShape.tensorGraphShape(…)`).
public enum TensorGraphShape {
    /// The outputs of the tensor graph `tensor_graph_shape`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `sliced`, i8_t of shape [2, 2].
        public let sliced: [Int8]
        /// `d_slice`, i32_t of shape [1, 3, 1].
        public let d_slice: [Int32]
        /// `padded`, i8_t of shape [3, 5].
        public let padded: [Int8]
        /// `padded_p`, bool_t of shape [6].
        public let padded_p: [Bool]
        /// `padded_d`, i32_t of shape [2, 5, 3].
        public let padded_d: [Int32]
        /// `tiled`, i16_t of shape [4, 6].
        public let tiled: [Int16]
        /// `tiled_x`, i8_t of shape [2, 6].
        public let tiled_x: [Int8]
        /// `joined`, i8_t of shape [2, 8].
        public let joined: [Int8]
        /// `stacked`, i16_t of shape [4, 2].
        public let stacked: [Int16]
        /// `joined_p`, bool_t of shape [6].
        public let joined_p: [Bool]
    }

    /// The tensor graph `tensor_graph_shape`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `x`: `x`, i8_t of shape [2, 3], 6 elements, each from -100 to 100.
    /// - `p`: `p`, bool_t of shape [3], 3 elements.
    /// - `w`: `w`, i16_t of shape [2, 2], 4 elements.
    /// - `d`: `d`, i32_t of shape [2, 3, 2], 12 elements.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphShape(_ x: [Int8], _ p: [Bool], _ w: [Int16], _ d: [Int32]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(x.count == 6, "the input x holds 6 elements")
        Swift.precondition(p.count == 3, "the input p holds 3 elements")
        Swift.precondition(w.count == 4, "the input w holds 4 elements")
        Swift.precondition(d.count == 12, "the input d holds 12 elements")
        for sce_e in 0..<6 {
            if x[sce_e] < -100 || x[sce_e] > 100 {
                throw AlgorithmError.precondition
            }
        }
        // SLICE `sliced`
        var sliced = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            sliced[sce_o] = x[sce_o / 2 * 3 + sce_o % 2 + 1]
        }
        // SLICE `d_slice`
        var d_slice = [Int32](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            d_slice[sce_o] = d[sce_o * 2 + 7]
        }
        // PAD `padded`
        var padded = [Int8](repeating: 0, count: 15)
        for sce_o in 0..<15 {
            padded[sce_o] = (sce_o / 5 >= 1 && sce_o % 5 < 3) ? x[sce_o / 5 * 3 + sce_o % 5 - 3] : -7
        }
        // PAD `padded_p`
        var padded_p = [Bool](repeating: false, count: 6)
        for sce_o in 0..<6 {
            padded_p[sce_o] = (sce_o >= 2 && sce_o < 5) ? p[sce_o - 2] : true
        }
        // PAD `padded_d`
        var padded_d = [Int32](repeating: 0, count: 30)
        for sce_o in 0..<30 {
            padded_d[sce_o] = (sce_o / 3 % 5 >= 1 && sce_o / 3 % 5 < 4 && sce_o % 3 < 2) ? d[sce_o / 15 * 6 + sce_o / 3 % 5 * 2 + sce_o % 3 - 2] : 42
        }
        // TILE `tiled`
        var tiled = [Int16](repeating: 0, count: 24)
        for sce_o in 0..<24 {
            tiled[sce_o] = w[sce_o / 6 % 2 * 2 + sce_o % 2]
        }
        // TILE `tiled_x`
        var tiled_x = [Int8](repeating: 0, count: 12)
        for sce_o in 0..<12 {
            tiled_x[sce_o] = x[sce_o / 6 * 3 + sce_o % 3]
        }
        // CONCAT `joined`
        var joined = [Int8](repeating: 0, count: 16)
        for sce_o in 0..<16 {
            joined[sce_o] = sce_o % 8 < 3 ? x[sce_o / 8 * 3 + sce_o % 8] : sce_o % 8 < 5 ? sliced[sce_o / 8 * 2 + sce_o % 8 - 3] : x[sce_o / 8 * 3 + sce_o % 8 - 5]
        }
        // CONCAT `stacked`
        var stacked = [Int16](repeating: 0, count: 8)
        for sce_o in 0..<8 {
            stacked[sce_o] = sce_o / 2 < 2 ? w[sce_o] : w[sce_o - 4]
        }
        // CONCAT `joined_p`
        var joined_p = [Bool](repeating: false, count: 6)
        for sce_o in 0..<6 {
            joined_p[sce_o] = sce_o < 3 ? p[sce_o] : p[sce_o - 3]
        }
        return Outputs(
            sliced: sliced,
            d_slice: d_slice,
            padded: padded,
            padded_p: padded_p,
            padded_d: padded_d,
            tiled: tiled,
            tiled_x: tiled_x,
            joined: joined,
            stacked: stacked,
            joined_p: joined_p
        )
    }
}
