// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A decode's check of a length or a count against its field's bound, and the
//! narrowing of the checked value to the host's length type (docs/adr/0077 §2).
//!
//! The value a frame says is compared in the type it was read in, before it is
//! narrowed to a host length, before a slice is cut by it and before anything
//! is allocated for it. A length outside the bound is not a frame of the
//! document, so it is refused with `LengthOutOfRange` (a list's count with
//! `TooManyElements`), never with `NeedMoreBytes`, which keeps the one meaning
//! "the frame is shorter than its own lengths say".
//!
//! Every decode path of a `tail` field, a `length-ref` field (bytes or text,
//! gated or not, positional or streaming) and a `<sce:repeat>` renders its check
//! through [`Guard`], so no path is without it.

use crate::forge::codec_failure::CodecFailure;
use crate::forge::model::{BitSize, CodecField, CountRef, LateLimit, LengthBound, SceType};
use crate::generator::Language;

/// What a value outside the bound is: a byte or text length, or a count of
/// entries. Each names the error every backend refuses it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Excess {
    Length,
    Count,
}

/// The type a carried value is held in by the decode that compares it, as far
/// as the comparison's spelling goes. Kotlin compares an unsigned type with an
/// unsigned literal and an `Int` with a plain one; the other languages compare
/// either with a plain literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    /// An unsigned integer of these bits (`u8` … `u64`, `UByte` … `ULong`).
    Unsigned(u32),
    /// The host's signed length type: Kotlin's `Int`, Go's `int`, a
    /// remaining-bytes count, a dotted flag extracted through `Int`.
    HostInt,
}

/// The check one field's decode makes: the carried values it accepts,
/// `lo..=hi`, each `None` where no value the carrier can say is outside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Guard {
    lo: Option<u64>,
    hi: Option<u64>,
    excess: Excess,
    bound: LengthBound,
}

impl Guard {
    /// The check of `field`'s length or count. `None` for a field whose size is
    /// not a length.
    pub(super) fn of(field: &CodecField, fields: &[CodecField]) -> Option<Self> {
        let bound = field.length_bound(fields)?;
        let excess = match field.bit_size {
            BitSize::Repeat { .. } | BitSize::TlvChain { .. } => Excess::Count,
            _ => Excess::Length,
        };
        let (lo, hi) = bound.carried_range();
        Some(Self {
            lo,
            hi,
            excess,
            bound,
        })
    }

    /// This check met with `most`: a value past what the type the decode holds
    /// it in counts is refused as one past the bound, as a view's list, which
    /// counts its entries in a `u32`, refuses a count past it (docs/adr/0180,
    /// D2). A carrier that cannot say more than `most` is checked as before.
    pub(super) fn within(self, most: u64) -> Self {
        let bound = LengthBound {
            max: Some(self.bound.max.map_or(most, |max| max.min(most))),
            ..self.bound
        };
        let (lo, hi) = bound.carried_range();
        Self {
            lo,
            hi,
            bound,
            ..self
        }
    }

    /// Whether every length the guard accepts is at most `i32::MAX`, so the
    /// host's narrowest length type holds it without a check of its own.
    pub(super) fn fits_host(&self) -> bool {
        self.bound.fits_i32()
    }

    /// `sce:length-arith`: the length is the carried value plus this.
    pub(super) fn arith(&self) -> i32 {
        self.bound.arith
    }

