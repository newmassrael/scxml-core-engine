// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The values a Rust unit holds a decimal in, and the operations on them
//! (docs/adr/0162, D12).
//!
//! `decimal(P, S)` is [`Decimal32<P, S>`] where `P <= 9`, [`Decimal64<P, S>`]
//! where `10 <= P <= 18` and [`Decimal128<P, S>`] where `19 <= P <= 38`: one
//! type for each type of the language, its coefficient in the narrowest of
//! `i32`, `i64` and `i128` that holds every value. A type whose parameters
//! are outside those does not compile, and a value outside its parameters
//! cannot be built.
//!
//! Each operation's result type is its caller's, which the build computes
//! from the operands' types (D3, D4); its scale is held to the operation's at
//! compile time, and its precision decides where the operation fails
//! `Overflow`. Every operation calls [`crate::exact`], the one arithmetic.

use core::cmp::Ordering;
use core::fmt;
use core::hash::Hash;
use core::str::FromStr;

use crate::binary::{self, Binary};
use crate::exact::{self, Failure, Rounding};
use crate::text::{self, TextRefused};

mod sealed {
    /// A coefficient the caller has held to the type, made a value. Only this
    /// crate holds a coefficient to a type, so only it names this trait.
    pub trait Held {
        fn held(coefficient: i128) -> Self;
    }

    /// The integer a value's coefficient is stored in: its coefficient as an
    /// `i128`, and the carrier holding a coefficient where it fits.
    pub trait Carrier: Copy {
        fn into_coefficient(self) -> i128;
        fn holding(coefficient: i128) -> Option<Self>;
    }

    impl Carrier for i32 {
        fn into_coefficient(self) -> i128 {
            i128::from(self)
        }

        fn holding(coefficient: i128) -> Option<Self> {
            i32::try_from(coefficient).ok()
        }
    }

    impl Carrier for i64 {
        fn into_coefficient(self) -> i128 {
            i128::from(self)
        }

        fn holding(coefficient: i128) -> Option<Self> {
            i64::try_from(coefficient).ok()
        }
    }

    impl Carrier for i128 {
        fn into_coefficient(self) -> i128 {
            self
        }

        fn holding(coefficient: i128) -> Option<Self> {
            Some(coefficient)
        }
    }
}

use sealed::{Carrier, Held};

/// A value of `decimal(P, S)`.
pub trait Decimal:
    Copy + Eq + Ord + Hash + fmt::Debug + fmt::Display + FromStr<Err = TextRefused> + Held
{
    /// `P`, the most significant digits a value has.
    const PRECISION: u8;
    /// `S`, the digits after the point.
    const SCALE: u8;

    /// The coefficient, the value times `10^S`.
    fn coefficient(self) -> i128;

    /// The value of coefficient `coefficient`, or `None` where its magnitude
    /// passes `10^P - 1`.
    fn from_coefficient(coefficient: i128) -> Option<Self>;
}

macro_rules! decimal_carrier {
    ($name:ident, $carrier:ty, $least:literal, $most:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name<const P: u8, const S: u8>($carrier);

        impl<const P: u8, const S: u8> $name<P, S> {
            /// The parameters held to the grammar and to the carrier: a
            /// precision this carrier is the narrowest for, and a scale no
            /// larger than the precision (docs/adr/0162, D1).
            const PARAMETERS: () = assert!(
                P >= $least && P <= $most && S <= P,
                "a decimal's precision is one its carrier is the narrowest for, and its scale is at most its precision"
            );

            /// Zero, which has no sign.
            pub const ZERO: Self = {
                let () = Self::PARAMETERS;
                Self(0)
            };

            /// The value of coefficient `coefficient`, of a constant the
            /// build folded (docs/adr/0162, D6): evaluated where the constant
            /// is, so one past the parameters does not compile.
            // A coefficient of at most P digits fits the carrier PARAMETERS
            // chose for P, whichever of the three it is.
            #[allow(clippy::cast_possible_truncation, clippy::unnecessary_cast)]
            pub const fn constant(coefficient: i128) -> Self {
                let () = Self::PARAMETERS;
                assert!(
                    coefficient.unsigned_abs() < 10u128.pow(P as u32),
                    "a constant's coefficient has at most the digits its type's precision gives"
                );
                Self(coefficient as $carrier)
            }
        }

        impl<const P: u8, const S: u8> Default for $name<P, S> {
            /// Zero, as every number's default is.
            fn default() -> Self {
                Self::ZERO
            }
        }

        impl<const P: u8, const S: u8> Held for $name<P, S> {
            fn held(coefficient: i128) -> Self {
                let () = Self::PARAMETERS;
                Self(<$carrier as Carrier>::holding(coefficient).expect(
                    "a coefficient held to the precision fits the carrier chosen for it",
                ))
            }
        }

        impl<const P: u8, const S: u8> Decimal for $name<P, S> {
            const PRECISION: u8 = P;
            const SCALE: u8 = S;

            fn coefficient(self) -> i128 {
                Carrier::into_coefficient(self.0)
            }

            fn from_coefficient(coefficient: i128) -> Option<Self> {
                let () = Self::PARAMETERS;
                (coefficient.unsigned_abs() < exact::ten_to(u32::from(P)))
                    .then(|| Self::held(coefficient))
            }
        }

        impl<const P: u8, const S: u8> fmt::Display for $name<P, S> {
            /// The canonical text (docs/adr/0162, D9).
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                text::write_coefficient(f, self.coefficient(), S)
            }
        }

        impl<const P: u8, const S: u8> fmt::Debug for $name<P, S> {
            /// The canonical text, as a `Display` writes it: a coefficient
            /// alone would read as another number, and a `<log>` of a machine
            /// writes a value by its `Debug`.
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(self, f)
            }
        }

        impl<const P: u8, const S: u8> FromStr for $name<P, S> {
            type Err = TextRefused;

            /// The value whose canonical text `text` is, and nothing else.
            fn from_str(text: &str) -> Result<Self, TextRefused> {
                let () = Self::PARAMETERS;
                text::coefficient_of(text, P, S).map(Self::held)
            }
        }
    };
}

