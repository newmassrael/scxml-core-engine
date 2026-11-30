// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An integer held to a range the type names (docs/adr/0172, D1a): the value a
//! host hands a machine for an input that declares `sce:range-min` and
//! `sce:range-max`, of which no value outside the range can be made.
//!
//! One type per width, `RangedU8` to `RangedI64`, each with its range as two
//! constant parameters of the width's own integer: a constant parameter's type
//! cannot depend on another parameter of the type, so `Ranged<T, MIN, MAX>` over
//! every integer `T` has no spelling. Each has two constructors and no other:
//! [`RangedU64::new`], which answers no value for a number outside the range,
//! and [`RangedU64::of`], for a number written in the program, which does not
//! build outside it. Neither panics, and nothing here indexes or computes, so a
//! crate that denies the panic-free lints holds a value of one with no `allow`.
//!
//! ```
//! use sce_rust_runtime::RangedU64;
//! type Lease = RangedU64<1000, 3_600_000>;
//! assert_eq!(Lease::new(1000).map(Lease::get), Some(1000));
//! assert_eq!(Lease::new(3_600_001), None);
//! const DEFAULT: Lease = Lease::of::<30_000>();
//! assert_eq!(DEFAULT.get(), 30_000);
//! ```
//!
//! A number written outside the range does not build:
//!
//! ```compile_fail,E0080
//! use sce_rust_runtime::RangedU64;
//! let _ = RangedU64::<1000, 3_600_000>::of::<999>();
//! ```
//!
//! nor above it:
//!
//! ```compile_fail,E0080
//! use sce_rust_runtime::RangedI32;
//! const LATE: RangedI32<-5, 5> = RangedI32::of::<6>();
//! ```

/// One ranged integer of the width `$int`, named `$name`, whose constant
/// constructor checks its number through `$literal`.
macro_rules! ranged {
    ($name:ident, $literal:ident, $int:ty, $doc:literal) => {
        #[doc = $doc]
        ///
        /// The value lies in `MIN..=MAX` whichever constructor made it, so a
        /// reader of [`Self::get`] holds a number of the range and checks nothing.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name<const MIN: $int, const MAX: $int>($int);

        impl<const MIN: $int, const MAX: $int> $name<MIN, MAX> {
            /// `value` held to the range, or `None` for a number outside it
            /// (every number, for a range whose `MIN` is above its `MAX`).
            pub const fn new(value: $int) -> Option<Self> {
                if value < MIN {
                    return None;
                }
                if value > MAX {
                    return None;
                }
                Some(Self(value))
            }

            /// `VALUE`, a number written in the program, held to the range with
            /// no check when it runs: the build checks it, and a number outside
            /// the range does not build.
            pub const fn of<const VALUE: $int>() -> Self {
                Self($literal::<MIN, MAX, VALUE>.held())
            }

            /// The number.
            pub const fn get(self) -> $int {
                self.0
            }
        }

        /// The check of a number written for a ranged integer's constant
        /// constructor, made where the build evaluates [`Self::HELD`].
        struct $literal<const MIN: $int, const MAX: $int, const VALUE: $int>;

        impl<const MIN: $int, const MAX: $int, const VALUE: $int> $literal<MIN, MAX, VALUE> {
            /// `VALUE`, which the build admits only inside `MIN..=MAX`.
            const HELD: $int = {
                assert!(VALUE >= MIN, "the number is below the range's least value");
                assert!(VALUE <= MAX, "the number is above the range's most value");
                VALUE
            };

            /// [`Self::HELD`], evaluated by the build wherever a constructor that
            /// calls this is.
            const fn held(self) -> $int {
                Self::HELD
            }
        }
    };
}

ranged!(
    RangedU8,
    LiteralU8,
    u8,
    "A `u8` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedU16,
    LiteralU16,
    u16,
    "A `u16` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedU32,
    LiteralU32,
    u32,
    "A `u32` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedU64,
    LiteralU64,
    u64,
    "A `u64` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedI8,
    LiteralI8,
    i8,
    "An `i8` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedI16,
    LiteralI16,
    i16,
    "An `i16` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedI32,
    LiteralI32,
    i32,
    "An `i32` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);
ranged!(
    RangedI64,
    LiteralI64,
    i64,
    "An `i64` held to `MIN..=MAX` (docs/adr/0172, D1a)."
);

#[cfg(test)]
mod tests {
    use super::*;

    /// Each bound is a value of the range, and the number past each is none.
    #[test]
    fn a_ranged_integer_holds_its_bounds_and_nothing_past_them() {
        type Lease = RangedU64<1, 9_223_372_036_854_775_807>;
        assert_eq!(Lease::new(1).map(Lease::get), Some(1));
        assert_eq!(
            Lease::new(9_223_372_036_854_775_807).map(Lease::get),
            Some(9_223_372_036_854_775_807)
        );
        assert_eq!(Lease::new(0), None);
        assert_eq!(Lease::new(9_223_372_036_854_775_808), None);
        assert_eq!(Lease::new(u64::MAX), None);

        type Offset = RangedI8<-3, 4>;
        assert_eq!(Offset::new(-3).map(Offset::get), Some(-3));
        assert_eq!(Offset::new(4).map(Offset::get), Some(4));
        assert_eq!(Offset::new(-4), None);
        assert_eq!(Offset::new(5), None);
        assert_eq!(Offset::new(i8::MIN), None);
        assert_eq!(Offset::new(i8::MAX), None);
    }

    /// A range of the whole width holds every value of it, and a range of one
    /// value holds that value alone.
    #[test]
    fn a_range_of_the_whole_width_holds_every_value_and_one_of_one_value_one() {
        type Whole = RangedU8<0, 255>;
        for value in u8::MIN..=u8::MAX {
            assert_eq!(Whole::new(value).map(Whole::get), Some(value));
        }
        type One = RangedI16<-7, -7>;
        assert_eq!(One::new(-7).map(One::get), Some(-7));
        assert_eq!(One::new(-6), None);
        assert_eq!(One::new(-8), None);
        type Wide = RangedI64<{ i64::MIN }, { i64::MAX }>;
        assert_eq!(Wide::new(i64::MIN).map(Wide::get), Some(i64::MIN));
        assert_eq!(Wide::new(i64::MAX).map(Wide::get), Some(i64::MAX));
    }

    /// A range whose least value is above its most holds nothing.
    #[test]
    fn a_crossed_range_holds_nothing() {
        type Crossed = RangedU32<10, 9>;
        for value in [0, 9, 10, u32::MAX] {
            assert_eq!(Crossed::new(value), None);
        }
    }

    /// The constant constructor makes the value `new` makes, inside the range
    /// and at each bound.
    #[test]
    fn a_number_written_in_the_range_is_the_value_new_makes() {
        type Window = RangedU16<100, 200>;
        const LEAST: Window = Window::of::<100>();
        const MOST: Window = Window::of::<200>();
        assert_eq!(Some(LEAST), Window::new(100));
        assert_eq!(Some(MOST), Window::new(200));
        assert_eq!(RangedI32::<-5, 5>::of::<-5>().get(), -5);
        assert!(LEAST < MOST, "values order as their numbers");
    }
}