    /// The condition, in `lang`, under which `value` (held as `held`) is
    /// outside the accepted range; `None` where no value can be.
    fn condition(&self, lang: Language, value: &str, held: Held) -> Option<String> {
        if let Some(limit) = self.bound.late {
            return Some(self.late_condition(lang, value, held, limit));
        }
        let literal = |n: u64| -> String {
            match lang {
                Language::Kotlin => match held {
                    Held::Unsigned(64) => format!("{n}uL"),
                    Held::Unsigned(_) if n > u64::from(u32::MAX) => format!("{n}uL"),
                    Held::Unsigned(_) => format!("{n}u"),
                    Held::HostInt => n.to_string(),
                },
                Language::C11 | Language::Cpp if n > i32::MAX as u64 => format!("{n}ULL"),
                Language::C11
                | Language::Cpp
                | Language::Rust
                | Language::Go
                | Language::Python
                | Language::Swift => n.to_string(),
            }
        };
        // Rust spells a check with both ends as the range it accepts (its
        // `manual_range_contains` lint refuses the two comparisons).
        if let (Language::Rust, Some(lo), Some(hi)) = (lang, self.lo, self.hi) {
            return Some(format!(
                "!({}..={}).contains(&{value})",
                literal(lo),
                literal(hi)
            ));
        }
        let below = self.lo.map(|lo| format!("{value} < {}", literal(lo)));
        // A C or C++ host length is a `size_t`, whose width is the target's
        // (C11 7.20.3 guarantees only 65535): `_n > 4294967295ULL` is decided
        // by the type where it is 32 bits, a `-Wtype-limits` error. The most is
        // asked of the runtime's helper, which takes it as a `uint64_t`, as the
        // printed C codec asks it (docs/adr/0081), never compared where it is
        // written; a length held in its own unsigned type is compared as it is,
        // since a bound it cannot pass is dropped by `carried_range`.
        let above = self.hi.map(|hi| match (lang, held) {
            (Language::C11, Held::HostInt) => {
                format!("!sce_forge_length_within_bound({value}, {})", literal(hi))
            }
            (Language::Cpp, Held::HostInt) => {
                format!(
                    "!::SCE::Forge::length_within_bound({value}, {})",
                    literal(hi)
                )
            }
            (
                Language::C11
                | Language::Cpp
                | Language::Rust
                | Language::Kotlin
                | Language::Go
                | Language::Python
                | Language::Swift,
                Held::Unsigned(_) | Held::HostInt,
            ) => format!("{value} > {}", literal(hi)),
        });
        match (below, above) {
            (None, None) => None,
            (Some(c), None) | (None, Some(c)) => Some(c),
            (Some(b), Some(a)) => {
                let or = match lang {
                    Language::Python => " or ",
                    Language::Rust
                    | Language::Cpp
                    | Language::C11
                    | Language::Kotlin
                    | Language::Go
                    | Language::Swift => " || ",
                };
                Some(format!("{b}{or}{a}"))
            }
        }
    }

    /// [`Self::condition`] against a bound the build that compiles the tree
    /// fixes, the constant `limit` names (docs/adr/0222). It is always written:
    /// no carrier proves a value within a bound no number states. Only Rust
    /// reads such a constant, every other backend refusing the codec by name
    /// before it renders. The comparison is in `u64`, which every carried value
    /// and the constant widen to without loss, so the constant is never
    /// narrowed to a carrier it might be past, and the value is compared before
    /// any conversion to a host length.
    fn late_condition(&self, lang: Language, value: &str, held: Held, limit: LateLimit) -> String {
        assert!(
            matches!(lang, Language::Rust),
            "the build limit '{}' is refused on {lang:?} before its codec renders",
            limit.name()
        );
        let wide = match held {
            Held::Unsigned(64) => value.to_string(),
            Held::Unsigned(_) | Held::HostInt => format!("{value} as u64"),
        };
        let constant = format!("{} as u64", limit.rust_path());
        // The carried value whose length is the constant.
        let hi = match self.bound.arith {
            0 => constant,
            a if a > 0 => format!("{constant} - {a}"),
            a => format!("{constant} + {}", a.unsigned_abs()),
        };
        match self.lo {
            Some(lo) if wide.contains(' ') => format!("!({lo}..={hi}).contains(&({wide}))"),
            Some(lo) => format!("!({lo}..={hi}).contains(&{wide})"),
            None => format!("{wide} > {hi}"),
        }
    }

    /// The statement, in `lang`, that refuses the frame: the one the failure
    /// table raises it with ([`CodecFailure::raise_stmt`]).
    fn refusal(&self, lang: Language) -> String {
        let failure = match self.excess {
            Excess::Length => CodecFailure::LengthOutOfRange,
            Excess::Count => CodecFailure::TooManyElements,
        };
        failure.raise_stmt(lang)
    }

    /// The check of `value` (held as `held`) as a statement of `lang` at the
    /// indentation `indent`, followed by a newline and `indent` so the next
    /// statement continues where it stood; the empty string where nothing
    /// can be outside the bound.
    pub(super) fn stmt(&self, lang: Language, value: &str, held: Held, indent: &str) -> String {
        match self.condition(lang, value, held) {
            Some(cond) => self.refusing(lang, &cond, indent),
            None => String::new(),
        }
    }

    /// The statement, in `lang` at the indentation `indent`, that refuses the
    /// frame where `cond` holds, followed by a newline and `indent`.
    fn refusing(&self, lang: Language, cond: &str, indent: &str) -> String {
        let step = if matches!(lang, Language::Go) {
            "\t"
        } else {
            "    "
        };
        let inner = format!("{indent}{step}");
        let refusal = self.refusal(lang);
        match lang {
            Language::Python => format!("if {cond}:\n{inner}{refusal}\n{indent}"),
            Language::Rust | Language::Go | Language::Swift => {
                format!("if {cond} {{\n{inner}{refusal}\n{indent}}}\n{indent}")
            }
            Language::Cpp | Language::C11 | Language::Kotlin => {
                format!("if ({cond}) {{\n{inner}{refusal}\n{indent}}}\n{indent}")
            }
        }
    }
}

