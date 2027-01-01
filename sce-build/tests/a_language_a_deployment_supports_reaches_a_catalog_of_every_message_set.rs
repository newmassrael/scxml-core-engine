// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The catalogs of one build and the languages its deployment supports (docs/adr/0158, D2, D3 and
//! D5): a message set has one catalog to a language, each inheriting from the nearest of them, and
//! every language `languages:` supports reaches one of every message set, each of whose messages is
//! held to that language, and is written for it in the unit of its set.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::Language;
use sce_build::mesh::deploy::{parse_deploy_str, DeployConfig};
use sce_build::mesh::deploy_marks::Mark;
use sce_build::{compile_scxml_with_imports, ForgeCompileOptions};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/message_catalog")
        .join(format!("{name}.scxml"))
}

fn deployment(supported: &str, default: &str) -> String {
    format!(
        "version: \"1.0\"\ntopology: {{}}\nlanguages:\n  supported: [{supported}]\n  default: {default}\n"
    )
}

/// The files of the build of `catalogs` in `language` under `deployment`, each by its name.
fn written(
    catalogs: &[&str],
    deployment: Option<&DeployConfig>,
    language: Language,
) -> Result<BTreeMap<String, String>, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let paths: Vec<PathBuf> = catalogs.iter().map(|name| fixture(name)).collect();
    let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    compile_scxml_with_imports(
        &[],
        &paths,
        &sce_build::find_template_dir(),
        language,
        &options,
        deployment,
    )
    .map(|outputs| {
        outputs
            .into_iter()
            .flat_map(|(_, output)| output.files)
            .collect()
    })
}

/// The first refusal of the build of `catalogs` in Rust under `deployment`.
fn built(catalogs: &[&str], deployment: Option<&DeployConfig>) -> Located<ForgeError> {
    written(catalogs, deployment, Language::Rust).expect_err("the build is refused")
}

fn record(refused: &Located<ForgeError>) -> Diagnostic {
    refused.error.to_diagnostics().swap_remove(0)
}

/// The catalogs of a build are written together, a unit for each message set and one for the
/// languages all of them are in.
#[test]
fn each_language_reaches_the_nearest_catalog_of_every_message_set() {
    for (catalogs, supported, default, units) in [
        // A language with a catalog, one that takes another's whole, and the default.
        (
            &["shop_en", "shop_en_001", "shop_pt"][..],
            "en, en-AU, pt-BR",
            "en",
            &["languages.rs", "shop_messages_text.rs"][..],
        ),
        // Two message sets, each with a catalog of the one language.
        (
            &["shop_en", "channel_en"],
            "en-US",
            "en-US",
            &["channel_text.rs", "languages.rs", "shop_messages_text.rs"],
        ),
    ] {
        let config = parse_deploy_str(&deployment(supported, default)).expect("read");
        let files = written(catalogs, Some(&config), Language::Rust)
            .unwrap_or_else(|refused| panic!("{catalogs:?}: {refused:?}"));
        assert_eq!(files.keys().collect::<Vec<_>>(), units, "{catalogs:?}");
    }
}

