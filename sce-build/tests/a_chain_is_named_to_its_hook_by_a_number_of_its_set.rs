// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D7, sixteenth amendment: the site a hook is shown an entry at
//! is a number, the first 32 bits of the SHA-256 of `<codec>.<field>`.
//!
//! Two chains of one set whose numbers are equal are refused by name
//! (`manifest/chain-site-collision`) on every backend, whether its site is the
//! number or the two names, by each entry that sees a set: the walk of a run's
//! documents, the check of several documents, the compile of a set, and the
//! compile of one document over what its imports reach. The pairs here are
//! real: they were found by trying names until two came to one number.
//!
//! The two names a number stands for are answered by one function of a set, in
//! its module of shared bodies, or of a codec generated alone, in its module.
//! What the function answers is held where the generated code runs
//! (`a_set_reads_the_views_of_one_shape_by_one_body.rs` and
//! `backends/rust/forge-conformance/tests/forge_chain_admission_sets.rs`).

use crate::common;

use std::path::{Path, PathBuf};

use common::{chain_site, shared_set};
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, ToDiagnostics};
use sce_build::generator::Language;
use sce_build::import_closure::{walk, WalkOptions};
use sce_build::{compile_scxml_with_imports, ForgeCompileOptions};

/// The entry codec of every chain of these documents: a header whose `Z` says
/// that another entry follows, and a byte.
const ENTRY: &str = "codec_chain_admit_entry";

/// Two chains of two codecs whose sites are one number.
const PAIR: [(&str, &str); 2] = [
    ("codec_site_first", "ext_569"),
    ("codec_site_second", "ext_28426"),
];

/// The number of both.
const PAIR_NUMBER: u32 = 0x2e23_8efd;

/// A codec whose two chains are one number, `0x3256331a`.
const BOTH: (&str, [&str; 2]) = ("codec_site_both", ["ext_2493", "ext_20900"]);

/// The codec document named `name`: a byte, then the chains `chains`, each on
/// a row of its own from row 7.
fn codec(name: &str, chains: &[&str]) -> String {
    let chains: String = chains
        .iter()
        .enumerate()
        .map(|(at, id)| {
            format!(
                "    <sce:tlv-chain id=\"{id}\" type=\"{ENTRY}\" sce:byte=\"{}\" max-depth=\"4\" \
                 terminate-on=\"entry-flag\" entry-flag-name=\"Z\"/>\n",
                at + 1
            )
        })
        .collect();
    format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\"\n\
         \x20      sce:kind=\"codec\" sce:default-endian=\"big\" name=\"{name}\">\n\
         \x20 <sce:import src=\"{ENTRY}.scxml\" kind=\"codec\" as=\"{ENTRY}\"/>\n\
         \x20 <datamodel>\n\
         \x20   <sce:field id=\"kind\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"8\"/>\n\
         \x20   <!-- the chains -->\n\
         {chains}\
         \x20 </datamodel>\n\
         </scxml>\n"
    )
}

/// A codec that embeds `first` and then `second`, each a codec of its own
/// document, and declares no chain.
fn embedding(name: &str, first: &str, second: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="{first}.scxml" kind="codec" as="{first}"/>
  <sce:import src="{second}.scxml" kind="codec" as="{second}"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="one" type="{first}" sce:byte="1"/>
    <sce:embed id="two" type="{second}" sce:byte="2"/>
  </datamodel>
</scxml>
"#
    )
}

/// Write each of `documents`, by its name, and the entry codec to `dir`, and
/// answer the paths of the documents.
fn written(dir: &Path, documents: &[(&str, String)]) -> Vec<PathBuf> {
    let entry = format!("{ENTRY}.scxml");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources")
            .join(&entry),
        dir.join(&entry),
    )
    .expect("copy the entry codec");
    documents
        .iter()
        .map(|(name, text)| {
            let path = dir.join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path
        })
        .collect()
}

/// The options a generation for `language` names: Go qualifies every import by
/// its module.
fn options_of(language: Language) -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: matches!(language, Language::Go)
            .then(|| "example.com/generated".to_string()),
        ..Default::default()
    }
}

