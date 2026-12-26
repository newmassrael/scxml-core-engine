// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the feature-conformance crate.
//
// A statechart written against a feature model is generated once for every
// build of its product line, each part the variants share written once and
// each part some write under a `#[cfg]` (docs/adr/0057 §9). The generator
// checks that output, build by build, against the machine each variant
// generates alone, by resolving the `#[cfg]` on its syntax tree. That is a
// proof about the text; it is not a compiler. Here the generator runs
// in-process, as `sce-deploy-conformance`'s does, and writes:
//
//   - `lifted`: the machine for every build, its `#[cfg]` over this crate's own
//     features, so that rustc resolves it for whichever feature set the crate
//     is built with;
//   - `variant_none`, `variant_unicast` and `variant_accept`: the machine of
//     each feature set generated alone, which carry no `#[cfg]`.
//
// The tests build the crate under each feature set and ask that `lifted` and
// the variant of that set are one machine.
//
// A second product line, `tests/product_line/ledger.scxml` (docs/adr/0234),
// has sixteen builds, more than one feature set per build of this crate can
// cover. Its machine for every build is compiled once for each of them in this
// one build: `ledger_world_<n>` is that machine with each `feature = "<name>"`
// it writes made the constant `all()` or `any()` the build gives the feature,
// so rustc resolves every `#[cfg]` and `cfg!` of it as that build would, and
// `ledger_alone_<n>` is the machine that build generates alone. `ledger_worlds`
// hands the tests the tables of both, and the machine for every build and the
// largest variant are written as text for the tests to measure.
//
// Every file is wrapped in a `pub mod` in one generated file, because a
// generated file opens with inner attributes (`#![allow(...)]`) that `include!`
// does not accept at a crate's top level but a module body does.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::parser::SCXMLParser;
use sce_build::variant_lift::Variants;
use sce_build::{analyzer, CompileError, ModelEmitOptions};

/// The feature sets the crate is built under, each with the module its variant
/// is generated into.
const FEATURE_SETS: &[(&str, &[&str])] = &[
    ("variant_none", &[]),
    ("variant_unicast", &["session-unicast"]),
    (
        "variant_accept",
        &["session-unicast", "session-unicast-accept"],
    ),
];

fn main() {
    // The library goes as deep as a document asks of it, and the thread of a
    // script's `main` has what its platform gives a program.
    sce_build::stack::run(script);
}

fn script() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set by cargo"));
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set by cargo"),
    );
    let templates = manifest_dir
        .join("../../../tools/codegen/templates")
        .canonicalize()
        .expect("canonicalize tools/codegen/templates");
    let template_dir = templates.join(Language::Rust.template_subdir());
    // The product line every backend's lane reads (docs/adr/0057 §10).
    let product_line = manifest_dir
        .join("../../../tests/product_line")
        .canonicalize()
        .expect("canonicalize tests/product_line");
    let document = product_line.join("session.scxml");
    let document = document.to_str().expect("a path of text");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed={}", product_line.display());
    println!("cargo:rerun-if-changed={}", templates.display());
    for generator in ["../../../sce-build/src", "../../../sce-build/crates"] {
        println!(
            "cargo:rerun-if-changed={}",
            manifest_dir.join(generator).display()
        );
    }

    check_manifest(&manifest_dir.join("Cargo.toml"), document);

    let mut machines = String::new();
    push_module(
        &mut machines,
        "lifted",
        &generate(&template_dir, document, "session", None),
    );
    for (module, features) in FEATURE_SETS {
        let features: Vec<String> = features.iter().map(|f| f.to_string()).collect();
        push_module(
            &mut machines,
            module,
            &generate(&template_dir, document, "session", Some(features)),
        );
    }
    let ledger = product_line.join("ledger.scxml");
    let ledger = ledger.to_str().expect("a path of text");
    push_every_build(&mut machines, &out_dir, &template_dir, ledger, "ledger");
    std::fs::write(out_dir.join("machines.rs"), machines).expect("write machines.rs");
}