/// A case's message is the one its language reaches: Australian English takes the basket of
/// international English and the rest of English's own, and a text every language shares is written
/// once.
#[test]
fn the_unit_of_a_message_set_writes_each_case_in_each_language() {
    let config = parse_deploy_str(&deployment("en, en-AU, pt-BR", "en-AU")).expect("read");
    let files = written(
        &["shop_en", "shop_en_001", "shop_pt"],
        Some(&config),
        Language::Rust,
    )
    .unwrap_or_else(|refused| panic!("{refused:?}"));
    let languages = &files["languages.rs"];
    for words in [
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum Language {",
        "const SUPPORTED: &'static [Self] = &[Self::En, Self::EnAu, Self::PtBr];",
        "const DEFAULT: Self = Self::EnAu;",
        "Self::PtBr => \"pt-BR\",",
    ] {
        assert!(languages.contains(words), "{words}\n{languages}");
    }
    let unit = &files["shop_messages_text.rs"];
    let of = |case: &str| {
        let start = unit
            .find(&format!("Self::{case} => match language"))
            .or_else(|| unit.find(&format!("Self::{case}(_) => match language")))
            .unwrap_or_else(|| panic!("{case}\n{unit}"));
        unit[start..]
            .split("\n            }")
            .next()
            .expect("a part")
    };
    for (case, held) in [
        (
            "CartEmpty",
            &[
                ("Language::En => {", "Your cart is empty."),
                ("Language::EnAu => {", "Your basket is empty."),
                ("Language::PtBr => {", "Borrowed(\"-\")"),
            ][..],
        ),
        (
            "Sent",
            &[
                (
                    "Language::En | Language::EnAu => {",
                    "Your parcel is on its way.",
                ),
                ("Language::PtBr => {", "Borrowed(\"-\")"),
            ],
        ),
    ] {
        let mut rest = of(case);
        for (languages, text) in held {
            for words in [languages, text] {
                let at = rest
                    .find(words)
                    .unwrap_or_else(|| panic!("{case}: {words}\n{unit}"));
                rest = &rest[at..];
            }
        }
    }
    // What a case's record holds and some language reads, and nothing for the cases that read none.
    for words in [
        "Self::PaidTo(record) => vec![",
        "text::Value::Text(&record.name),",
        "Self::CartEmpty => Vec::new(),",
        "Self::Sent(_) => Vec::new(),",
    ] {
        assert!(unit.contains(words), "{words}\n{unit}");
    }
    assert!(!unit.contains("record.ratio"), "{unit}");
}

/// Without the languages to write them in, and on a backend with no formatter, the catalogs a build
/// accepts are refused where each is generated.
#[test]
fn catalogs_of_no_deployment_and_of_another_backend_are_not_written() {
    let config = parse_deploy_str(&deployment("en", "en")).expect("read");
    for (catalogs, deployment, language, code) in [
        (
            &["shop_en", "shop_en_001", "shop_pt"][..],
            None,
            Language::Rust,
            DiagnosticCode::GenerateInvalidConfig,
        ),
        (
            &["shop_en", "shop_en_gb"],
            None,
            Language::Rust,
            DiagnosticCode::GenerateInvalidConfig,
        ),
        (
            &["shop_en"],
            Some(&config),
            Language::Kotlin,
            DiagnosticCode::CodegenTextFacilityNotServed,
        ),
    ] {
        let refused = written(catalogs, deployment, language).expect_err("refused");
        let record = record(&refused);
        assert_eq!(record.code, code, "{catalogs:?}: {}", record.message);
    }
}

#[test]
fn a_language_no_catalog_is_reached_from_is_refused_at_the_language() {
    for (catalogs, supported, language, words, mark) in [
        (
            &["shop_en", "shop_pt"][..],
            "en, fr",
            "fr",
            "no catalog of the message set 'Messages' is in it",
            Mark { line: 4, col: 19 },
        ),
        // The other message set has one.
        (
            &["shop_pt", "channel_en"],
            "pt",
            "pt",
            "its catalogs are in 'en'",
            Mark { line: 4, col: 15 },
        ),
    ] {
        let default = supported.split(',').next().expect("one");
        let config = parse_deploy_str(&deployment(supported, default)).expect("read");
        let refused = built(catalogs, Some(&config));
        let record = record(&refused);
        assert_eq!(record.code, DiagnosticCode::ValidationMessageCatalog);
        assert_eq!(record.actual.as_deref(), Some(language));
        assert!(record.message.contains(words), "{}", record.message);
        assert_eq!(refused.location.file, config.label());
        assert_eq!(
            (refused.location.line, refused.location.col),
            (Some(mark.line), Some(mark.col))
        );
    }
}

/// An amount below two is `one` in Portuguese and `other` in European Portuguese, which no catalog
/// is in: the message is refused where it is written.
#[test]
fn a_message_is_held_to_each_language_that_reaches_it() {
    let config = parse_deploy_str(&deployment("pt, pt-PT", "pt")).expect("read");
    let refused = built(&["shop_pt"], Some(&config));
    let record = record(&refused);
    assert_eq!(
        record.code,
        DiagnosticCode::ValidationMessageArgument,
        "{}",
        record.message
    );
    assert_eq!(record.actual.as_deref(), Some("one"));
    for words in ["in 'pt-PT'", "the nearest catalog to it is in 'pt'"] {
        assert!(record.message.contains(words), "{}", record.message);
    }
    let path = fixture("shop_pt");
    assert_eq!(Path::new(&refused.location.file), path);
    let text = std::fs::read_to_string(path).expect("the catalog");
    let row = text
        .lines()
        .position(|line| line.starts_with("one {{{$amount}"))
        .expect("the variant")
        + 1;
    assert_eq!(refused.location.line, u32::try_from(row).ok());
}

/// A catalog of the root reaches every language, and the data the messages are written by does not
/// hold every one: the language is refused by its name, at the catalog that would be written in it.
#[test]
fn a_supported_language_the_compiled_data_does_not_hold_is_refused_by_its_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let set = dir.path().join("channel.scxml");
    std::fs::copy(fixture("channel"), set).expect("copy the message set");
    let text = std::fs::read_to_string(fixture("channel_en")).expect("the catalog");
    let path = dir.path().join("channel_root.scxml");
    let of_the_root = text
        .replace("xml:lang=\"en\"", "xml:lang=\"und\"")
        .replace("channel_en", "channel_root");
    std::fs::write(&path, of_the_root).expect("write a catalog");
    let build = |supported: &str| {
        let config = parse_deploy_str(&deployment(supported, "ja")).expect("read");
        compile_scxml_with_imports(
            &[],
            &[&path],
            &sce_build::find_template_dir(),
            Language::Rust,
            &ForgeCompileOptions::default(),
            Some(&config),
        )
    };
    build("ja, cy").unwrap_or_else(|refused| panic!("{refused:?}"));
    let refused = build("ja, gsw").expect_err("the build is refused");
    let record = record(&refused);
    assert_eq!(
        record.code,
        DiagnosticCode::ValidationMessageCatalog,
        "{}",
        record.message
    );
    assert_eq!(record.actual.as_deref(), Some("gsw"));
    for words in [
        "does not hold the language 'gsw'",
        "the deployment supports the language, and the nearest catalog to it is in 'und'",
    ] {
        assert!(record.message.contains(words), "{}", record.message);
    }
    assert_eq!(Path::new(&refused.location.file), path);
}

