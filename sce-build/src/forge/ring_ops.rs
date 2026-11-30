// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The ring operations of the integers, `+ − ×` and negation, and the rules
//! that bring their exact result into a fixed width (docs/adr/0063); and the
//! lattice operations `max` and `min` of an integer type, which need no rule.
//!
//! ℤ is closed under these four, so each has an exact result `e` on every
//! input. An integer type `T` of width `W` holds `[m, M]`, and an operation
//! of `T` is `e` reduced into that range by one of three rules:
//!
//! - **checked** (`+ - *` and unary `-` as written, SCE_FORGE.md §3.4.1):
//!   `e` where `m ≤ e ≤ M`, and no value — the failure `overflow` —
//!   otherwise;
//! - **wrapping**: the `r ∈ [m, M]` with `r ≡ e (mod 2^W)`, the quotient map
//!   onto ℤ/2^Wℤ with the representative `T` holds (two's complement for a
//!   signed `T`);
//! - **saturating**: `max(m, min(M, e))`.
//!
//! The last two are total, and an author names them in an expression with
//! eight names of [`VOCABULARY`]. Every integer type is totally ordered, so
//! the greater and the lesser of two of its values ([`LatticeOp`]) are total
//! too, and are always one of the two: they never leave the type, and the
//! last two names of the vocabulary name them. This module is the one
//! definition the parser, the build-time fold ([`crate::forge::const_fold`])
//! and the interval analysis ([`crate::forge::int_ranges`]) read; each
//! backend's runtime implements the same definition for its own types.
//!
//! Every value here is an `i128`. The bounds of every type SCE declares and
//! the exact sum or difference of two of its values fit; the exact product of
//! two `uint64` values does not, and is computed as an unsigned 128-bit one.

/// A ring operation of ℤ: the four operations whose exact result always
/// exists. Division is not one — `a / 0` has none — so it has no wrapping or
/// saturating form (docs/adr/0063, section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RingOp {
    Add,
    Sub,
    Mul,
    Neg,
}

impl RingOp {
    /// How many operands the operation takes.
    pub(crate) fn arity(self) -> usize {
        match self {
            Self::Neg => 1,
            Self::Add | Self::Sub | Self::Mul => 2,
        }
    }

    /// The operation's name in every runtime's helper families (`add`,
    /// `sub`, `mul`, `neg`), which the checked family shares.
    pub(crate) fn helper(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Neg => "neg",
        }
    }
}

/// How an operation's exact result is brought into its type when the author
/// names the rule: the two total reductions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverflowRule {
    Wrapping,
    Saturating,
}

impl OverflowRule {
    /// The rule's name in every runtime's helper families
    /// (`wrapping_sub`, `WrappingSubUint32`, `SceWrapping.sub`, …).
    pub(crate) fn helper(self) -> &'static str {
        match self {
            Self::Wrapping => "wrapping",
            Self::Saturating => "saturating",
        }
    }
}

/// A lattice operation of an integer type: the greater or the lesser of two of
/// its values. The order of an integer type is total, so each is defined on
/// every pair and its value is one of its operands: it never leaves the type
/// and is brought into it by no rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LatticeOp {
    Max,
    Min,
}

impl LatticeOp {
    /// The operation's name in every runtime's helper families (`max`,
    /// `min`), the one its vocabulary name spells too.
    pub(crate) fn helper(self) -> &'static str {
        match self {
            Self::Max => "max",
            Self::Min => "min",
        }
    }

    /// The greater or the lesser of `a` and `b`.
    pub(crate) fn apply(self, a: i128, b: i128) -> i128 {
        match self {
            Self::Max => a.max(b),
            Self::Min => a.min(b),
        }
    }

    /// The values the operation takes over the operand ranges `l` and `r`.
    /// Each operation is monotone in each operand, so the image of a box of
    /// operands is the operation of its two least corners up to the operation
    /// of its two greatest, and every value between is taken.
    pub(crate) fn image(self, l: (i128, i128), r: (i128, i128)) -> (i128, i128) {
        (self.apply(l.0, r.0), self.apply(l.1, r.1))
    }
}