decimal_carrier!(
    Decimal32,
    i32,
    1,
    9,
    "A value of `decimal(P, S)` with `P <= 9`, its coefficient an `i32`."
);
decimal_carrier!(
    Decimal64,
    i64,
    10,
    18,
    "A value of `decimal(P, S)` with `10 <= P <= 18`, its coefficient an `i64`."
);
decimal_carrier!(
    Decimal128,
    i128,
    19,
    38,
    "A value of `decimal(P, S)` with `19 <= P <= 38`, its coefficient an `i128`."
);

/// The scale of a sum and of a difference: the larger of the operands'.
const fn larger(a: u8, b: u8) -> u8 {
    if a >= b {
        a
    } else {
        b
    }
}

/// The scales a result type is held to, checked where an operation is
/// compiled.
trait ResultScale<A, B> {
    /// A sum and a difference are at the larger scale of their operands.
    const OF_SUM: ();
    /// A product is at the sum of its operands' scales.
    const OF_PRODUCT: ();
}

impl<R: Decimal, A: Decimal, B: Decimal> ResultScale<A, B> for R {
    const OF_SUM: () = assert!(
        R::SCALE == larger(A::SCALE, B::SCALE),
        "a sum or a difference is at the larger scale of its operands"
    );
    const OF_PRODUCT: () = assert!(
        R::SCALE as u16 == A::SCALE as u16 + B::SCALE as u16,
        "a product is at the sum of its operands' scales"
    );
}

/// The scale a stored value is held to: a store rounds nothing.
trait StoredScale<A> {
    /// The place has no fewer fraction digits than the value.
    const WIDENS: ();
    /// The place is an integer, and so is the value.
    const OF_INTEGER: ();
}

impl<R: Decimal, A: Decimal> StoredScale<A> for R {
    const WIDENS: () = assert!(
        R::SCALE >= A::SCALE,
        "a store into fewer fraction digits rounds, and names its rounding with quantize"
    );
    const OF_INTEGER: () = assert!(
        A::SCALE == 0,
        "a decimal stands where an integer is declared only at scale 0"
    );
}

/// `-a`, of `a`'s type: total (docs/adr/0162, D3).
pub fn negate<A: Decimal>(a: A) -> A {
    A::held(-a.coefficient())
}

