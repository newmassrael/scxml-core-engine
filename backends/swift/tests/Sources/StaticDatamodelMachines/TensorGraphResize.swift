// SCE-GENERATED — DO NOT EDIT
// source-hash: e19f62f83cbf63e7060061f7f8367270c229bce4aedc35e5736165b8f3e22a03
// source: tensor_graph_resize.scxml
// SCE-MAP: tensor_graph_resize.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The tensor graph `tensor_graph_resize`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphResize.tensorGraphResize(…)`).
public enum TensorGraphResize {
    /// The outputs of the tensor graph `tensor_graph_resize`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `near`, i8_t of shape [1, 7, 8, 2].
        public let near: [Int8]
        /// `blend`, i32_t of shape [1, 5, 6, 2].
        public let blend: [Int32]
        /// `shifted`, i32_t of shape [1, 5, 6, 2].
        public let shifted: [Int32]
        /// `shrunk`, i16_t of shape [1, 3, 3, 1].
        public let shrunk: [Int16]
    }

    /// The tensor graph `tensor_graph_resize`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `a`: `a`, i8_t of shape [1, 3, 4, 2], 24 elements.
    /// - `c`: `c`, i16_t of shape [1, 5, 4, 1], 20 elements.
    public static func tensorGraphResize(_ a: [Int8], _ c: [Int16]) -> Outputs {
        Swift.precondition(a.count == 24, "the input a holds 24 elements")
        Swift.precondition(c.count == 20, "the input c holds 20 elements")
        // RESIZE `near`
        var near = [Int8](repeating: 0, count: 112)
        for sce_o in 0..<112 {
            let sce_ys = sce_o / 16 * 2 + 3
            let sce_yq = sce_ys / 4
            let sce_y = Swift.max(sce_yq, 1) - 1
            let sce_xs = sce_o / 2 % 8 * 2 + 5
            let sce_xq = sce_xs / 4
            let sce_x = sce_xq - 1
            near[sce_o] = a[sce_o % 2 + sce_y * 8 + sce_x * 2]
        }
        // RESIZE `blend`
        var blend = [Int32](repeating: 0, count: 60)
        for sce_o in 0..<60 {
            let sce_ys = sce_o / 12 + 2
            let sce_yq = sce_ys / 2
            let sce_y0 = sce_yq - 1
            let sce_y1 = Swift.min(sce_yq, 2)
            let sce_dy = Int32(sce_ys % 2)
            let sce_wy = 2 - sce_dy
            let sce_xs = sce_o / 2 % 6 * 2 + 3
            let sce_xq = sce_xs / 3
            let sce_x0 = sce_xq - 1
            let sce_x1 = Swift.min(sce_xq, 3)
            let sce_dx = Int32(sce_xs % 3)
            let sce_wx = 3 - sce_dx
            var sce_sum: Int32 = Int32(a[sce_o % 2 + sce_y0 * 8 + sce_x0 * 2]) * sce_wy * sce_wx
            sce_sum += Int32(a[sce_o % 2 + sce_y0 * 8 + sce_x1 * 2]) * sce_wy * sce_dx
            sce_sum += Int32(a[sce_o % 2 + sce_y1 * 8 + sce_x0 * 2]) * sce_dy * sce_wx
            sce_sum += Int32(a[sce_o % 2 + sce_y1 * 8 + sce_x1 * 2]) * sce_dy * sce_dx
            blend[sce_o] = sce_sum
        }
        // RESIZE `shifted`
        var shifted = [Int32](repeating: 0, count: 60)
        for sce_o in 0..<60 {
            let sce_ys = sce_o / 12 * 2 + 2
            let sce_yq = sce_ys / 3
            let sce_y0 = Swift.max(sce_yq, 1) - 1
            let sce_y1 = Swift.min(sce_yq, 2)
            let sce_dy = Int32(sce_ys % 3)
            let sce_wy = 3 - sce_dy
            let sce_xs = sce_o / 2 % 6 * 2 + 2
            let sce_xq = sce_xs / 3
            let sce_x0 = Swift.max(sce_xq, 1) - 1
            let sce_x1 = Swift.min(sce_xq, 3)
            let sce_dx = Int32(sce_xs % 3)
            let sce_wx = 3 - sce_dx
            var sce_sum: Int32 = Int32(a[sce_o % 2 + sce_y0 * 8 + sce_x0 * 2]) * sce_wy * sce_wx
            sce_sum += Int32(a[sce_o % 2 + sce_y0 * 8 + sce_x1 * 2]) * sce_wy * sce_dx
            sce_sum += Int32(a[sce_o % 2 + sce_y1 * 8 + sce_x0 * 2]) * sce_dy * sce_wx
            sce_sum += Int32(a[sce_o % 2 + sce_y1 * 8 + sce_x1 * 2]) * sce_dy * sce_dx
            shifted[sce_o] = sce_sum
        }
        // RESIZE `shrunk`
        var shrunk = [Int16](repeating: 0, count: 9)
        for sce_o in 0..<9 {
            let sce_ys = sce_o / 3 * 2 + 1
            let sce_yq = sce_ys
            let sce_y = sce_yq - 1
            let sce_xs = sce_o % 3 * 3 + 4
            let sce_xq = sce_xs / 2
            let sce_xl = sce_xq - 1
            let sce_x = Swift.min(sce_xl, 3)
            shrunk[sce_o] = c[sce_y * 4 + sce_x]
        }
        return Outputs(
            near: near,
            blend: blend,
            shifted: shifted,
            shrunk: shrunk
        )
    }
}