#[test]
fn a_message_set_has_one_catalog_to_a_language_and_each_inherits_from_the_nearest() {
    for (catalogs, document, subject, words) in [
        (
            &["shop_en", "shop_en_001", "shop_en_gb", "shop_uk"][..],
            "shop_en_gb",
            "Inherited",
            "'shop_en_001' in 'en-001' is nearer",
        ),
        (
            &["shop_en", "shop_en_gb", "shop_uk"],
            "shop_uk",
            "shop_uk",
            "'shop_en_gb' is a catalog of the message set 'Messages' in the same language",
        ),
    ] {
        let refused = built(catalogs, None);
        let record = record(&refused);
        assert_eq!(
            record.code,
            DiagnosticCode::ValidationMessageCatalog,
            "{}",
            record.message
        );
        assert_eq!(record.actual.as_deref(), Some(subject));
        assert!(record.message.contains(words), "{}", record.message);
        assert_eq!(Path::new(&refused.location.file), fixture(document));
    }
}

#[test]
fn the_languages_of_a_deployment_are_canonical_each_named_once_with_a_default_among_them() {
    for (supported, default, words, mark) in [
        ("", "en", "names no language", Mark { line: 4, col: 3 }),
        ("en, iw", "en", "which is 'he'", Mark { line: 4, col: 19 }),
        (
            "en, english language",
            "en",
            "'english language' is no language identifier",
            Mark { line: 4, col: 19 },
        ),
        (
            "zh, zh-Hans",
            "zh",
            "'zh-Hans' and 'zh' are one language",
            Mark { line: 4, col: 19 },
        ),
        (
            "en, pt",
            "fr",
            "the default 'fr' is none of the supported languages, en, pt",
            Mark { line: 5, col: 12 },
        ),
    ] {
        let text = deployment(supported, default);
        let err = parse_deploy_str(&text).expect_err("refused");
        assert!(err.to_string().contains(words), "{err}");
        assert_eq!(err.mark_in(&text), Some(mark), "{err}");
    }
}
