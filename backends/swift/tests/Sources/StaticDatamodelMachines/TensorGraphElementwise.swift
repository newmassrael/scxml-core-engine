// SCE-GENERATED — DO NOT EDIT
// source-hash: 32238447ffa015470f08397c7b7291a4f8dd44d70c4aecaeb2a7158de22de071
// source: tensor_graph_elementwise.scxml
// SCE-MAP: tensor_graph_elementwise.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="tensor-graph")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The tensor graph `tensor_graph_elementwise`, a caseless enum of the module, as an
/// algorithm's is: a call is qualified by it
/// (`TensorGraphElementwise.tensorGraphElementwise(…)`).
public enum TensorGraphElementwise {
    /// The outputs of the tensor graph `tensor_graph_elementwise`, each graph output's
    /// elements in row-major order.
    public struct Outputs: Equatable, Sendable {
        /// `diff`, i32_t of shape [1, 4].
        public let diff: [Int32]
        /// `hi`, i32_t of shape [1, 4].
        public let hi: [Int32]
        /// `lo`, i32_t of shape [1, 4].
        public let lo: [Int32]
        /// `quot`, i32_t of shape [1, 4].
        public let quot: [Int32]
        /// `scaled`, i32_t of shape [1, 4].
        public let scaled: [Int32]
        /// `wrapped`, i32_t of shape [1, 2].
        public let wrapped: [Int32]
        /// `top`, i32_t of shape [1, 2].
        public let top: [Int32]
        /// `square`, i32_t of shape [1, 4].
        public let square: [Int32]
        /// `rounded`, i8_t of shape [1, 4].
        public let rounded: [Int8]
        /// `floored`, i8_t of shape [1, 4].
        public let floored: [Int8]
        /// `left`, i8_t of shape [1, 4].
        public let left: [Int8]
        /// `right`, i8_t of shape [1, 4].
        public let right: [Int8]
        /// `masked`, i16_t of shape [1, 4].
        public let masked: [Int16]
        /// `ored`, i8_t of shape [1, 4].
        public let ored: [Int8]
        /// `flipped`, i16_t of shape [1, 4].
        public let flipped: [Int16]
        /// `inverted`, i8_t of shape [1, 4].
        public let inverted: [Int8]
        /// `zeros`, i32_t of shape [1, 4].
        public let zeros: [Int32]
        /// `magnitude`, i32_t of shape [1, 4].
        public let magnitude: [Int32]
        /// `negated`, i8_t of shape [1, 4].
        public let negated: [Int8]
        /// `negated16`, i16_t of shape [1, 4].
        public let negated16: [Int16]
        /// `eq`, bool_t of shape [1, 4].
        public let eq: [Bool]
        /// `gt`, bool_t of shape [1, 4].
        public let gt: [Bool]
        /// `ge`, bool_t of shape [1, 4].
        public let ge: [Bool]
        /// `both`, bool_t of shape [1, 4].
        public let both: [Bool]
        /// `either`, bool_t of shape [1, 4].
        public let either: [Bool]
        /// `one_of`, bool_t of shape [1, 4].
        public let one_of: [Bool]
        /// `not_p`, bool_t of shape [1, 4].
        public let not_p: [Bool]
        /// `picked`, i8_t of shape [1, 4].
        public let picked: [Int8]
    }

    /// The CONST `w_mask`.
    private static let W_MASK: [Int16] = [4080]

    /// The CONST `fill`.
    private static let FILL: [Int8] = [-7]

