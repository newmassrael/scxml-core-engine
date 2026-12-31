// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The normal forms of a text and the test of a stabilised text, as a document calls them
//! (docs/adr/0149, D5; docs/adr/0188, D1 and D2).
//!
//! `nfc(t)` and `nfkc(t)` answer the NFC and the NFKC of a text, and `is_nfc(t)`, `is_nfkc(t)` and
//! `is_stabilized(t)` whether a text is in them and whether no later version of Unicode would
//! normalise it otherwise. Each is the vocabulary's whatever the document declares, as `len` and
//! `matches` are. The text a normal form answers is bounded by the bound of its operand times the
//! growth of the form ([`NormalForm::growth`]), which [`crate::forge::text_bound`] reads, so a
//! store of one is proven to fit or checked as any other store of a text is.
//!
//! Rust, native and wasm32, serves them through `sce-rust-regexp`, the crate that links the pinned
//! Unicode data; every other lane refuses a call of one by name (docs/adr/0188, D5).

use crate::forge::expr::rust_tree::{RustExpr, RustStmt};

/// A normal form of a text, or a test of one, a document calls by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalForm {
    /// `nfc(t)`: the NFC of `t`, a text.
    Nfc,
    /// `is_nfc(t)`: whether `t` is in NFC.
    IsNfc,
    /// `nfkc(t)`: the NFKC of `t`, a text.
    Nfkc,
    /// `is_nfkc(t)`: whether `t` is in NFKC.
    IsNfkc,
    /// `is_stabilized(t)`: whether no code point of `t` is unassigned in the pinned data.
    IsStabilized,
}

impl NormalForm {
    /// Every one, in the order the vocabulary lists them.
    pub(crate) const ALL: [NormalForm; 5] = [
        NormalForm::Nfc,
        NormalForm::IsNfc,
        NormalForm::Nfkc,
        NormalForm::IsNfkc,
        NormalForm::IsStabilized,
    ];

    /// The one a document calls `name`.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.name() == name)
    }

    /// The name a document calls it by, which is also the function of `sce-rust-regexp` that
    /// computes it.
    pub fn name(self) -> &'static str {
        match self {
            NormalForm::Nfc => "nfc",
            NormalForm::IsNfc => "is_nfc",
            NormalForm::Nfkc => "nfkc",
            NormalForm::IsNfkc => "is_nfkc",
            NormalForm::IsStabilized => "is_stabilized",
        }
    }

    /// The most it multiplies the UTF-8 length of a text, for one that answers a text: NFC's,
    /// which the Stability Policy keeps, and NFKC's at the pin (docs/adr/0188, D1). `None` for a
    /// test, which answers a `bool`.
    pub(crate) fn growth(self) -> Option<u64> {
        match self {
            NormalForm::Nfc | NormalForm::Nfkc => self.decomposes(),
            NormalForm::IsNfc | NormalForm::IsNfkc | NormalForm::IsStabilized => None,
        }
    }

    /// The most bytes it decomposes a byte of its text into, for one that decomposes it: a normal
    /// form and the test of whether a text is in one, which makes the form and compares it. A
    /// composition never lengthens what it composes, so the growth of a form is the growth of its
    /// decomposition, which the tests of `sce-rust-regexp` hold to these numbers over every code
    /// point. `None` for the test of a stabilised text, which reads the category of each code point
    /// and decomposes nothing.
    pub(crate) fn decomposes(self) -> Option<u64> {
        let growth = match self {
            NormalForm::Nfc | NormalForm::IsNfc => sce_rust_regexp::NFC_GROWTH,
            NormalForm::Nfkc | NormalForm::IsNfkc => sce_rust_regexp::NFKC_GROWTH,
            NormalForm::IsStabilized => return None,
        };
        u64::try_from(growth).ok()
    }

    /// Whether it answers a text, as a normal form does, and not a `bool`, as a test does.
    pub fn answers_text(self) -> bool {
        self.growth().is_some()
    }

    /// What it answers of `text`, computed by the function of `sce-rust-regexp` a Rust machine
    /// calls ([`rust_call`]) over the same pinned Unicode data: the one computation of it the build
    /// knows, which the model of a document reads as a table of the texts it is applied to
    /// (docs/adr/0156, D17, amended 2026-12-09).
    pub fn of(self, text: &str) -> Formed {
        match self {
            NormalForm::Nfc => written(text, sce_rust_regexp::nfc::<String>),
            NormalForm::Nfkc => written(text, sce_rust_regexp::nfkc::<String>),
            NormalForm::IsNfc => Formed::Truth(sce_rust_regexp::is_nfc(text)),
            NormalForm::IsNfkc => Formed::Truth(sce_rust_regexp::is_nfkc(text)),
            NormalForm::IsStabilized => Formed::Truth(sce_rust_regexp::is_stabilized(text)),
        }
    }

    /// What it is, as a refusal names it.
    pub(crate) fn what(self) -> &'static str {
        match self {
            NormalForm::Nfc | NormalForm::Nfkc => "a normal form of a text",
            NormalForm::IsNfc | NormalForm::IsNfkc => {
                "a test of whether a text is in a normal form"
            }
            NormalForm::IsStabilized => "a test of whether a text is stabilised",
        }
    }

    /// The record that decides it.
    pub(crate) fn record(self) -> &'static str {
        match self {
            NormalForm::Nfc | NormalForm::IsNfc => "docs/adr/0149, D5",
            NormalForm::Nfkc | NormalForm::IsNfkc => "docs/adr/0188, D1",
            NormalForm::IsStabilized => "docs/adr/0188, D2",
        }
    }
}