impl Guard {
    /// The check, inside the loop of a list read to the end of the frame, that
    /// the entry about to be decoded is within the bound: a list that already
    /// holds `hi` entries with bytes left is past it, refused before the next
    /// entry is read, so a frame cut short there is refused for its count and
    /// not for its missing bytes. `len` is the number of entries read so far,
    /// held in the host's length type. Followed by a newline and `indent`;
    /// empty where the list has no bound.
    pub(super) fn full_stmt(&self, lang: Language, len: &str, indent: &str) -> String {
        match self.full_condition(lang, len) {
            Some(cond) => self.refusing(lang, &cond, indent),
            None => String::new(),
        }
    }

    /// The condition, in `lang`, under which the entry about to be decoded is
    /// past the bound ([`Self::full_stmt`]): a list that already holds `hi`
    /// entries, or, for a bound of zero (no entry admitted), any entry at all.
    /// `len` is the number of entries read so far, held in the host's length
    /// type; `None` where the list has no bound. A list that ends before a
    /// byte its element names no arm for hands it to the reader, which refuses
    /// only an entry an arm names (docs/adr/0100 §5.1).
    pub(super) fn full_condition(&self, lang: Language, len: &str) -> Option<String> {
        let hi = self.hi?;
        match hi.checked_sub(1) {
            Some(below) => Guard {
                lo: None,
                hi: Some(below),
                ..*self
            }
            .condition(lang, len, Held::HostInt),
            // `len > 0` never holds before the first entry, so the first
            // entry itself is the one past a bound of zero: compare
            // `len + 1` instead.
            None => Guard {
                lo: None,
                hi: Some(0),
                ..*self
            }
            .condition(lang, &format!("({len} + 1)"), Held::HostInt),
        }
    }
}

/// How a host holds a codec integer field's value of the type `ty`.
pub(super) fn held_of(ty: &SceType) -> Held {
    match ty {
        SceType::Uint8 => Held::Unsigned(8),
        SceType::Uint16 => Held::Unsigned(16),
        SceType::Uint32 => Held::Unsigned(32),
        SceType::Uint64 => Held::Unsigned(64),
        _ => Held::HostInt,
    }
}

/// How a host holds the value a length or count field `name` carries, where
/// `name` names a sibling field or a dotted `<carrier>.<flag>`. A dotted flag
/// is extracted in the carrier's type in Rust, C11 and C++ (an unsigned type),
/// and through the host integer in Go; in Kotlin through `Int` off a carrier of
/// 8 or 16 bits and in the carrier's type off a wider one
/// (`kotlin_bit_extract`); Python's integers are one type.
pub(super) fn carried_held(name: &str, fields: &[CodecField], lang: Language) -> Held {
    let sibling = |id: &str| fields.iter().find(|f| f.id == id);
    match name.split_once('.') {
        Some((carrier, _)) => match lang {
            Language::Go => Held::HostInt,
            Language::Kotlin => sibling(carrier.trim())
                .filter(|f| matches!(f.sce_type, SceType::Uint32 | SceType::Uint64))
                .map_or(Held::HostInt, |f| held_of(&f.sce_type)),
            Language::Rust | Language::C11 | Language::Cpp | Language::Python => {
                sibling(carrier.trim()).map_or(Held::HostInt, |f| held_of(&f.sce_type))
            }
            // The bits are shifted down and masked in the carrier's own type, and compared with
            // a plain literal, which Swift types as the operand.
            Language::Swift => Held::HostInt,
        },
        None => sibling(name).map_or(Held::HostInt, |f| held_of(&f.sce_type)),
    }
}

/// Which errors a codec's decode can refuse a frame with on account of a
/// bound: a byte or text length (`LengthOutOfRange`) and a list's or a chain's
/// count (`TooManyElements`). A host that names each error it raises (Python's
/// imports) asks this.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct DecodeRefusals {
    pub length: bool,
    pub count: bool,
}