/// `a + b`, exact at the larger scale, or `Overflow` where it has more digits
/// than `R` holds (docs/adr/0162, D3).
pub fn sum<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, Failure> {
    let () = <R as ResultScale<A, B>>::OF_SUM;
    exact::sum(
        a.coefficient(),
        u32::from(A::SCALE),
        b.coefficient(),
        u32::from(B::SCALE),
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `a - b`, exact at the larger scale, or `Overflow` where it has more digits
/// than `R` holds (docs/adr/0162, D3).
pub fn difference<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, Failure> {
    let () = <R as ResultScale<A, B>>::OF_SUM;
    exact::difference(
        a.coefficient(),
        u32::from(A::SCALE),
        b.coefficient(),
        u32::from(B::SCALE),
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `a * b`, exact at the sum of the scales, or `Overflow` where it has more
/// digits than `R` holds (docs/adr/0162, D3).
pub fn product<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, Failure> {
    let () = <R as ResultScale<A, B>>::OF_PRODUCT;
    exact::product(a.coefficient(), b.coefficient(), u32::from(R::PRECISION)).map(R::held)
}

/// The order of the numbers `a` and `b` denote, whatever their types
/// (docs/adr/0162, D2): `2.5` and `2.50` are equal.
pub fn compare<A: Decimal, B: Decimal>(a: A, b: B) -> Ordering {
    exact::compare(
        a.coefficient(),
        u32::from(A::SCALE),
        b.coefficient(),
        u32::from(B::SCALE),
    )
}

/// `a` stored where `R` is declared, of no fewer fraction digits, exactly; or
/// `Overflow` where `R` has fewer integer digits than `a` needs
/// (docs/adr/0162, D5). Each arm of a conditional is stored so into the least
/// type that holds both.
pub fn store<R: Decimal, A: Decimal>(a: A) -> Result<R, Failure> {
    let () = <R as StoredScale<A>>::WIDENS;
    // At a scale no smaller than the value's, `quantize` multiplies by a power
    // of ten and rounds nothing, so the mode it is given is never read.
    exact::quantize(
        a.coefficient(),
        u32::from(A::SCALE),
        u32::from(R::SCALE),
        Rounding::TiesToEven,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `quantize(a, t, mode)`, `t` the scale of `R` (docs/adr/0162, D4): exact where
/// `R` has no fewer fraction digits than `a`, and rounded once by `mode` where
/// it has fewer; `Overflow` where the result has more digits than `R` holds.
pub fn quantize<R: Decimal, A: Decimal>(a: A, mode: Rounding) -> Result<R, Failure> {
    exact::quantize(
        a.coefficient(),
        u32::from(A::SCALE),
        u32::from(R::SCALE),
        mode,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `roundingMul(a, b, t, mode)`, `t` the scale of `R` (docs/adr/0162, D4): the
/// exact product, rounded once.
pub fn rounding_product<R: Decimal, A: Decimal, B: Decimal>(
    a: A,
    b: B,
    mode: Rounding,
) -> Result<R, Failure> {
    exact::rounding_product(
        a.coefficient(),
        u32::from(A::SCALE),
        b.coefficient(),
        u32::from(B::SCALE),
        u32::from(R::SCALE),
        mode,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `roundingDiv(a, b, t, mode)`, `t` the scale of `R` (docs/adr/0162, D4): the
/// exact quotient, rounded once; `DivideByZero` where `b` is zero.
pub fn rounding_quotient<R: Decimal, A: Decimal, B: Decimal>(
    a: A,
    b: B,
    mode: Rounding,
) -> Result<R, Failure> {
    exact::rounding_quotient(
        a.coefficient(),
        u32::from(A::SCALE),
        b.coefficient(),
        u32::from(B::SCALE),
        u32::from(R::SCALE),
        mode,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// An integer where a decimal is declared, exactly (docs/adr/0162, D7); or
/// `Overflow` where `R` has fewer integer digits than it needs.
pub fn from_integer<R: Decimal>(integer: i128) -> Result<R, Failure> {
    if integer.unsigned_abs() >= exact::ten_to(38) {
        return Err(Failure::Overflow);
    }
    exact::quantize(
        integer,
        0,
        u32::from(R::SCALE),
        Rounding::TiesToEven,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// A decimal of scale 0 where an integer is declared: its coefficient, which
/// the caller holds to the integer's type (docs/adr/0162, D7).
pub fn to_integer<A: Decimal>(a: A) -> i128 {
    let () = <A as StoredScale<A>>::OF_INTEGER;
    a.coefficient()
}

/// `toDecimal(f, t, mode)`, `t` the scale of `R` (docs/adr/0162, D7): the exact
/// value of the binary number rounded once; `Precondition` for a NaN or an
/// infinity, and `Overflow` where the result has more digits than `R` holds.
/// A zero of either sign is `0`.
pub fn to_decimal<R: Decimal, F: Binary>(f: F, mode: Rounding) -> Result<R, Failure> {
    let (negative, significand, exponent) = f.parts().ok_or(Failure::Precondition)?;
    exact::from_binary(
        negative,
        significand,
        exponent,
        u32::from(R::SCALE),
        mode,
        u32::from(R::PRECISION),
    )
    .map(R::held)
}

/// `toFloat64(a)`: the binary64 nearest `a`, a tie to the even one
/// (docs/adr/0162, D7).
pub fn to_float64<A: Decimal>(a: A) -> f64 {
    binary::to_f64(a.coefficient(), A::SCALE)
}

/// `toFloat32(a)`: the binary32 nearest `a`, a tie to the even one
/// (docs/adr/0162, D7).
pub fn to_float32<A: Decimal>(a: A) -> f32 {
    binary::to_f32(a.coefficient(), A::SCALE)
}
