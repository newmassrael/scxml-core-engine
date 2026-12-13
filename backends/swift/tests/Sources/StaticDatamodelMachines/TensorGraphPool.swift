// SCE-GENERATED — DO NOT EDIT
// source-hash: c89514eea7b0f36dce00e9fde86e8a0b06db070f6493bfee7c68d25a2da56d48
// source: tensor_graph_pool.scxml
// SCE-MAP: tensor_graph_pool.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The tensor graph `tensor_graph_pool`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphPool.tensorGraphPool(…)`).
public enum TensorGraphPool {
    /// The outputs of the tensor graph `tensor_graph_pool`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `averaged`, i8_t of shape [1, 3, 3, 2].
        public let averaged: [Int8]
        /// `greatest`, i8_t of shape [1, 5, 5, 2].
        public let greatest: [Int8]
        /// `averaged_b`, i16_t of shape [2, 2, 2, 1].
        public let averaged_b: [Int16]
        /// `greatest_b`, i16_t of shape [2, 4, 4, 1].
        public let greatest_b: [Int16]
    }

    /// The tensor graph `tensor_graph_pool`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `a`: `a`, i8_t of shape [1, 5, 5, 2], 50 elements.
    /// - `b`: `b`, i16_t of shape [2, 4, 4, 1], 32 elements.
    public static func tensorGraphPool(_ a: [Int8], _ b: [Int16]) -> Outputs {
        Swift.precondition(a.count == 50, "the input a holds 50 elements")
        Swift.precondition(b.count == 32, "the input b holds 32 elements")
        // AVG_POOL2D `averaged`
        var averaged = [Int8](repeating: 0, count: 18)
        for sce_o in 0..<18 {
            let sce_top = sce_o / 6 * 2
            let sce_left = sce_o / 2 % 3 * 2
            var sce_acc: Int64 = 0
            for sce_y in sce_top..<(sce_top + 3) {
                for sce_x in sce_left..<(sce_left + 3) {
                    if sce_y >= 1 && sce_y < 6 && sce_x >= 1 && sce_x < 6 {
                        let sce_value = Int64(a[sce_o % 2 + sce_y * 10 + sce_x * 2 - 12])
                        sce_acc += sce_value - 3
                    }
                }
            }
            let sce_position = sce_o / 2
            let sce_scaled: Int64 = sce_acc * ([1073741825, 1431655766, 1073741825, 1431655766, 1908874355, 1431655766, 1073741825, 1431655766, 1073741825] as [Int64])[sce_position] + ([2147483648, 4294967296, 2147483648, 4294967296, 8589934592, 4294967296, 2147483648, 4294967296, 2147483648] as [Int64])[sce_position]
            let sce_result: Int64 = (sce_scaled >> ([32, 33, 32, 33, 34, 33, 32, 33, 32] as [Int64])[sce_position]) - 2
            let sce_clipped: Int64 = sce_result < -128 ? -128 : (sce_result > 127 ? 127 : sce_result)
            averaged[sce_o] = Int8(truncatingIfNeeded: sce_clipped)
        }
        // MAX_POOL2D `greatest`
        var greatest = [Int8](repeating: 0, count: 50)
        for sce_o in 0..<50 {
            let sce_top = sce_o / 10
            let sce_left = sce_o / 2 % 5
            var sce_acc: Int64 = -128
            for sce_y in sce_top..<(sce_top + 2) {
                for sce_x in sce_left..<(sce_left + 2) {
                    if sce_y < 5 && sce_x < 5 {
                        let sce_value = Int64(a[sce_o % 2 + sce_y * 10 + sce_x * 2])
                        if sce_value > sce_acc {
                            sce_acc = sce_value
                        }
                    }
                }
            }
            greatest[sce_o] = Int8(truncatingIfNeeded: sce_acc)
        }
        // AVG_POOL2D `averaged_b`
        var averaged_b = [Int16](repeating: 0, count: 8)
        for sce_o in 0..<8 {
            let sce_top = sce_o / 2 % 2 * 2
            let sce_left = sce_o % 2 * 2
            var sce_acc: Int64 = 0
            for sce_y in sce_top..<(sce_top + 2) {
                for sce_x in sce_left..<(sce_left + 2) {
                    do {
                        let sce_value = Int64(b[sce_o / 4 * 16 + sce_y * 4 + sce_x])
                        sce_acc += sce_value
                    }
                }
            }
            let sce_scaled: Int64 = sce_acc * 1073741825 + 2147483648
            let sce_result: Int64 = (sce_scaled >> 32)
            let sce_clipped: Int64 = sce_result < -32768 ? -32768 : (sce_result > 32767 ? 32767 : sce_result)
            averaged_b[sce_o] = Int16(truncatingIfNeeded: sce_clipped)
        }
        // MAX_POOL2D `greatest_b`
        var greatest_b = [Int16](repeating: 0, count: 32)
        for sce_o in 0..<32 {
            let sce_top = sce_o / 4 % 4
            let sce_left = sce_o % 4
            var sce_acc: Int64 = -32768
            for sce_y in sce_top..<(sce_top + 3) {
                for sce_x in sce_left..<(sce_left + 3) {
                    if sce_y >= 1 && sce_y < 5 && sce_x >= 1 && sce_x < 5 {
                        let sce_value = Int64(b[sce_o / 16 * 16 + sce_y * 4 + sce_x - 5])
                        if sce_value > sce_acc {
                            sce_acc = sce_value
                        }
                    }
                }
            }
            greatest_b[sce_o] = Int16(truncatingIfNeeded: sce_acc)
        }
        return Outputs(
            averaged: averaged,
            greatest: greatest,
            averaged_b: averaged_b,
            greatest_b: greatest_b
        )
    }
}