/// An operation of the expression vocabulary that never fails: a ring
/// operation under the rule the author names, or a lattice operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TotalOp {
    Ring(RingOp, OverflowRule),
    Lattice(LatticeOp),
}

impl TotalOp {
    /// How many operands the operation takes.
    pub(crate) fn arity(self) -> usize {
        match self {
            Self::Ring(op, _) => op.arity(),
            Self::Lattice(_) => 2,
        }
    }

    /// Whether the operation is one of a type that holds `[lo, hi]`: every
    /// one is but the saturating negation of an unsigned type, whose value
    /// does not depend on its operand.
    pub(crate) fn admits(self, lo: i128) -> bool {
        !(self == Self::Ring(RingOp::Neg, OverflowRule::Saturating) && lo >= 0)
    }

    /// The operation of `a` and `b` (`b` unread for a negation) in the type
    /// `[lo, hi]`. `a` and `b` lie in the type.
    pub(crate) fn apply(self, bounds: (i128, i128), a: i128, b: i128) -> i128 {
        match self {
            Self::Ring(op, rule) => apply(op, rule, bounds, a, b),
            Self::Lattice(op) => op.apply(a, b),
        }
    }

    /// The values the operation takes over the operand ranges `l` and `r`
    /// (`r` unread for a negation), in the type `[lo, hi]`: the exact image
    /// the interval analysis's transfer is.
    pub(crate) fn image(
        self,
        bounds: (i128, i128),
        l: (i128, i128),
        r: (i128, i128),
    ) -> (i128, i128) {
        match self {
            Self::Ring(op, rule) => image(op, rule, bounds, l, r),
            Self::Lattice(op) => op.image(l, r),
        }
    }
}

/// The names of the expression vocabulary that never fail: eight ring
/// operations, each under one rule, and the two lattice operations. A
/// saturating negation of an unsigned value is 0 for every input, so
/// `saturatingNeg` is refused for an unsigned type where it is written
/// ([`TotalOp::admits`]) rather than missing from the table.
pub(crate) const VOCABULARY: [(&str, TotalOp); 10] = [
    (
        "wrappingAdd",
        TotalOp::Ring(RingOp::Add, OverflowRule::Wrapping),
    ),
    (
        "wrappingSub",
        TotalOp::Ring(RingOp::Sub, OverflowRule::Wrapping),
    ),
    (
        "wrappingMul",
        TotalOp::Ring(RingOp::Mul, OverflowRule::Wrapping),
    ),
    (
        "wrappingNeg",
        TotalOp::Ring(RingOp::Neg, OverflowRule::Wrapping),
    ),
    (
        "saturatingAdd",
        TotalOp::Ring(RingOp::Add, OverflowRule::Saturating),
    ),
    (
        "saturatingSub",
        TotalOp::Ring(RingOp::Sub, OverflowRule::Saturating),
    ),
    (
        "saturatingMul",
        TotalOp::Ring(RingOp::Mul, OverflowRule::Saturating),
    ),
    (
        "saturatingNeg",
        TotalOp::Ring(RingOp::Neg, OverflowRule::Saturating),
    ),
    ("max", TotalOp::Lattice(LatticeOp::Max)),
    ("min", TotalOp::Lattice(LatticeOp::Min)),
];

/// The operation a vocabulary name stands for.
pub(crate) fn lookup(name: &str) -> Option<TotalOp> {
    VOCABULARY
        .iter()
        .find(|(spelled, _)| *spelled == name)
        .map(|&(_, op)| op)
}

/// The vocabulary name of `op`, as the author writes it and a refusal quotes
/// it.
pub(crate) fn name(op: TotalOp) -> &'static str {
    VOCABULARY
        .iter()
        .find(|&&(_, o)| o == op)
        .map(|&(spelled, _)| spelled)
        .expect("every ring operation has a name under every rule, and every lattice one a name")
}