    /// The tensor graph `tensor_graph_elementwise`: the function TOSA 1.1.0's integer
    /// profile defines for its operators, on each graph input's elements in
    /// row-major order.
    ///
    /// - `a`: `a`, i32_t of shape [1, 4], 4 elements, each from -1000 to 1000.
    /// - `b`: `b`, i32_t of shape [1, 4], 4 elements, each from 1 to 50.
    /// - `m`: `m`, i32_t of shape [1, 2], 2 elements.
    /// - `x`: `x`, i8_t of shape [1, 4], 4 elements.
    /// - `s`: `s`, i8_t of shape [1, 4], 4 elements, each from 0 to 7.
    /// - `w`: `w`, i16_t of shape [1, 4], 4 elements.
    /// - `p`: `p`, bool_t of shape [1, 4], 4 elements.
    ///
    /// Throws `AlgorithmError.precondition` where an element of an input is
    /// outside its domain.
    public static func tensorGraphElementwise(_ a: [Int32], _ b: [Int32], _ m: [Int32], _ x: [Int8], _ s: [Int8], _ w: [Int16], _ p: [Bool]) throws(AlgorithmError) -> Outputs {
        Swift.precondition(a.count == 4, "the input a holds 4 elements")
        Swift.precondition(b.count == 4, "the input b holds 4 elements")
        Swift.precondition(m.count == 2, "the input m holds 2 elements")
        Swift.precondition(x.count == 4, "the input x holds 4 elements")
        Swift.precondition(s.count == 4, "the input s holds 4 elements")
        Swift.precondition(w.count == 4, "the input w holds 4 elements")
        Swift.precondition(p.count == 4, "the input p holds 4 elements")
        for sce_e in 0..<4 {
            if a[sce_e] < -1000 || a[sce_e] > 1000 {
                throw AlgorithmError.precondition
            }
        }
        for sce_e in 0..<4 {
            if b[sce_e] < 1 || b[sce_e] > 50 {
                throw AlgorithmError.precondition
            }
        }
        for sce_e in 0..<4 {
            if s[sce_e] < 0 || s[sce_e] > 7 {
                throw AlgorithmError.precondition
            }
        }
        // SUB `diff`
        var diff = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            let sce_r: Int64 = sce_a - sce_b
            diff[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MAXIMUM `hi`
        var hi = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            let sce_r: Int64 = sce_a > sce_b ? sce_a : sce_b
            hi[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MINIMUM `lo`
        var lo = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            let sce_r: Int64 = sce_a < sce_b ? sce_a : sce_b
            lo[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // INTDIV `quot`
        var quot = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            let sce_r: Int64 = sce_a / sce_b
            quot[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MUL `scaled`
        var scaled = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            let sce_r: Int64 = (sce_a * sce_b + 4) >> 3
            scaled[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MUL `wrapped`
        var wrapped = [Int32](repeating: 0, count: 2)
        for sce_o in 0..<2 {
            let sce_a: Int64 = Int64(m[sce_o])
            let sce_b: Int64 = Int64(m[sce_o])
            let sce_r: Int64 = (((sce_a * sce_b) & 4294967295) ^ 2147483648) - 2147483648
            wrapped[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MUL `top`
        var top = [Int32](repeating: 0, count: 2)
        for sce_o in 0..<2 {
            let sce_a: Int64 = Int64(m[sce_o])
            let sce_b: Int64 = Int64(m[sce_o])
            let sce_r: Int64 = (((sce_a * sce_b) >> 1) + 2305843009213693952) >> 62
            top[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // MUL `square`
        var square = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(x[sce_o])
            let sce_r: Int64 = sce_a * sce_b
            square[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // ARITHMETIC_RIGHT_SHIFT `rounded`
        var rounded = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(s[sce_o])
            let sce_r: Int64 = (sce_a >> sce_b) + (sce_b > 0 ? (sce_a >> (sce_b - 1)) & 1 : 0)
            rounded[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // ARITHMETIC_RIGHT_SHIFT `floored`
        var floored = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(s[sce_o])
            let sce_r: Int64 = sce_a >> sce_b
            floored[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // LOGICAL_LEFT_SHIFT `left`
        var left = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(s[sce_o])
            let sce_r: Int64 = ((((sce_a & 255) << sce_b) & 255) ^ 128) - 128
            left[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // LOGICAL_RIGHT_SHIFT `right`
        var right = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(s[sce_o])
            let sce_r: Int64 = ((((sce_a & 255) >> sce_b) & 255) ^ 128) - 128
            right[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // BITWISE_AND `masked`
        var masked = [Int16](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            let sce_b: Int64 = Int64(W_MASK[0])
            let sce_r: Int64 = sce_a & sce_b
            masked[sce_o] = Int16(truncatingIfNeeded: sce_r)
        }
        // BITWISE_OR `ored`
        var ored = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_b: Int64 = Int64(s[sce_o])
            let sce_r: Int64 = sce_a | sce_b
            ored[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // BITWISE_XOR `flipped`
        var flipped = [Int16](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            let sce_b: Int64 = Int64(W_MASK[0])
            let sce_r: Int64 = sce_a ^ sce_b
            flipped[sce_o] = Int16(truncatingIfNeeded: sce_r)
        }
        // BITWISE_NOT `inverted`
        var inverted = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_r: Int64 = ~sce_a
            inverted[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // CLZ `zeros`
        var zeros = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_r: Int64 = Int64((sce_a & 4294967295).leadingZeroBitCount) - 32
            zeros[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // ABS `magnitude`
        var magnitude = [Int32](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_r: Int64 = sce_a < 0 ? -sce_a : sce_a
            magnitude[sce_o] = Int32(truncatingIfNeeded: sce_r)
        }
        // NEGATE `negated`
        var negated = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(x[sce_o])
            let sce_value: Int64 = 1 - sce_a
            let sce_r: Int64 = sce_value < -128 ? -128 : (sce_value > 127 ? 127 : sce_value)
            negated[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        // NEGATE `negated16`
        var negated16 = [Int16](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(w[sce_o])
            let sce_value: Int64 = 0 - sce_a
            let sce_r: Int64 = sce_value < -32768 ? -32768 : (sce_value > 32767 ? 32767 : sce_value)
            negated16[sce_o] = Int16(truncatingIfNeeded: sce_r)
        }
        // EQUAL `eq`
        var eq = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            eq[sce_o] = sce_a == sce_b
        }
        // GREATER `gt`
        var gt = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            gt[sce_o] = sce_a > sce_b
        }
        // GREATER_EQUAL `ge`
        var ge = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a: Int64 = Int64(a[sce_o])
            let sce_b: Int64 = Int64(b[sce_o])
            ge[sce_o] = sce_a >= sce_b
        }
        // LOGICAL_AND `both`
        var both = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a = p[sce_o]
            let sce_b = gt[sce_o]
            both[sce_o] = sce_a && sce_b
        }
        // LOGICAL_OR `either`
        var either = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a = p[sce_o]
            let sce_b = eq[sce_o]
            either[sce_o] = sce_a || sce_b
        }
        // LOGICAL_XOR `one_of`
        var one_of = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a = p[sce_o]
            let sce_b = ge[sce_o]
            one_of[sce_o] = sce_a != sce_b
        }
        // LOGICAL_NOT `not_p`
        var not_p = [Bool](repeating: false, count: 4)
        for sce_o in 0..<4 {
            let sce_a = p[sce_o]
            not_p[sce_o] = !sce_a
        }
        // SELECT `picked`
        var picked = [Int8](repeating: 0, count: 4)
        for sce_o in 0..<4 {
            let sce_a = p[sce_o]
            let sce_b: Int64 = Int64(x[sce_o])
            let sce_c: Int64 = Int64(FILL[0])
            let sce_r: Int64 = sce_a ? sce_b : sce_c
            picked[sce_o] = Int8(truncatingIfNeeded: sce_r)
        }
        return Outputs(
            diff: diff,
            hi: hi,
            lo: lo,
            quot: quot,
            scaled: scaled,
            wrapped: wrapped,
            top: top,
            square: square,
            rounded: rounded,
            floored: floored,
            left: left,
            right: right,
            masked: masked,
            ored: ored,
            flipped: flipped,
            inverted: inverted,
            zeros: zeros,
            magnitude: magnitude,
            negated: negated,
            negated16: negated16,
            eq: eq,
            gt: gt,
            ge: ge,
            both: both,
            either: either,
            one_of: one_of,
            not_p: not_p,
            picked: picked
        )
    }
}
