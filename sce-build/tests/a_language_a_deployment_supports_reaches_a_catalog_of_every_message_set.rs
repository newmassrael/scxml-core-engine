// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The catalogs of one build and the languages its deployment supports (docs/adr/0158, D2, D3 and
//! D5): a message set has one catalog to a language, each inheriting from the nearest of them, and
//! every language `languages:` supports reaches one of every message set, each of whose messages is
//! held to that language.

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

/// The first refusal of the build of `catalogs` under `deployment`. No backend generates a catalog yet,
/// so one the checks accept is refused for that alone.
fn built(catalogs: &[&str], deployment: Option<&DeployConfig>) -> Located<ForgeError> {
    let paths: Vec<PathBuf> = catalogs.iter().map(|name| fixture(name)).collect();
    let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    compile_scxml_with_imports(
        &[],
        &paths,
        &sce_build::find_template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        deployment,
    )
    .expect_err("no backend generates a catalog")
}

fn record(refused: &Located<ForgeError>) -> Diagnostic {
    refused.error.to_diagnostics().swap_remove(0)
}

#[test]
fn each_language_reaches_the_nearest_catalog_of_every_message_set() {
    for (catalogs, supported) in [
        (&["shop_en", "shop_en_001", "shop_pt"][..], None),
        (&["shop_en", "shop_en_gb"], None),
        // A language with a catalog, one that takes another's whole, and the default.
        (
            &["shop_en", "shop_en_001", "shop_pt"],
            Some(("en, en-AU, pt-BR", "en")),
        ),
        // Two message sets, each with a catalog of the one language.
        (&["shop_en", "channel_en"], Some(("en-US", "en-US"))),
    ] {
        let deployment = supported.map(|(supported, default)| {
            parse_deploy_str(&deployment(supported, default)).expect("the deployment is read")
        });
        let refused = built(catalogs, deployment.as_ref());
        let record = record(&refused);
        assert_eq!(
            record.code,
            DiagnosticCode::GenerateUnsupportedFeature,
            "{catalogs:?}: {}",
            record.message
        );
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
