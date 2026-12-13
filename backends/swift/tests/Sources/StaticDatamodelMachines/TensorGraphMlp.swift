// SCE-GENERATED — DO NOT EDIT
// source-hash: 9ba135210cc98c56916d9db50e87524e8b2c29f42e772f08a365ffb8a535ea1e
// source: tensor_graph_mlp.scxml
// SCE-MAP: tensor_graph_mlp.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_mlp`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphMlp.tensorGraphMlp(…)`).
public enum TensorGraphMlp {
    /// The outputs of the tensor graph `tensor_graph_mlp`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `cls`, i32_t of shape [1].
        public let cls: [Int32]
        /// `scores`, i8_t of shape [1, 3].
        public let scores: [Int8]
        /// `level`, i8_t of shape [1, 3].
        public let level: [Int8]
    }

    /// The least value of each element of the input `offset`.
    private static let SCE_LEAST_OFFSET: [Int32] = [-1000, -2000, 0]

    /// The most value of each element of the input `offset`.
    private static let SCE_MOST_OFFSET: [Int32] = [1000, 2000, 500]

    /// The CONST `w1`.
    private static let W1: [Int8] = [12, -3, 7, -5, 20, 1, 8, 2, -14, 0, -9, 11]

    /// The CONST `bias`.
    private static let BIAS: [Int32] = [7]

    /// The tensor graph `tensor_graph_mlp`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `x`: `x`, i8_t of shape [1, 4], 4 elements, each from -100 to 100.
    /// - `offset`: `offset`, i32_t of shape [1, 3], 3 elements, each from its value in `SCE_LEAST_OFFSET` to its value in `SCE_MOST_OFFSET`.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphMlp(_ x: [Int8], _ offset: [Int32]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(x.count == 4, "the input x holds 4 elements")
        Swift.precondition(offset.count == 3, "the input offset holds 3 elements")
        for sce_e in 0..<4 {
            if x[sce_e] < -100 || x[sce_e] > 100 {
                throw AlgorithmError.precondition
            }
        }
        for sce_e in 0..<3 {
            if offset[sce_e] < SCE_LEAST_OFFSET[sce_e] || offset[sce_e] > SCE_MOST_OFFSET[sce_e] {
                throw AlgorithmError.precondition
            }
        }
        // MATMUL `h1`
        var h1 = [Int32](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            var sce_sum: Int32 = 0
            for sce_c in 0..<4 {
                sce_sum += (Int32(x[sce_c]) - 3) * (Int32(W1[sce_o + sce_c * 3]))
            }
            h1[sce_o] = Int32(truncatingIfNeeded: sce_sum)
        }
        // ADD `h2`
        var h2 = [Int32](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            let sce_sum: Int64 = Int64(h1[sce_o]) + Int64(BIAS[0])
            h2[sce_o] = Int32(truncatingIfNeeded: sce_sum)
        }
        // ADD `h3`
        var h3 = [Int32](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            let sce_sum: Int64 = Int64(h2[sce_o]) + Int64(offset[sce_o])
            h3[sce_o] = Int32(truncatingIfNeeded: sce_sum)
        }
        // RESCALE `q1`
        var q1 = [Int8](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            let sce_value: Int64 = Int64(h3[sce_o])
            let sce_channel = sce_o
            let sce_round: Int64 = sce_value >= 0 ? ([1073741824, 35433480192, 5368709120] as [Int64])[sce_channel] : ([1073741824, 33285996544, 3221225472] as [Int64])[sce_channel]
            let sce_scaled: Int64 = sce_value * ([67108864, 1518500250, 1610612736] as [Int64])[sce_channel] + sce_round
            let sce_result: Int64 = (sce_scaled >> ([31, 36, 33] as [Int64])[sce_channel]) - 5
            let sce_clipped: Int64 = sce_result < -128 ? -128 : (sce_result > 127 ? 127 : sce_result)
            q1[sce_o] = Int8(truncatingIfNeeded: sce_clipped)
        }
        // CLAMP `c1`
        var c1 = [Int8](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            let sce_value = Int64(q1[sce_o])
            let sce_clipped: Int64 = sce_value < -50 ? -50 : (sce_value > 60 ? 60 : sce_value)
            c1[sce_o] = Int8(truncatingIfNeeded: sce_clipped)
        }
        // IDENTITY `scores`
        let scores = c1
        // RESHAPE `column`
        let column = c1
        // ARGMAX `cls`
        var cls = [Int32](repeating: 0, count: 1)
        for sce_o in 0..<1 {
            var sce_at = 0
            var sce_most: Int64 = -128
            for sce_i in 0..<3 {
                let sce_value = Int64(column[sce_i])
                if sce_value > sce_most {
                    sce_at = sce_i
                    sce_most = sce_value
                }
            }
            cls[sce_o] = Int32(truncatingIfNeeded: sce_at)
        }
        // RESCALE `level`
        var level = [Int8](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            let sce_value: Int64 = Int64(c1[sce_o])
            let sce_round: Int64 = 2
            let sce_scaled: Int64 = sce_value * 3 + sce_round
            let sce_result: Int64 = (sce_scaled >> 2) + 128
            let sce_kept: Int64 = (sce_result & 4294967295) < 255 ? sce_result : 255
            level[sce_o] = Int8(truncatingIfNeeded: sce_kept)
        }
        return Outputs(
            cls: cls,
            scores: scores,
            level: level
        )
    }
}
