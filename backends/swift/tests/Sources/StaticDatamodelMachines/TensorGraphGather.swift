// SCE-GENERATED — DO NOT EDIT
// source-hash: d35171b4e818e1053fbe12edb8f83feef44b30fb51c31e241e7da43feb54e8a8
// source: tensor_graph_gather.scxml
// SCE-MAP: tensor_graph_gather.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_gather`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphGather.tensorGraphGather(…)`).
public enum TensorGraphGather {
    /// The outputs of the tensor graph `tensor_graph_gather`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `gathered`, i8_t of shape [2, 4, 3].
        public let gathered: [Int8]
        /// `gathered_p`, bool_t of shape [1, 4, 2].
        public let gathered_p: [Bool]
        /// `scattered`, i16_t of shape [1, 5, 2].
        public let scattered: [Int16]
        /// `scattered_d`, i32_t of shape [2, 3, 1].
        public let scattered_d: [Int32]
    }

    /// The least value of each element of the input `e`.
    private static let SCE_LEAST_E: [Int32] = [0, 2, 0, 2]

    /// The most value of each element of the input `e`.
    private static let SCE_MOST_E: [Int32] = [1, 2, 0, 2]

    /// The CONST `rows_at`.
    private static let ROWS_AT: [Int32] = [3, 0]

    /// The tensor graph `tensor_graph_gather`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `v`: `v`, i8_t of shape [2, 4, 3], 24 elements.
    /// - `g`: `g`, i32_t of shape [2, 2], 4 elements, each from 0 to 2.
    /// - `p`: `p`, bool_t of shape [1, 3, 2], 6 elements.
    /// - `h`: `h`, i32_t of shape [1, 4], 4 elements, each from 0 to 2.
    /// - `w`: `w`, i16_t of shape [1, 5, 2], 10 elements.
    /// - `u`: `u`, i16_t of shape [1, 4, 2], 8 elements.
    /// - `d`: `d`, i32_t of shape [2, 3, 1], 6 elements.
    /// - `e`: `e`, i32_t of shape [2, 2], 4 elements, each from its value in `SCE_LEAST_E` to its value in `SCE_MOST_E`.
    /// - `f`: `f`, i32_t of shape [2, 2, 1], 4 elements.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphGather(_ v: [Int8], _ g: [Int32], _ p: [Bool], _ h: [Int32], _ w: [Int16], _ u: [Int16], _ d: [Int32], _ e: [Int32], _ f: [Int32]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(v.count == 24, "the input v holds 24 elements")
        Swift.precondition(g.count == 4, "the input g holds 4 elements")
        Swift.precondition(p.count == 6, "the input p holds 6 elements")
        Swift.precondition(h.count == 4, "the input h holds 4 elements")
        Swift.precondition(w.count == 10, "the input w holds 10 elements")
        Swift.precondition(u.count == 8, "the input u holds 8 elements")
        Swift.precondition(d.count == 6, "the input d holds 6 elements")
        Swift.precondition(e.count == 4, "the input e holds 4 elements")
        Swift.precondition(f.count == 4, "the input f holds 4 elements")
        for sce_e in 0..<4 {
            if g[sce_e] < 0 || g[sce_e] > 2 {
                throw AlgorithmError.precondition
            }
        }
        for sce_e in 0..<4 {
            if h[sce_e] < 0 || h[sce_e] > 2 {
                throw AlgorithmError.precondition
            }
        }
        for sce_e in 0..<4 {
            if e[sce_e] < SCE_LEAST_E[sce_e] || e[sce_e] > SCE_MOST_E[sce_e] {
                throw AlgorithmError.precondition
            }
        }
        // GATHER `gathered`
        var gathered = [Int8](repeating: 0, count: 24)
        for sce_o in 0..<24 {
            let sce_k = Int(g[sce_o / 6])
            gathered[sce_o] = v[sce_o / 12 * 12 + sce_o % 6 + sce_k * 3]
        }
        // GATHER `gathered_p`
        var gathered_p = [Bool](repeating: false, count: 8)
        for sce_o in 0..<8 {
            let sce_k = Int(h[sce_o / 2])
            gathered_p[sce_o] = p[sce_o % 2 + sce_k * 2]
        }
        // SCATTER `scattered`
        var scattered = [Int16](repeating: 0, count: 10)
        for sce_o in 0..<10 {
            scattered[sce_o] = w[sce_o]
            for sce_i in 0..<4 {
                if Int(ROWS_AT[sce_i / 2]) + sce_i % 2 == sce_o / 2 {
                    scattered[sce_o] = u[sce_o % 2 + sce_i * 2]
                    break
                }
            }
        }
        // SCATTER `scattered_d`
        var scattered_d = [Int32](repeating: 0, count: 6)
        for sce_o in 0..<6 {
            scattered_d[sce_o] = d[sce_o]
            for sce_i in 0..<2 {
                if Int(e[sce_o / 3 * 2 + sce_i]) == sce_o % 3 {
                    scattered_d[sce_o] = f[sce_o / 3 * 2 + sce_i]
                    break
                }
            }
        }
        return Outputs(
            gathered: gathered,
            gathered_p: gathered_p,
            scattered: scattered,
            scattered_d: scattered_d
        )
    }
}