/// The text `write` writes of `text` into a `String`, which takes every write.
fn written(text: &str, write: impl FnOnce(&str, &mut String) -> std::fmt::Result) -> Formed {
    let mut into = String::new();
    write(text, &mut into).expect("a String takes every write");
    Formed::Text(into)
}

/// What a normal form or a test answers of one text ([`NormalForm::of`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Formed {
    /// The text a normal form answers.
    Text(String),
    /// What a test answers.
    Truth(bool),
}

/// The function of `sce-portable-bytes`, named through the forge runtime's
/// re-export, a Rust machine holds a normal form with: the text a writer
/// writes under a bound the build proved (docs/adr/0188, D4).
const RUST_WRITTEN: &str = "::sce_forge_runtime::portable::SceString";

/// The Rust of `form` over `text`, an expression of `&str`: a block whose items declare the Unicode
/// version the unit was built against and assert that it is the runtime's
/// ([`crate::forge::regexp_literal::rust_unicode_version`]), and whose value is the call. A normal
/// form is written into a `SceString` of `bound` bytes, the bound of the operand times the
/// form's growth, in the storage the unit names its collections in; a test answers its `bool`.
pub(crate) fn rust_call(form: NormalForm, text: RustExpr, bound: Option<u64>) -> RustExpr {
    let runtime = crate::forge::regexp_literal::RUNTIME;
    let function = format!("{runtime}::{}", form.name());
    let value = match bound {
        Some(bound) => RustExpr::path_call(
            format!(
                "{RUST_WRITTEN}::<{bound}, {}>::written",
                crate::forge::composed_lowering::RUST_STORAGE
            ),
            vec![text, RustExpr::atom(function)],
        ),
        None => RustExpr::path_call(function, vec![text]),
    };
    RustExpr::block(
        crate::forge::regexp_literal::rust_unicode_version(
            "a unit built against one Unicode version normalises on a runtime of another",
        )
        .into_iter()
        .map(RustStmt::Item)
        .collect(),
        value,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_is_named_by_the_name_it_answers_to() {
        for form in NormalForm::ALL {
            assert_eq!(NormalForm::named(form.name()), Some(form));
        }
        assert_eq!(NormalForm::named("nfd"), None);
        assert_eq!(NormalForm::named("NFKC"), None);
    }

    // docs/adr/0188, D1 and D6: a normal form's text is bounded by the growth the runtime bounds
    // it by, and a test answers no text.
    #[test]
    fn a_form_grows_a_text_by_the_runtimes_factor_and_a_test_by_none() {
        assert_eq!(NormalForm::Nfc.growth(), Some(3));
        assert_eq!(NormalForm::Nfkc.growth(), Some(11));
        for test in [
            NormalForm::IsNfc,
            NormalForm::IsNfkc,
            NormalForm::IsStabilized,
        ] {
            assert_eq!(test.growth(), None);
        }
    }

    // docs/adr/0156, D17, amended 2026-12-09: the build computes each form as the Rust lane's
    // runtime does, by the pinned data: U+FB01 (a ligature) is "fi" under NFKC and itself under NFC,
    // "e" and U+0301 compose under both, and U+0378, unassigned at the pin, leaves a text
    // unstabilised.
    #[test]
    fn the_build_computes_each_form_as_the_runtime_does() {
        let text = |form: NormalForm, of: &str| match form.of(of) {
            Formed::Text(text) => text,
            Formed::Truth(truth) => panic!("{form:?} answered {truth}"),
        };
        let truth = |form: NormalForm, of: &str| match form.of(of) {
            Formed::Truth(truth) => truth,
            Formed::Text(text) => panic!("{form:?} answered {text:?}"),
        };
        assert_eq!(text(NormalForm::Nfkc, "\u{FB01}x"), "fix");
        assert_eq!(text(NormalForm::Nfc, "\u{FB01}x"), "\u{FB01}x");
        assert_eq!(text(NormalForm::Nfkc, "e\u{301}"), "\u{E9}");
        assert_eq!(text(NormalForm::Nfc, "e\u{301}"), "\u{E9}");
        assert!(!truth(NormalForm::IsNfkc, "\u{FB01}"));
        assert!(truth(NormalForm::IsNfc, "\u{FB01}"));
        assert!(truth(NormalForm::IsStabilized, "abc"));
        assert!(!truth(NormalForm::IsStabilized, "a\u{378}"));
        for form in NormalForm::ALL {
            assert_eq!(
                matches!(form.of("a"), Formed::Text(_)),
                form.answers_text(),
                "{form:?}"
            );
        }
    }

    #[test]
    fn a_normal_form_is_written_into_a_text_of_its_bound_under_the_units_pin() {
        let written = rust_call(NormalForm::Nfkc, RustExpr::atom("text"), Some(2816)).to_string();
        assert!(
            written.contains(
                "::sce_forge_runtime::portable::SceString::<2816, SceStorage>::written(text, \
                 ::sce_forge_runtime::regexp::nfkc)"
            ),
            "{written}"
        );
        assert!(
            written.contains("const UNICODE_VERSION: &str = \"17.0.0\""),
            "{written}"
        );
        assert!(
            written.contains("::sce_forge_runtime::regexp::is_unicode_version(UNICODE_VERSION)"),
            "{written}"
        );
        let tested = rust_call(NormalForm::IsStabilized, RustExpr::atom("text"), None).to_string();
        assert!(
            tested.contains("::sce_forge_runtime::regexp::is_stabilized(text)"),
            "{tested}"
        );
    }
}