/// Hold `diagnostics`, which `of` answered, to the one refusal of the two
/// chains `chain` and `first` of the number `number`, at the later chain's row
/// of its document and with the row of the earlier as the related place.
fn is_the_refusal(
    diagnostics: &[Diagnostic],
    of: &str,
    number: u32,
    chain: ((&str, &str), u32),
    first: ((&str, &str), u32),
) {
    let [refused] = diagnostics else {
        panic!("{of} answers one refusal: {diagnostics:?}");
    };
    assert_eq!(
        refused.code,
        DiagnosticCode::ManifestChainSiteCollision,
        "{of}: {}",
        refused.message
    );
    for said in [
        format!("'{}.{}'", chain.0 .0, chain.0 .1),
        format!("'{}.{}'", first.0 .0, first.0 .1),
        format!("{number:#010x}"),
    ] {
        assert!(
            refused.message.contains(&said),
            "{of} does not say {said}: {}",
            refused.message
        );
    }
    let ends_at = |file: &str, name: &str| {
        Path::new(file).file_stem().and_then(|stem| stem.to_str()) == Some(name)
    };
    let at = refused.location.as_ref().expect("a refusal has a place");
    assert!(
        ends_at(&at.file, chain.0 .0) && at.line == Some(chain.1),
        "{of} stands at another place than the later chain: {at:?}"
    );
    let related: Vec<_> = refused.related.iter().map(|site| &site.location).collect();
    assert!(
        related
            .iter()
            .any(|at| ends_at(&at.file, first.0 .0) && at.line == Some(first.1)),
        "{of} does not lead to the earlier chain: {related:?}"
    );
}

/// The numbers the tests stand on are what the ADR says they are.
#[test]
fn the_pairs_are_one_number_each() {
    for (codec, field) in PAIR {
        assert_eq!(chain_site::number(codec, field), PAIR_NUMBER);
    }
    for field in BOTH.1 {
        assert_eq!(chain_site::number(BOTH.0, field), 0x3256_331a);
    }
}

/// Two documents of one set, neither of which imports the other, whose chains
/// are one number, are refused by every entry that sees the set, on every
/// backend: the walk of a run's documents, which knows no backend, the check
/// of several documents, whose documents each pass alone, and the compile of
/// the set.
///
/// Turns red where one of the three holds no `ChainSites`, or where a backend
/// whose site is the two names is let through.
#[test]
fn two_documents_of_a_set_whose_chains_are_one_number_are_refused() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let [first, second] = PAIR;
    let paths = written(
        dir.path(),
        &[
            (first.0, codec(first.0, &[first.1])),
            (second.0, codec(second.0, &[second.1])),
        ],
    );
    let named: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    let refused = walk(&named, WalkOptions::default()).expect_err("the walk refuses the set");
    is_the_refusal(
        &refused.into_located().to_diagnostics(),
        "the walk",
        PAIR_NUMBER,
        (second, 7),
        (first, 7),
    );
    for &language in Language::ALL {
        let options = options_of(language);
        let checks = sce_build::check_forge_files(&paths, language, &[], &options);
        let refused: Vec<&sce_build::ForgeFileCheck> =
            checks.iter().filter(|check| !check.passed()).collect();
        let [refused] = refused.as_slice() else {
            panic!("the check of the two on {language:?} answers one refusal: {checks:?}");
        };
        assert_eq!(refused.path, paths[1]);
        is_the_refusal(
            &refused.diagnostics,
            &format!("the check on {language:?}"),
            PAIR_NUMBER,
            (second, 7),
            (first, 7),
        );
        let forge: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
        let refused = compile_scxml_with_imports(
            &[],
            &forge,
            &sce_build::find_template_dir_for(language),
            language,
            &options,
            None,
        )
        .err()
        .unwrap_or_else(|| panic!("the set compiles on {language:?}"));
        is_the_refusal(
            &refused.to_diagnostics(),
            &format!("the compile of the set on {language:?}"),
            PAIR_NUMBER,
            (second, 7),
            (first, 7),
        );
    }
}