/// `op` of `a` and `b` (`b` unread for a negation) in the type `[lo, hi]`,
/// under `rule`. `a` and `b` lie in the type.
pub(crate) fn apply(
    op: RingOp,
    rule: OverflowRule,
    (lo, hi): (i128, i128),
    a: i128,
    b: i128,
) -> i128 {
    let exact = match op {
        RingOp::Add => a.checked_add(b),
        RingOp::Sub => a.checked_sub(b),
        RingOp::Mul => a.checked_mul(b),
        RingOp::Neg => a.checked_neg(),
    };
    match exact {
        Some(e) => reduce(rule, (lo, hi), e),
        // Only a product of two `uint64` values leaves `i128`, and both are
        // non-negative: its exact value is the unsigned 128-bit product.
        None => {
            let (a, b) = (unsigned(a), unsigned(b));
            match rule {
                // 2^W divides 2^128, so the product modulo 2^128 is the
                // product modulo 2^W.
                OverflowRule::Wrapping => {
                    let span = unsigned(hi - lo + 1);
                    i128::try_from(a.wrapping_mul(b) % span).expect("a residue fits the type") + lo
                }
                OverflowRule::Saturating => hi,
            }
        }
    }
}

fn unsigned(v: i128) -> u128 {
    u128::try_from(v).expect("only a product of two non-negative uint64 values leaves i128")
}

/// The exact value `e` brought into `[lo, hi]` by `rule`.
pub(crate) fn reduce(rule: OverflowRule, (lo, hi): (i128, i128), e: i128) -> i128 {
    match rule {
        OverflowRule::Wrapping => (e - lo).rem_euclid(hi - lo + 1) + lo,
        OverflowRule::Saturating => e.clamp(lo, hi),
    }
}

/// The exact results of `op` over the operand ranges `l` and `r` (`r` unread
/// for a negation), as an interval. Each operation is monotone in each
/// operand over a box of operands, so its extremes are at the corners. A
/// corner past `i128` is held at `i128`'s bound, which keeps the interval a
/// superset of the exact one: only a product of two `uint64` ranges reaches
/// one.
pub(crate) fn exact_range(op: RingOp, l: (i128, i128), r: (i128, i128)) -> (i128, i128) {
    match op {
        RingOp::Add => (l.0.saturating_add(r.0), l.1.saturating_add(r.1)),
        RingOp::Sub => (l.0.saturating_sub(r.1), l.1.saturating_sub(r.0)),
        RingOp::Neg => (l.1.saturating_neg(), l.0.saturating_neg()),
        RingOp::Mul => {
            let corners = [
                l.0.saturating_mul(r.0),
                l.0.saturating_mul(r.1),
                l.1.saturating_mul(r.0),
                l.1.saturating_mul(r.1),
            ];
            (
                corners.into_iter().min().expect("four corners"),
                corners.into_iter().max().expect("four corners"),
            )
        }
    }
}

