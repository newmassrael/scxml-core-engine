// SCE-GENERATED — DO NOT EDIT
// source-hash: eacba90ada7a93238360ac9d95f862823b385b12fac321f4f62b85e6567bd7aa
// source: tensor_graph_conv.scxml
// SCE-MAP: tensor_graph_conv.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The tensor graph `tensor_graph_conv`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphConv.tensorGraphConv(…)`).
public enum TensorGraphConv {
    /// The outputs of the tensor graph `tensor_graph_conv`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `convolved`, i32_t of shape [1, 4, 4, 3].
        public let convolved: [Int32]
        /// `strided`, i32_t of shape [1, 2, 2, 2].
        public let strided: [Int32]
        /// `depthwise`, i32_t of shape [1, 4, 4, 4].
        public let depthwise: [Int32]
        /// `spread`, i32_t of shape [1, 8, 8, 2].
        public let spread: [Int32]
        /// `volume`, i32_t of shape [1, 3, 3, 2, 2].
        public let volume: [Int32]
    }

    /// The CONST `w1`.
    private static let W1: [Int8] = [-5, 2, -2, 5, 1, -3, 4, 0, -4, 3, -1, -5, 2, -2, 5, 1, -3, 4, 0, -4, 3, -1, -5, 2, -2, 5, 1, -3, 4, 0, -4, 3, -1, -5, 2, -2, 5, 1, -3, 4, 0, -4, 3, -1, -5, 2, -2, 5, 1, -3, 4, 0, -4, 3]

    /// The CONST `b1`.
    private static let B1: [Int32] = [100, -50, 7]

    /// The CONST `w2`.
    private static let W2: [Int8] = [-4, 1, -3, 2, -2, 3, -1, 4, 0, -4, 1, -3, 2, -2, 3, -1]

    /// The CONST `b2`.
    private static let B2: [Int32] = [-3]

    /// The CONST `w3`.
    private static let W3: [Int8] = [-3, 0, 3, -1, 2, -2, 1, -3, 0, 3, -1, 2, -2, 1, -3, 0, 3, -1, 2, -2, 1, -3, 0, 3, -1, 2, -2, 1, -3, 0, 3, -1, 2, -2, 1, -3]

    /// The CONST `b3`.
    private static let B3: [Int32] = [1, 2, -3, 4]

    /// The CONST `w4`.
    private static let W4: [Int8] = [-6, -1, 4, -4, 1, 6, -2, 3, -5, 0, 5, -3, 2, -6, -1, 4, -4, 1, 6, -2, 3, -5, 0, 5, -3, 2, -6, -1, 4, -4, 1, 6, -2, 3, -5, 0]

    /// The CONST `b4`.
    private static let B4: [Int32] = [10, -10]

    /// The CONST `w5`.
    private static let W5: [Int8] = [-2, 1, -1, 2, 0, -2, 1, -1, 2, 0, -2, 1, -1, 2, 0, -2]

    /// The CONST `b5`.
    private static let B5: [Int32] = [0, 1]

    /// The tensor graph `tensor_graph_conv`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `a`: `a`, i8_t of shape [1, 4, 4, 2], 32 elements.
    /// - `c`: `c`, i8_t of shape [1, 3, 3, 3, 1], 27 elements.
    public static func tensorGraphConv(_ a: [Int8], _ c: [Int8]) -> Outputs {
        Swift.precondition(a.count == 32, "the input a holds 32 elements")
        Swift.precondition(c.count == 27, "the input c holds 27 elements")
        // CONV2D `convolved`
        var convolved = [Int32](repeating: 0, count: 48)
        for sce_o in 0..<48 {
            var sce_sum: Int32 = 0
            for sce_t in 0..<18 {
                let sce_y = sce_o / 12 + sce_t / 6
                let sce_x = sce_o / 3 % 4 + sce_t / 2 % 3
                if sce_y >= 1 && sce_y < 5 && sce_x >= 1 && sce_x < 5 {
                    sce_sum += (Int32(a[sce_y * 8 + sce_x * 2 + sce_t % 2 - 10]) - 1) * (Int32(W1[sce_o % 3 * 18 + sce_t]) + 1)
                }
            }
            convolved[sce_o] = sce_sum + B1[sce_o % 3]
        }
        // CONV2D `strided`
        var strided = [Int32](repeating: 0, count: 8)
        for sce_o in 0..<8 {
            var sce_sum: Int32 = 0
            for sce_t in 0..<8 {
                let sce_y = sce_o / 4 * 2 + sce_t / 4 * 2
                let sce_x = sce_o / 2 % 2 * 2 + sce_t / 2 % 2 * 2
                if sce_y >= 1 && sce_x >= 1 {
                    sce_sum += (Int32(a[sce_y * 8 + sce_x * 2 + sce_t % 2 - 10])) * (Int32(W2[sce_o % 2 * 8 + sce_t]))
                }
            }
            strided[sce_o] = sce_sum + B2[0]
        }
        // DEPTHWISE_CONV2D `depthwise`
        var depthwise = [Int32](repeating: 0, count: 64)
        for sce_o in 0..<64 {
            var sce_sum: Int32 = 0
            for sce_t in 0..<9 {
                let sce_y = sce_o / 16 + sce_t / 3
                let sce_x = sce_o / 4 % 4 + sce_t % 3
                if sce_y >= 1 && sce_y < 5 && sce_x >= 1 && sce_x < 5 {
                    sce_sum += (Int32(a[sce_o / 2 % 2 + sce_y * 8 + sce_x * 2 - 10]) - 1) * (Int32(W3[sce_o % 4 + sce_t * 4]))
                }
            }
            depthwise[sce_o] = sce_sum + B3[sce_o % 4]
        }
        // TRANSPOSE_CONV2D `spread`
        var spread = [Int32](repeating: 0, count: 128)
        for sce_o in 0..<128 {
            var sce_sum: Int32 = 0
            for sce_t in 0..<18 {
                let sce_y = sce_o / 16 + 3 - sce_t / 6
                let sce_x = sce_o / 2 % 8 + 3 - sce_t / 2 % 3
                if sce_y >= 2 && sce_y < 10 && sce_y % 2 == 0 && sce_x >= 2 && sce_x < 10 && sce_x % 2 == 0 {
                    sce_sum += (Int32(a[sce_y / 2 * 8 + sce_x / 2 * 2 + sce_t % 2 - 10])) * (Int32(W4[sce_o % 2 * 18 + sce_t]))
                }
            }
            spread[sce_o] = sce_sum + B4[sce_o % 2]
        }
        // CONV3D `volume`
        var volume = [Int32](repeating: 0, count: 36)
        for sce_o in 0..<36 {
            var sce_sum: Int32 = 0
            for sce_t in 0..<8 {
                let sce_d = sce_o / 12 + sce_t / 4
                let sce_y = sce_o / 4 % 3 + sce_t / 2 % 2
                let sce_x = sce_o / 2 % 2 + sce_t % 2
                if sce_d >= 1 && sce_y < 3 {
                    sce_sum += (Int32(c[sce_d * 9 + sce_y * 3 + sce_x - 9])) * (Int32(W5[sce_o % 2 * 8 + sce_t]))
                }
            }
            volume[sce_o] = sce_sum + B5[sce_o % 2]
        }
        return Outputs(
            convolved: convolved,
            strided: strided,
            depthwise: depthwise,
            spread: spread,
            volume: volume
        )
    }
}