/// [`DecodeRefusals`] of the fields `fields` of one codec.
pub(super) fn decode_refusals(fields: &[CodecField]) -> DecodeRefusals {
    let mut out = DecodeRefusals::default();
    for field in fields {
        let Some(guard) = Guard::of(field, fields) else {
            continue;
        };
        let refuses = guard.lo.is_some() || guard.hi.is_some() || guard.bound.late.is_some();
        match (guard.excess, &field.bit_size) {
            (Excess::Length, _) => out.length |= refuses,
            // A chain's frame says no count: the guard after its walk refuses.
            (Excess::Count, BitSize::TlvChain { .. }) => out.count = true,
            (Excess::Count, _) => out.count |= refuses,
        }
    }
    out
}

/// The field a `<sce:repeat count=>` reads its count from.
pub(super) fn repeat_count_field(field: &CodecField) -> Option<&str> {
    match &field.bit_size {
        BitSize::Repeat {
            count_ref: CountRef::LengthField(name),
        } => Some(name.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail(lo: Option<u64>, hi: u64) -> Guard {
        Guard {
            lo,
            hi: Some(hi),
            excess: Excess::Length,
            bound: LengthBound {
                min: lo.unwrap_or(0),
                max: Some(hi),
                arith: 0,
                carrier_largest: None,
                late: None,
            },
        }
    }

    /// A C or C++ `size_t` is never compared with a bound where it is
    /// written: on a 32-bit host `_n > 4294967295ULL` is always false, a
    /// `-Wtype-limits` error there. Red if [`Guard::stmt`] writes the
    /// comparison bare again.
    #[test]
    fn a_host_length_is_asked_of_the_runtime_against_its_most() {
        for (lang, helper) in [
            (
                Language::C11,
                "!sce_forge_length_within_bound(_n, 4294967295ULL)",
            ),
            (
                Language::Cpp,
                "!::SCE::Forge::length_within_bound(_n, 4294967295ULL)",
            ),
        ] {
            let wide = tail(Some(2), u64::from(u32::MAX)).stmt(lang, "_n", Held::HostInt, "    ");
            assert!(
                wide.starts_with(&format!("if (_n < 2 || {helper}) {{\n")),
                "{lang:?}: {wide}"
            );
            assert!(!wide.contains("_n > "), "{lang:?}: {wide}");

            // A value held in its own unsigned type is compared as it is.
            let typed = tail(None, u64::from(u32::MAX)).stmt(lang, "v", Held::Unsigned(64), "    ");
            assert!(
                typed.starts_with("if (v > 4294967295ULL) {\n"),
                "{lang:?}: {typed}"
            );
        }
        // No other language's host length is narrower than the bound it is held to.
        let rust = tail(None, 65_535).stmt(Language::Rust, "_n", Held::HostInt, "");
        assert!(rust.starts_with("if _n > 65535 {\n"), "{rust}");
    }

    /// A bound the build that compiles the tree fixes (docs/adr/0222) is
    /// compared with the constant it names, in `u64`, whatever the carrier
    /// says: a carrier whose every value is within the largest bound the build
    /// may give is still checked, since the build may give less. Red if
    /// [`Guard::condition`] drops the check where the carrier implies it, or
    /// writes the number the analyses hold the bound at.
    #[test]
    fn a_bound_the_build_fixes_is_compared_with_its_constant_in_u64() {
        let late = |lo: Option<u64>, arith: i32| Guard {
            lo,
            hi: None,
            excess: Excess::Length,
            bound: LengthBound {
                min: lo.unwrap_or(0),
                max: Some(255),
                arith,
                carrier_largest: Some(255),
                late: Some(LateLimit::named("schema_max")),
            },
        };
        let wide = late(None, 0).stmt(Language::Rust, "_len", Held::Unsigned(64), "");
        assert!(
            wide.starts_with("if _len > super::limits::SCHEMA_MAX as u64 {\n"),
            "{wide}"
        );
        let narrow = late(None, 0).stmt(Language::Rust, "_len", Held::Unsigned(8), "");
        assert!(
            narrow.starts_with("if _len as u64 > super::limits::SCHEMA_MAX as u64 {\n"),
            "{narrow}"
        );
        let offset = late(None, 1).stmt(Language::Rust, "_len", Held::Unsigned(64), "");
        assert!(
            offset.starts_with("if _len > super::limits::SCHEMA_MAX as u64 - 1 {\n"),
            "{offset}"
        );
        let both = late(Some(1), -1).stmt(Language::Rust, "_n", Held::HostInt, "");
        assert!(
            both.starts_with(
                "if !(1..=super::limits::SCHEMA_MAX as u64 + 1).contains(&(_n as u64)) {\n"
            ),
            "{both}"
        );
        assert!(!wide.contains("255"), "{wide}");
    }
}