/// Every build of the product line `document`, its machine named `stem`,
/// compiled in this one build of the crate (docs/adr/0234): for the `n`th
/// configuration of its model, `<stem>_world_<n>`, the machine for every build
/// as that build reads it ([`in_build`]), and `<stem>_alone_<n>`, the machine
/// that build generates alone; `<stem>_worlds()`, the features of each build
/// with the tables of both, as `{:#?}` prints them; `<STEM>_GATES`, how many
/// conditions the document writes; and, in `OUT_DIR`, the machine for every
/// build and the variant with every feature on as text, `<stem>_lifted.txt` and
/// `<stem>_largest.txt`.
fn push_every_build(
    out: &mut String,
    out_dir: &Path,
    template_dir: &Path,
    document: &str,
    stem: &str,
) {
    let model = SCXMLParser::new()
        .parse_file(document)
        .unwrap_or_else(|e| panic!("parse {document}: {e:?}"));
    let line = model
        .product_line
        .as_ref()
        .unwrap_or_else(|| panic!("{document} is written against no feature model"));
    let builds: Vec<Vec<String>> = line
        .configurations()
        .iter()
        .map(|configuration| {
            line.model()
                .names_of(configuration)
                .map(str::to_string)
                .collect()
        })
        .collect();
    let features: Vec<String> = builds
        .iter()
        .max_by_key(|on| on.len())
        .cloned()
        .unwrap_or_default();
    let lifted = generate(template_dir, document, stem, None);
    let tables = format!("{}_TABLES", stem.to_uppercase());
    let mut worlds = String::new();
    for (n, on) in builds.iter().enumerate() {
        push_module(
            out,
            &format!("{stem}_world_{n}"),
            &in_build(&lifted, &features, on),
        );
        let alone = generate(template_dir, document, stem, Some(on.clone()));
        if on.len() == features.len() {
            std::fs::write(out_dir.join(format!("{stem}_largest.txt")), &alone)
                .expect("write the largest variant");
        }
        push_module(out, &format!("{stem}_alone_{n}"), &alone);
        worlds.push_str(&format!(
            "        (\n            {:?},\n            format!(\"{{:#?}}\", {stem}_world_{n}::{tables}),\n            \
             format!(\"{{:#?}}\", {stem}_alone_{n}::{tables}),\n        ),\n",
            on.join(", ")
        ));
    }
    std::fs::write(out_dir.join(format!("{stem}_lifted.txt")), &lifted)
        .expect("write the machine for every build");
    let text = std::fs::read_to_string(document).unwrap_or_else(|e| panic!("read {document}: {e}"));
    out.push_str(&format!(
        "/// How many conditions `{stem}.scxml` writes.\n\
         pub const {}_GATES: usize = {};\n\n\
         /// Each build of `{stem}.scxml`: the features it turns on, the tables of\n\
         /// the machine for every build compiled in it, and the tables of the\n\
         /// machine it generates alone.\n\
         pub fn {stem}_worlds() -> Vec<(&'static str, String, String)> {{\n    vec![\n{worlds}    ]\n}}\n",
        stem.to_uppercase(),
        text.matches("sce:requires=\"").count()
    ));
}

/// `lifted`, a machine for every build of a product line whose features are
/// `features`, as the build that turns on exactly `on` of them reads it: each
/// `feature = "<name>"` it writes is the constant `all()` where the feature is on
/// and `any()` where it is off. The predicates around them are left as written,
/// so rustc resolves each `#[cfg]` and `cfg!` of the machine itself.
fn in_build(lifted: &str, features: &[String], on: &[String]) -> String {
    features.iter().fold(lifted.to_string(), |text, feature| {
        let constant = if on.contains(feature) {
            "all()"
        } else {
            "any()"
        };
        text.replace(&format!("feature = \"{feature}\""), constant)
    })
}

/// The machine of `document`, named `stem`: for every build when `features` is
/// `None`, else the variant those features select, generated as any document is.
fn generate(
    template_dir: &Path,
    document: &str,
    stem: &str,
    features: Option<Vec<String>>,
) -> String {
    let parse = |features: Option<&[String]>| {
        let parser = SCXMLParser::new();
        let mut parser = match features {
            Some(features) => parser.with_features(features.to_vec()),
            None => parser,
        };
        parser
            .parse_file(document)
            .unwrap_or_else(|e| panic!("parse {document}: {e:?}"))
    };
    let mut model = parse(features.as_deref());
    analyzer::analyze(&mut model, document);
    let variants = match features {
        Some(_) => None,
        None => Variants::derive(
            &model,
            document,
            &SCXMLParser::new,
            &mut |variant| -> Result<(), CompileError> {
                analyzer::analyze(variant, document);
                Ok(())
            },
        )
        .unwrap_or_else(|e| panic!("derive the variants of {document}: {e:?}")),
    };
    let output = sce_build::emit_model_artifacts(
        &model,
        template_dir,
        stem,
        document,
        Language::Rust,
        &ModelEmitOptions {
            variants: variants.as_ref(),
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| panic!("generate {document}: {e:?}"));
    let [(_, machine)] = output.files.as_slice() else {
        panic!(
            "a statechart writes one Rust file, this one wrote {}",
            output.files.len()
        );
    };
    machine.clone()
}

/// Refuse a manifest whose `[features]` table is not the one the feature model
/// of `document` states (docs/adr/0057 §1): the model is the one source of the
/// product line's features and of what each requires, and the manifest is
/// where Cargo reads them. The table's entries are compared line for line,
/// comments and blank lines aside, and a refusal prints the table to write.
fn check_manifest(manifest: &Path, document: &str) {
    let model = SCXMLParser::new()
        .parse_file(document)
        .unwrap_or_else(|e| panic!("parse {document}: {e:?}"));
    let line = model
        .product_line
        .as_ref()
        .unwrap_or_else(|| panic!("{document} is written against no feature model"));
    let stated = line.model().cargo_features();
    let text = std::fs::read_to_string(manifest)
        .unwrap_or_else(|e| panic!("read {}: {e}", manifest.display()));
    let written: Vec<&str> = text
        .lines()
        .map(str::trim)
        .skip_while(|row| *row != "[features]")
        .skip(1)
        .take_while(|row| !row.starts_with('['))
        .filter(|row| !row.is_empty() && !row.starts_with('#'))
        .collect();
    assert!(
        written == stated,
        "the [features] of {} are not those the feature model `{}` states; write:\n\n[features]\n{}\n",
        manifest.display(),
        line.model_name(),
        stated.join("\n")
    );
}

fn push_module(out: &mut String, name: &str, body: &str) {
    out.push_str(&format!("pub mod {name} {{\n{body}\n}}\n"));
}
