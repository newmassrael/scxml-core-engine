// SCE-GENERATED — DO NOT EDIT
// source-hash: 10743761861ac59fb8456d66ccccaa22cc3b6a642b6285df4a9dff5eb0462b94
// source: tensor_graph_reduce_cast.scxml
// SCE-MAP: tensor_graph_reduce_cast.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_reduce_cast`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphReduceCast.tensorGraphReduceCast(…)`).
public enum TensorGraphReduceCast {
    /// The outputs of the tensor graph `tensor_graph_reduce_cast`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `most`, i8_t of shape [2, 1].
        public let most: [Int8]
        /// `least`, i8_t of shape [1, 3].
        public let least: [Int8]
        /// `total`, i32_t of shape [2, 1].
        public let total: [Int32]
        /// `column`, i32_t of shape [1, 3].
        public let column: [Int32]
        /// `all_p`, bool_t of shape [2, 1].
        public let all_p: [Bool]
        /// `any_p`, bool_t of shape [1, 3].
        public let any_p: [Bool]
        /// `narrow`, i8_t of shape [1, 4].
        public let narrow: [Int8]
        /// `flags`, bool_t of shape [1, 4].
        public let flags: [Bool]
        /// `narrow16`, i16_t of shape [1, 4].
        public let narrow16: [Int16]
        /// `widened`, i32_t of shape [2, 3].
        public let widened: [Int32]
        /// `zero_extended`, i16_t of shape [2, 3].
        public let zero_extended: [Int16]
        /// `counted`, i32_t of shape [2, 3].
        public let counted: [Int32]
    }

    /// The tensor graph `tensor_graph_reduce_cast`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `x`: `x`, i8_t of shape [2, 3], 6 elements.
    /// - `s`: `s`, i32_t of shape [2, 3], 6 elements, each from -1000 to 1000.
    /// - `w`: `w`, i32_t of shape [1, 4], 4 elements.
    /// - `p`: `p`, bool_t of shape [2, 3], 6 elements.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphReduceCast(_ x: [Int8], _ s: [Int32], _ w: [Int32], _ p: [Bool]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(x.count == 6, "the input x holds 6 elements")
        Swift.precondition(s.count == 6, "the input s holds 6 elements")
        Swift.precondition(w.count == 4, "the input w holds 4 elements")
        Swift.precondition(p.count == 6, "the input p holds 6 elements")
        for sce_e in 0..<6 {
            if s[sce_e] < -1000 || s[sce_e] > 1000 {
                throw AlgorithmError.precondition
            }
        }
        // REDUCE_MAX `most`
        var most = [Int8](repeating: 0, count: 2)
        for sce_o in 0..<2 {
            var sce_acc: Int64 = -128
            for sce_i in 0..<3 {
                let sce_value = Int64(x[sce_o * 3 + sce_i])
                if sce_value > sce_acc {
                    sce_acc = sce_value
                }
            }
            most[sce_o] = Int8(truncatingIfNeeded: sce_acc)
        }
        // REDUCE_MIN `least`
        var least = [Int8](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            var sce_acc: Int64 = 127
            for sce_i in 0..<2 {
                let sce_value = Int64(x[sce_o + sce_i * 3])
                if sce_value < sce_acc {
                    sce_acc = sce_value
                }
            }
            least[sce_o] = Int8(truncatingIfNeeded: sce_acc)
        }
        // REDUCE_SUM `total`
        var total = [Int32](repeating: 0, count: 2)
        for sce_o in 0..<2 {
            var sce_acc: Int64 = 0
            for sce_i in 0..<3 {
                let sce_value = Int64(s[sce_o * 3 + sce_i])
                sce_acc += sce_value
            }
            total[sce_o] = Int32(truncatingIfNeeded: sce_acc)
        }
        // REDUCE_SUM `column`
        var column = [Int32](repeating: 0, count: 3)
        for sce_o in 0..<3 {
            var sce_acc: Int64 = 0
            for sce_i in 0..<2 {
                let sce_value = Int64(s[sce_o + sce_i * 3])
                sce_acc += sce_value
            }
            column[sce_o] = Int32(truncatingIfNeeded: sce_acc)
        }
        // REDUCE_ALL `all_p`
        var all_p = [Bool](repeating: false, count: 2)
        for sce_o in 0..<2 {
            var sce_acc = true
            for sce_i in 0..<3 {
                let sce_value = p[sce_o * 3 + sce_i]
                sce_acc = sce_acc && sce_value
            }
            all_p[sce_o] = sce_acc
        }
        // REDUCE_ANY `any_p`
        var any_p = [Bool](repeating: false, count: 3)
        for sce_o in 0..<3 {
            var sce_acc = false
            for sce_i in 0..<2 {
                let sce_value = p[sce_o + sce_i * 3]
                sce_acc = sce_acc || sce_value
            }
            any_p[sce_o] = sce_acc
        }
        // CAST `narrow`
        var narrow = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            let sce_r: Int64 = (((sce_a) & 255) ^ 128) - 128
            narrow[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // CAST `flags`
        var flags = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            flags[sce_o] = sce_a != 0
        }
        // CAST `narrow16`
        var narrow16 = [Int16](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            let sce_r: Int64 = (((sce_a) & 65535) ^ 32768) - 32768
            narrow16[sce_o] = Int16(truncatingIfNeeded: sce_r)
        }
        // CAST `widened`
        var widened = [Int32](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_r: Int64 = sce_a
            widened[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // CAST `zero_extended`
        var zero_extended = [Int16](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_r: Int64 = sce_a & 255
            zero_extended[sce_o] = Int16(truncatingIfNeeded: sce_r)
        }
        // CAST `counted`
        var counted = [Int32](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            let sce_a = p[sce_o]
            let sce_r: Int64 = sce_a ? 1 : 0
            counted[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        return Outputs(
            most: most,
            least: least,
            total: total,
            column: column,
            all_p: all_p,
            any_p: any_p,
            narrow: narrow,
            flags: flags,
            narrow16: narrow16,
            widened: widened,
            zero_extended: zero_extended,
            counted: counted
        )
    }
}
