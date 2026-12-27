// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The refusals a positional codec's encode answers a value with
// (docs/adr/0065 §2), as the conformance oracle names them, and each
// backend's spelling of them.
//
// The encode-side counterpart of `codec_failure`: a refused case of the
// oracle (`refused`, docs/adr/0081 §5) states the value as the codec's
// interface presents it and the refusal its encode must answer, and the
// harness of a backend that prints the codec's plan compares the encode's
// answer with that refusal by the symbol named here. A value outside the
// type its interface presents (a byte string past its bound, two lists of
// one count that differ) is no value of the codec, and no refusal names it:
// the type refuses it before an encode is called.

use crate::forge::codec_failure::CodecFailure;
use crate::forge::codec_totality::RefusalKind;
use crate::language::Language;

/// A refusal a positional encode answers a value of its interface with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeFailure {
    /// A length or a count the encoding derives does not fit the field or the
    /// bits that carry it.
    LengthOutOfRange,
    /// A gated field is given where a gate the encode cannot derive says it is
    /// absent, or left out where it says it is there.
    PresentIfMismatch,
    /// Two things the value says of one number disagree.
    InconsistentSource,
    /// A 64-bit `quic-varint` field is given a value past 2^62 - 1, which its
    /// encoding has no room for (docs/adr/0198 D5): the failure a decode
    /// answers a variable-length integer past its width with.
    VleWidthOverflow,
    /// An integer the value presents lies outside the range the document
    /// states for its element (`sce:range`, docs/adr/0100 §6), the failure a
    /// decode answers the frame that holds it with, or is one the bits of its
    /// field do not hold, the field having fewer of them than its type
    /// (docs/adr/0095, amendment of 2026-12-25), which no frame holds.
    ValueOutOfRange,
    /// A byte string the value presents is empty or all zeros where the
    /// document states it holds a byte other than zero (`sce:nonzero`,
    /// docs/adr/0100 §6): the failure a decode answers the frame that holds
    /// it with.
    BytesAllZero,
    /// A value a held codec reads to the end of the frame with where another
    /// read follows it in the value (docs/adr/0102, amendment of 2026-12-22):
    /// its decode would read what follows as its own. No decode answers it,
    /// since the frame such a value would have is another value's.
    ReadToEndNotLast,
}

impl EncodeFailure {
    /// Every refusal, in declaration order: the set `parse` accepts.
    pub const ALL: [EncodeFailure; 7] = [
        EncodeFailure::LengthOutOfRange,
        EncodeFailure::PresentIfMismatch,
        EncodeFailure::InconsistentSource,
        EncodeFailure::VleWidthOverflow,
        EncodeFailure::ValueOutOfRange,
        EncodeFailure::BytesAllZero,
        EncodeFailure::ReadToEndNotLast,
    ];