/// One document is refused for two chains its imports reach and for two of its
/// own, on every backend, whoever compiles it; and with one name another, each
/// passes, so the refusal is of the number.
///
/// Turns red where `cross_kind_check::check` holds the document's own chains
/// alone, or none.
#[test]
fn a_document_that_reaches_two_chains_of_one_number_is_refused() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let [first, second] = PAIR;
    let paths = written(
        dir.path(),
        &[
            (
                "codec_site_pair",
                embedding("codec_site_pair", first.0, second.0),
            ),
            (BOTH.0, codec(BOTH.0, &BOTH.1)),
            (first.0, codec(first.0, &[first.1])),
            (second.0, codec(second.0, &[second.1])),
        ],
    );
    let refused_on = |path: &Path, language: Language| {
        sce_build::compile_forge_file(path, language, &[], &options_of(language))
            .err()
            .unwrap_or_else(|| panic!("{} generates for {language:?}", path.display()))
            .to_diagnostics()
    };
    for &language in Language::ALL {
        is_the_refusal(
            &refused_on(&paths[0], language),
            &format!("the compile over the imports on {language:?}"),
            PAIR_NUMBER,
            (second, 7),
            (first, 7),
        );
        is_the_refusal(
            &refused_on(&paths[1], language),
            &format!("the compile of the two chains on {language:?}"),
            0x3256_331a,
            ((BOTH.0, BOTH.1[1]), 8),
            ((BOTH.0, BOTH.1[0]), 7),
        );
    }

    let apart = tempfile::tempdir().expect("a scratch folder");
    let paths = written(
        apart.path(),
        &[
            (
                "codec_site_pair",
                embedding("codec_site_pair", first.0, second.0),
            ),
            (first.0, codec(first.0, &[first.1])),
            (second.0, codec(second.0, &["ext_28427"])),
        ],
    );
    sce_build::compile_forge_file(
        &paths[0],
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("chains of two numbers are refused: {e:?}"));
}

/// Each generated site is the number and no text, and the names are answered
/// once: by the set's one function, over each chain of the set and in no codec
/// of it, or by the codec's own where it is generated alone. A codec with no
/// chain answers none.
///
/// Turns red where `generator.rs` hands the module no chain of a codec, prints
/// a second function in a codec of a set, or a site by its names.
#[test]
fn the_names_a_number_stands_for_are_answered_once() {
    let entry = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources")
            .join(format!("{ENTRY}.scxml")),
    )
    .expect("the entry codec is readable");
    let documents: Vec<(String, String)> = vec![
        ("codec_site_a".to_string(), codec("codec_site_a", &["exts"])),
        (
            "codec_site_b".to_string(),
            codec("codec_site_b", &["exts", "more"]),
        ),
        (ENTRY.to_string(), entry),
    ];
    let chains = [
        ("codec_site_a", "exts"),
        ("codec_site_b", "exts"),
        ("codec_site_b", "more"),
    ];
    const ASKED: &str = "pub fn chain_site_name(";
    const NAMES: &str = "::sce_forge_runtime::codec::chain_site_text(site, ";
    for as_a_set in [true, false] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = shared_set::generated(dir.path(), &documents, as_a_set);
        for (codec, field) in chains {
            let code = shared_set::flat(set.code(codec));
            let site = format!(
                "pub const {}_{}_SITE: ::sce_forge_runtime::codec::ChainSite = \
                 ::sce_forge_runtime::codec::ChainSite::new({:#010x});",
                codec.to_uppercase(),
                field.to_uppercase(),
                chain_site::number(codec, field)
            );
            assert!(
                code.contains(&site),
                "{codec} does not print `{site}`:\n{code}"
            );
            assert_eq!(
                code.matches(ASKED).count(),
                usize::from(!as_a_set),
                "{codec} answers its chains' names other than once in its set:\n{code}"
            );
        }
        let module = shared_set::flat(&set.shared);
        if as_a_set {
            assert_eq!(module.matches(ASKED).count(), 1, "{module}");
            assert!(
                module.contains(&format!(
                    "{NAMES}\"codec_site_aextscodec_site_bextscodec_site_bmore\", NAMES)"
                )),
                "the set's one function does not hold each chain of the set:\n{module}"
            );
            for (codec, field) in chains {
                assert_eq!(
                    module
                        .matches(&format!(
                            "ChainSite::new({:#010x})",
                            chain_site::number(codec, field)
                        ))
                        .count(),
                    1,
                    "{codec}.{field} is answered other than once:\n{module}"
                );
            }
        } else {
            assert!(
                module.is_empty(),
                "documents generated alone share: {module}"
            );
            let of_b = shared_set::flat(set.code("codec_site_b"));
            assert!(
                of_b.contains(&format!(
                    "{NAMES}\"codec_site_bextscodec_site_bmore\", NAMES)"
                )),
                "codec_site_b does not answer its two chains:\n{of_b}"
            );
        }
        assert!(
            !set.code(ENTRY).contains(ASKED),
            "a codec with no chain answers a chain's names"
        );
    }
}