/// The values `op` under `rule` takes over the operand ranges `l` and `r`, in
/// the type `[lo, hi]`: the exact image of the interval analysis's transfer
/// (docs/adr/0063, section 5).
///
/// Saturation is monotone, so the clamped ends bound its image exactly. A
/// wrap moves every exact value by a multiple of `2^W`; where the whole exact
/// range lies in one window `[m + k·2^W, M + k·2^W]` every value moves by the
/// same `k·2^W` and the range moves whole, and otherwise the image is the
/// whole type (the wrapped-interval treatment of Navas et al., APLAS 2012,
/// restricted to one interval per value).
pub(crate) fn image(
    op: RingOp,
    rule: OverflowRule,
    (lo, hi): (i128, i128),
    l: (i128, i128),
    r: (i128, i128),
) -> (i128, i128) {
    let (elo, ehi) = exact_range(op, l, r);
    match rule {
        OverflowRule::Saturating => (elo.clamp(lo, hi), ehi.clamp(lo, hi)),
        OverflowRule::Wrapping => {
            // An end held at `i128`'s bound is not the exact one, and its
            // window cannot be read from it.
            if elo == i128::MIN || ehi == i128::MAX {
                return (lo, hi);
            }
            let span = hi - lo + 1;
            let k = (elo - lo).div_euclid(span);
            if (ehi - lo).div_euclid(span) == k {
                (elo - k * span, ehi - k * span)
            } else {
                (lo, hi)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const U8: (i128, i128) = (0, 255);
    const I8: (i128, i128) = (-128, 127);
    const U64: (i128, i128) = (0, u64::MAX as i128);
    const I64: (i128, i128) = (i64::MIN as i128, i64::MAX as i128);

    #[test]
    fn every_name_is_one_operation_under_one_rule() {
        for (spelled, op) in VOCABULARY {
            assert_eq!(lookup(spelled), Some(op));
            assert_eq!(name(op), spelled);
        }
        for op in [RingOp::Add, RingOp::Sub, RingOp::Mul, RingOp::Neg] {
            for rule in [OverflowRule::Wrapping, OverflowRule::Saturating] {
                assert!(lookup(name(TotalOp::Ring(op, rule))).is_some());
            }
        }
        assert_eq!(lookup("max"), Some(TotalOp::Lattice(LatticeOp::Max)));
        assert_eq!(lookup("min"), Some(TotalOp::Lattice(LatticeOp::Min)));
        assert_eq!(lookup("wrappingDiv"), None);
        assert_eq!(lookup("clamp"), None);
    }

    #[test]
    fn a_wrapping_operation_is_its_exact_result_modulo_the_width() {
        use OverflowRule::Wrapping as W;
        assert_eq!(apply(RingOp::Sub, W, U8, 0, 1), 255);
        assert_eq!(apply(RingOp::Add, W, U8, 255, 1), 0);
        assert_eq!(apply(RingOp::Mul, W, U8, 16, 16), 0);
        assert_eq!(apply(RingOp::Neg, W, U8, 1, 0), 255);
        assert_eq!(apply(RingOp::Add, W, I8, 127, 1), -128);
        assert_eq!(apply(RingOp::Neg, W, I8, -128, 0), -128);
        assert_eq!(apply(RingOp::Mul, W, I8, -128, -1), -128);
        // The product of two uint64 values leaves i128 and is still reduced
        // exactly: (2^64 - 1)^2 ≡ 1 (mod 2^64).
        let max = u64::MAX as i128;
        assert_eq!(apply(RingOp::Mul, W, U64, max, max), 1);
        assert_eq!(
            apply(RingOp::Mul, W, I64, i64::MIN as i128, -1),
            i64::MIN as i128
        );
    }

    #[test]
    fn a_saturating_operation_is_its_exact_result_held_to_the_bounds() {
        use OverflowRule::Saturating as S;
        assert_eq!(apply(RingOp::Sub, S, U8, 0, 1), 0);
        assert_eq!(apply(RingOp::Add, S, U8, 255, 1), 255);
        assert_eq!(apply(RingOp::Mul, S, I8, -128, -1), 127);
        assert_eq!(apply(RingOp::Neg, S, I8, -128, 0), 127);
        let max = u64::MAX as i128;
        assert_eq!(apply(RingOp::Mul, S, U64, max, 2), max);
        assert_eq!(
            apply(RingOp::Mul, S, I64, i64::MIN as i128, 2),
            i64::MIN as i128
        );
    }

    #[test]
    fn saturation_does_not_associate() {
        use OverflowRule::Saturating as S;
        let inner_first = apply(RingOp::Add, S, I8, apply(RingOp::Add, S, I8, 127, 1), -1);
        let outer_first = apply(RingOp::Add, S, I8, 127, apply(RingOp::Add, S, I8, 1, -1));
        assert_eq!((inner_first, outer_first), (126, 127));
    }

    #[test]
    fn only_the_unsigned_saturating_negation_is_refused() {
        let neg = |rule| TotalOp::Ring(RingOp::Neg, rule);
        assert!(!neg(OverflowRule::Saturating).admits(0));
        assert!(neg(OverflowRule::Saturating).admits(-128));
        assert!(neg(OverflowRule::Wrapping).admits(0));
        assert!(TotalOp::Lattice(LatticeOp::Max).admits(0));
        assert!(TotalOp::Lattice(LatticeOp::Min).admits(0));
    }

    #[test]
    fn a_lattice_operation_is_one_of_its_operands() {
        let max = TotalOp::Lattice(LatticeOp::Max);
        let min = TotalOp::Lattice(LatticeOp::Min);
        assert_eq!(max.apply(U8, 3, 200), 200);
        assert_eq!(min.apply(U8, 3, 200), 3);
        assert_eq!(max.apply(I8, -128, 127), 127);
        assert_eq!(min.apply(I8, -128, 127), -128);
        assert_eq!(max.apply(I8, -5, -5), -5);
        let top = u64::MAX as i128;
        assert_eq!(max.apply(U64, top, 0), top);
        assert_eq!(min.apply(I64, i64::MIN as i128, 0), i64::MIN as i128);
        // A ring operation reached through the same door is the one above.
        let wrapping_sub = TotalOp::Ring(RingOp::Sub, OverflowRule::Wrapping);
        assert_eq!(wrapping_sub.apply(U8, 0, 1), 255);
    }

    #[test]
    fn a_lattice_range_is_the_operation_of_its_corners() {
        let max = TotalOp::Lattice(LatticeOp::Max);
        let min = TotalOp::Lattice(LatticeOp::Min);
        // The consumer's floor: a remaining time of 0 or more, held at least 1.
        assert_eq!(max.image(U64, (0, 1000), (1, 1)), (1, 1000));
        assert_eq!(min.image(U8, (10, 200), (50, 60)), (10, 60));
        // Disjoint ranges: the greater range wins whole.
        assert_eq!(max.image(I8, (-128, -1), (0, 5)), (0, 5));
        assert_eq!(min.image(I8, (-128, -1), (0, 5)), (-128, -1));
    }

    #[test]
    fn a_range_that_does_not_cross_a_wrap_point_moves_whole() {
        use OverflowRule::Wrapping as W;
        // Nothing wraps: the exact range.
        assert_eq!(image(RingOp::Add, W, U8, (0, 10), (0, 5)), (0, 15));
        // Every value wraps once: the range moved down by 256.
        assert_eq!(image(RingOp::Add, W, U8, (250, 255), (10, 10)), (4, 9));
        // Below zero, every value moves up by 256.
        assert_eq!(image(RingOp::Sub, W, U8, (0, 3), (10, 10)), (246, 249));
    }

    #[test]
    fn a_range_that_crosses_a_wrap_point_is_the_whole_type() {
        use OverflowRule::Wrapping as W;
        assert_eq!(image(RingOp::Add, W, U8, (250, 255), (0, 10)), U8);
        assert_eq!(image(RingOp::Sub, W, U64, U64, U64), U64);
        let max = u64::MAX as i128;
        assert_eq!(image(RingOp::Mul, W, U64, (max, max), (max, max)), U64);
    }

    #[test]
    fn a_saturating_range_is_its_exact_range_clamped() {
        use OverflowRule::Saturating as S;
        assert_eq!(image(RingOp::Sub, S, U8, (0, 255), (0, 255)), (0, 255));
        assert_eq!(image(RingOp::Sub, S, U8, (100, 200), (150, 150)), (0, 50));
        assert_eq!(
            image(RingOp::Add, S, I8, (100, 127), (100, 127)),
            (127, 127)
        );
    }

    #[test]
    fn an_exact_product_past_i128_is_bounded_not_wrapped() {
        let max = u64::MAX as i128;
        assert_eq!(exact_range(RingOp::Mul, (0, max), (0, max)), (0, i128::MAX));
    }
}