    /// The kebab-case name a refused case of the oracle states as its `error`.
    pub fn wire_name(self) -> &'static str {
        match self {
            EncodeFailure::LengthOutOfRange => "length-out-of-range",
            EncodeFailure::PresentIfMismatch => "present-if-mismatch",
            EncodeFailure::InconsistentSource => "inconsistent-source",
            EncodeFailure::VleWidthOverflow => "vle-width-overflow",
            EncodeFailure::ValueOutOfRange => "value-out-of-range",
            EncodeFailure::BytesAllZero => "bytes-all-zero",
            EncodeFailure::ReadToEndNotLast => "read-to-end-not-last",
        }
    }

    /// Parse a refused case's `error`. The set is closed: a name it does not
    /// hold is an authoring mistake, and the render that reads it fails.
    pub fn parse(name: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|f| f.wire_name() == name)
            .ok_or_else(|| {
                format!(
                    "unknown encode refusal '{name}': expected one of: {}",
                    Self::ALL.map(|f| f.wire_name()).join(", ")
                )
            })
    }

    /// The kind the totality analysis gives this refusal, which says where a
    /// codec's encode can answer it.
    pub fn refusal_kind(self) -> RefusalKind {
        match self {
            EncodeFailure::LengthOutOfRange => RefusalKind::LengthOutOfRange,
            EncodeFailure::PresentIfMismatch => RefusalKind::PresentIfMismatch,
            EncodeFailure::InconsistentSource => RefusalKind::InconsistentSource,
            EncodeFailure::VleWidthOverflow => RefusalKind::VarintOutOfRange,
            EncodeFailure::ValueOutOfRange => RefusalKind::ValueOutOfRange,
            EncodeFailure::BytesAllZero => RefusalKind::BytesAllZero,
            EncodeFailure::ReadToEndNotLast => RefusalKind::ReadToEndNotLast,
        }
    }

    /// The decode failure of this refusal's name, which a decode answers the
    /// frame that holds such a value with, or `None` for a refusal no decode
    /// answers: a length, a gate or two numbers the value says otherwise are
    /// what the frame derives, not what it holds.
    pub fn decode_failure(self) -> Option<CodecFailure> {
        match self {
            EncodeFailure::VleWidthOverflow => Some(CodecFailure::VleWidthOverflow),
            EncodeFailure::ValueOutOfRange => Some(CodecFailure::ValueOutOfRange),
            EncodeFailure::BytesAllZero => Some(CodecFailure::BytesAllZero),
            EncodeFailure::LengthOutOfRange
            | EncodeFailure::PresentIfMismatch
            | EncodeFailure::InconsistentSource
            | EncodeFailure::ReadToEndNotLast => None,
        }
    }

    /// The expression a harness compares an encode's refusal with on a backend
    /// whose encode of a source answers the runtime's typed error, or `None`
    /// where the backend has no name for this refusal: no harness of it can
    /// state the case, and a fold that meets one says so by name. Rust, C++,
    /// Python, Swift, Kotlin, Go and C11 name every refusal their runtime
    /// declares: a refusal of a decode failure's name is named where the
    /// runtime declares that failure ([`CodecFailure::declared_on`]), so the
    /// one of a byte string of zeros only where the backend prints a value
    /// constraint.
    pub fn symbol(self, lang: Language) -> Option<&'static str> {
        if self
            .decode_failure()
            .is_some_and(|failure| !failure.declared_on(lang))
        {
            return None;
        }
        Some(self.spelled(lang))
    }

    /// The runtime's name of this refusal in `lang`, whether or not its runtime
    /// declares it yet: [`EncodeFailure::symbol`] where it does.
    fn spelled(self, lang: Language) -> &'static str {
        match lang {
            Language::Rust => match self {
                EncodeFailure::LengthOutOfRange => {
                    "::sce_forge_runtime::codec::CodecError::LengthOutOfRange"
                }
                EncodeFailure::PresentIfMismatch => {
                    "::sce_forge_runtime::codec::CodecError::PresentIfMismatch"
                }
                EncodeFailure::InconsistentSource => {
                    "::sce_forge_runtime::codec::CodecError::InconsistentSource"
                }
                EncodeFailure::VleWidthOverflow => {
                    "::sce_forge_runtime::codec::CodecError::VleWidthOverflow"
                }
                EncodeFailure::ValueOutOfRange => {
                    "::sce_forge_runtime::codec::CodecError::ValueOutOfRange"
                }
                EncodeFailure::BytesAllZero => {
                    "::sce_forge_runtime::codec::CodecError::BytesAllZero"
                }
                EncodeFailure::ReadToEndNotLast => {
                    "::sce_forge_runtime::codec::CodecError::ReadToEndNotLast"
                }
            },
            Language::Cpp => match self {
                EncodeFailure::LengthOutOfRange => "::SCE::Forge::CodecError::LengthOutOfRange",
                EncodeFailure::PresentIfMismatch => "::SCE::Forge::CodecError::PresentIfMismatch",
                EncodeFailure::InconsistentSource => "::SCE::Forge::CodecError::InconsistentSource",
                EncodeFailure::VleWidthOverflow => "::SCE::Forge::CodecError::VleWidthOverflow",
                EncodeFailure::ValueOutOfRange => "::SCE::Forge::CodecError::ValueOutOfRange",
                EncodeFailure::BytesAllZero => "::SCE::Forge::CodecError::BytesAllZero",
                EncodeFailure::ReadToEndNotLast => "::SCE::Forge::CodecError::ReadToEndNotLast",
            },
            // The runtime's exception class, which the harness names through
            // the module it imports whole.
            Language::Python => match self {
                EncodeFailure::LengthOutOfRange => "sce_forge_runtime.codec.LengthOutOfRange",
                EncodeFailure::PresentIfMismatch => "sce_forge_runtime.codec.PresentIfMismatch",
                EncodeFailure::InconsistentSource => "sce_forge_runtime.codec.InconsistentSource",
                EncodeFailure::VleWidthOverflow => "sce_forge_runtime.codec.VleWidthOverflow",
                EncodeFailure::ValueOutOfRange => "sce_forge_runtime.codec.ValueOutOfRange",
                EncodeFailure::BytesAllZero => "sce_forge_runtime.codec.BytesAllZero",
                EncodeFailure::ReadToEndNotLast => "sce_forge_runtime.codec.ReadToEndNotLast",
            },
            // The case of the runtime's typed `CodecError` a printed encode
            // throws (docs/adr/0099), which `#expect(throws:)` compares with.
            Language::Swift => match self {
                EncodeFailure::LengthOutOfRange => "CodecError.lengthOutOfRange",
                EncodeFailure::PresentIfMismatch => "CodecError.presentIfMismatch",
                EncodeFailure::InconsistentSource => "CodecError.inconsistentSource",
                EncodeFailure::VleWidthOverflow => "CodecError.vleWidthOverflow",
                EncodeFailure::ValueOutOfRange => "CodecError.valueOutOfRange",
                EncodeFailure::BytesAllZero => "CodecError.bytesAllZero",
                EncodeFailure::ReadToEndNotLast => "CodecError.readToEndNotLast",
            },
            // The runtime's error object, which the harness names whole, as
            // it names every declaration of a case.
            Language::Kotlin => match self {
                EncodeFailure::LengthOutOfRange => {
                    "com.sce.forge.runtime.CodecError.LengthOutOfRange"
                }
                EncodeFailure::PresentIfMismatch => {
                    "com.sce.forge.runtime.CodecError.PresentIfMismatch"
                }
                EncodeFailure::InconsistentSource => {
                    "com.sce.forge.runtime.CodecError.InconsistentSource"
                }
                EncodeFailure::VleWidthOverflow => {
                    "com.sce.forge.runtime.CodecError.VleWidthOverflow"
                }
                EncodeFailure::ValueOutOfRange => {
                    "com.sce.forge.runtime.CodecError.ValueOutOfRange"
                }
                EncodeFailure::BytesAllZero => "com.sce.forge.runtime.CodecError.BytesAllZero",
                EncodeFailure::ReadToEndNotLast => {
                    "com.sce.forge.runtime.CodecError.ReadToEndNotLast"
                }
            },
            // The runtime's sentinel of the refusal's name, which a printed
            // encode returns unwrapped (`go_source::refusal`), so the harness
            // compares it as the decode's rejection vectors compare theirs.
            Language::Go => match self {
                EncodeFailure::LengthOutOfRange => "codec.ErrLengthOutOfRange",
                EncodeFailure::PresentIfMismatch => "codec.ErrPresentIfMismatch",
                EncodeFailure::InconsistentSource => "codec.ErrInconsistentSource",
                // Go spells the initialism in capitals (`CodecFailure::runtime_name`).
                EncodeFailure::VleWidthOverflow => "codec.ErrVLEWidthOverflow",
                EncodeFailure::ValueOutOfRange => "codec.ErrValueOutOfRange",
                EncodeFailure::BytesAllZero => "codec.ErrBytesAllZero",
                EncodeFailure::ReadToEndNotLast => "codec.ErrReadToEndNotLast",
            },
            // The C runtime's status codes (`sce/c/forge/codec.h`).
            Language::C11 => match self {
                EncodeFailure::LengthOutOfRange => "SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE",
                EncodeFailure::PresentIfMismatch => "SCE_FORGE_CODEC_PRESENT_IF_MISMATCH",
                EncodeFailure::InconsistentSource => "SCE_FORGE_CODEC_INCONSISTENT_SOURCE",
                EncodeFailure::VleWidthOverflow => "SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW",
                EncodeFailure::ValueOutOfRange => "SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE",
                EncodeFailure::BytesAllZero => "SCE_FORGE_CODEC_BYTES_ALL_ZERO",
                EncodeFailure::ReadToEndNotLast => "SCE_FORGE_CODEC_READ_TO_END_NOT_LAST",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every refusal round-trips through its oracle name, so an oracle author
    /// and this table cannot disagree about spelling.
    #[test]
    fn wire_names_round_trip() {
        for f in EncodeFailure::ALL {
            assert_eq!(EncodeFailure::parse(f.wire_name()), Ok(f));
        }
    }

    #[test]
    fn an_unknown_refusal_name_is_refused_by_name() {
        let err =
            EncodeFailure::parse("need-more-bytes").expect_err("a decode failure is no refusal");
        assert!(err.contains("present-if-mismatch"), "{err}");
    }

    /// The name of each refusal on each backend is the variant the totality
    /// analysis names, which the printed encode returns: the two tables cannot
    /// drift. Held of every name, one a runtime declares yet or not.
    #[test]
    fn a_symbol_names_the_variant_the_analysis_names() {
        for f in EncodeFailure::ALL {
            let variant = f
                .refusal_kind()
                .error_variant()
                .expect("an encode refusal is one the encode returns itself");
            for lang in [Language::Rust, Language::Cpp] {
                let symbol = f.spelled(lang);
                assert!(
                    symbol.ends_with(&format!("CodecError::{variant}")),
                    "{lang:?} {f:?}: `{symbol}` does not name `{variant}`"
                );
            }
            // A Python refusal is the runtime's exception class of that name.
            let symbol = f.spelled(Language::Python);
            assert!(
                symbol.ends_with(&format!("codec.{variant}")),
                "Python {f:?}: `{symbol}` does not name `{variant}`"
            );
            // Swift spells a case in lower camel case.
            let mut chars = variant.chars();
            let case: String = chars
                .next()
                .map(|first| first.to_lowercase().chain(chars).collect())
                .unwrap_or_default();
            assert_eq!(
                f.spelled(Language::Swift),
                format!("CodecError.{case}"),
                "{f:?}"
            );
            // A Kotlin refusal is the runtime's object of that name.
            let symbol = f.spelled(Language::Kotlin);
            assert!(
                symbol.ends_with(&format!("CodecError.{variant}")),
                "Kotlin {f:?}: `{symbol}` does not name `{variant}`"
            );
            // A Go refusal is the runtime's sentinel of that name, an
            // initialism in it spelled in capitals.
            let symbol = f.spelled(Language::Go);
            assert!(
                symbol.eq_ignore_ascii_case(&format!("codec.Err{variant}")),
                "Go {f:?}: `{symbol}` does not name `{variant}`"
            );
            // The C runtime names a status after the variant in upper snake
            // case (`LengthOutOfRange`, `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE`).
            let symbol = f.spelled(Language::C11);
            assert_eq!(
                symbol
                    .strip_prefix("SCE_FORGE_CODEC_")
                    .map(|s| s.replace('_', "")),
                Some(variant.to_ascii_uppercase()),
                "C11 {f:?}: `{symbol}` does not name `{variant}`"
            );
        }
    }

    /// A refusal of a decode failure's name is spelled on every backend as the
    /// runtime spells that failure (`CodecFailure::runtime_name`), so a
    /// harness compares an encode's refusal and a decode's rejection with one
    /// symbol.
    ///
    /// Turns red where a refusal's name is spelled apart from the decode's.
    #[test]
    fn a_refusal_of_a_decode_failures_name_is_spelled_as_the_runtime_spells_it() {
        for f in EncodeFailure::ALL {
            let Some(failure) = f.decode_failure() else {
                continue;
            };
            assert_eq!(f.wire_name(), failure.wire_name());
            for &lang in Language::ALL {
                let name = failure.runtime_name(lang);
                let symbol = f.spelled(lang);
                assert!(
                    symbol.ends_with(&name),
                    "{lang:?}: `{symbol}` does not end in the runtime's `{name}`"
                );
            }
        }
    }

    /// Rust, C++, Python, Swift, Kotlin, Go and C11 name every refusal, the
    /// inconsistent source among them (`CodecError::InconsistentSource` of the
    /// Rust and C++ runtimes, the exception `InconsistentSource` of the Python
    /// one, the case `inconsistentSource` of the Swift one,
    /// `CodecError.InconsistentSource` of the Kotlin one, the sentinel
    /// `codec.ErrInconsistentSource` of the Go one,
    /// `SCE_FORGE_CODEC_INCONSISTENT_SOURCE` of the C one): every backend's
    /// harness states a refused case.
    ///
    /// Turns red where `symbol` drops the C11 arm or a refusal of it.
    /// The refusal of a 64-bit `quic-varint` past its encoding is named on every
    /// backend as the runtime names the decode failure of one name
    /// (`CodecFailure::symbol`), so a harness compares an encode's refusal and
    /// a decode's rejection with one symbol.
    ///
    /// Turns red where a symbol of `VleWidthOverflow` is spelled apart from
    /// the decode's.
    #[test]
    fn a_varint_past_its_encoding_is_refused_with_the_decode_failure_of_its_name() {
        let refusal = EncodeFailure::VleWidthOverflow;
        let failure = CodecFailure::VleWidthOverflow;
        assert_eq!(refusal.wire_name(), failure.wire_name());
        for &lang in Language::ALL {
            let name = failure.runtime_name(lang);
            let symbol = refusal.symbol(lang).expect("every backend names it");
            assert!(
                symbol.ends_with(&name),
                "{lang:?}: `{symbol}` does not end in the runtime's `{name}`"
            );
        }
    }

    /// A backend names a refusal where its runtime declares it: every refusal
    /// no decode answers, and one of a decode failure's name where the runtime
    /// declares that failure, so the one of a byte string of zeros only where
    /// the backend prints a value constraint (`CodecFailure::declared_on`).
    ///
    /// Turns red where `symbol` names a refusal its runtime does not declare,
    /// or stops naming one it does.
    #[test]
    fn the_backends_that_name_a_refusal() {
        for f in EncodeFailure::ALL {
            for &lang in Language::ALL {
                let declared = f
                    .decode_failure()
                    .is_none_or(|failure| failure.declared_on(lang));
                assert_eq!(f.symbol(lang).is_some(), declared, "{lang:?} {f:?}");
            }
        }
        for &lang in Language::ALL {
            assert!(
                EncodeFailure::ValueOutOfRange.symbol(lang).is_some(),
                "{lang:?}: every encode refuses a number its field's bits do not hold"
            );
            assert_eq!(
                EncodeFailure::BytesAllZero.symbol(lang).is_some(),
                crate::forge::codec_support::prints_value_constraint(lang),
                "{lang:?}"
            );
        }
    }
}
