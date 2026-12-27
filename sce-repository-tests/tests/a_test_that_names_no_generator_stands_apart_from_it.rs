// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which of two packages an integration test stands in is what it names.
//!
//! Every test of `sce-build` is a program linked with the generator, compiled
//! and run again for each change of it. So a test that names nothing of the
//! generator stands in this package (docs/adr/0245, the amendment of 2026-12-27
//! on these tests), and nothing but this says so: a test written into the other
//! directory compiles there, passes, and costs a link a change from then on.
//!
//! What names the generator is its library (`sce_build`), its program
//! (`CARGO_BIN_EXE_sce-codegen`), or a module of the tests' own shared one,
//! which is there because it does.
//!
//! The same holds of every other package: one that links the generator into its
//! tests says why.

use sce_repository_tests as common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use common::generator_sources::{packages, test_sources};
use common::rust_source::{code_mask, code_only, continues_ident};

/// Tests that name nothing of the generator and stand with it, each with why.
const STAND_WITH_THE_GENERATOR: &[(&str, &str)] = &[(
    "codegen_hash_root_gate",
    "a ledger binds a section to the file where it stands, and only the ledger's own tool \
     writes a binding",
)];

/// The one package of the generator any test may link: what finds a program on a
/// machine, which names nothing of the generator itself.
const LINKED: &str = "sce-gen-toolchain";

/// The packages outside `sce-build/` whose library or tests link the generator,
/// each with what it asks of it.
const LINK_THE_GENERATOR: &[(&str, &str)] = &[
    (
        "backends/rust/generator-judged",
        "what the Rust runtimes do, judged by the generator's own checkers, in one program",
    ),
    ("sce-build-wasm", "the generator, for a page"),
    (
        "sce-forge-goldens",
        "the judge of the goldens the generator writes",
    ),
];

/// What the module path `head` is followed by at each place `code` writes it: the
/// name after it, or each name that begins a path of the braces after it.
fn named_below<'a>(code: &'a str, head: &str) -> BTreeSet<&'a str> {
    let word = |text: &'a str| {
        let end = text.find(|c| !continues_ident(c)).unwrap_or(text.len());
        &text[..end]
    };
    let mut names = BTreeSet::new();
    for (at, _) in code.match_indices(head) {
        if code[..at].ends_with(continues_ident) {
            continue;
        }
        let after = code[at + head.len()..].trim_start();
        let Some(braced) = after.strip_prefix('{') else {
            names.insert(word(after));
            continue;
        };
        let mut depth = 0;
        let mut begins = true;
        for (at, c) in braced.char_indices() {
            if depth == 0 && begins && continues_ident(c) {
                names.insert(word(&braced[at..]));
            }
            begins = depth == 0 && (c == ',' || begins && c.is_whitespace());
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                _ => {}
            }
        }
    }
    names
}

/// The modules `source` declares, public or not.
fn declared(source: &str) -> BTreeSet<String> {
    code_mask(source)
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches("pub ");
            let name = line.strip_prefix("mod ")?.strip_suffix(';')?;
            Some(name.trim().to_string())
        })
        .collect()
}

/// Whether the test `source` names the generator, `shared` being the modules
/// the generator's tests keep to themselves.
fn names_the_generator(source: &str, shared: &BTreeSet<String>) -> bool {
    let code = code_mask(source);
    let library = code.match_indices("sce_build").any(|(at, name)| {
        let after = &code[at + name.len()..];
        !code[..at].ends_with(continues_ident) && !after.starts_with(continues_ident)
    });
    // The name of the program is a literal.
    let program = code_only(source).contains("CARGO_BIN_EXE_");
    library
        || program
        || named_below(&code, "common::")
            .iter()
            .any(|name| shared.contains(*name))
}

/// Turns red if a test of `sce-build` names nothing of the generator, or if one
/// that is said to have a reason for it names it after all or is gone.
#[test]
fn a_test_of_the_generators_package_names_the_generator() {
    let root = common::repository::root();
    let directory = root.join("sce-build/tests");
    let read = |path: &Path| {
        fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    };
    let shared = declared(&read(&directory.join("common/mod.rs")));
    assert!(
        shared.contains("corpus"),
        "the modules of the generator's tests were not read: {shared:?}"
    );

    let mut apart = BTreeSet::new();
    let mut with_the_generator = 0;
    for path in test_sources(&root) {
        if !path.starts_with(&directory) {
            continue;
        }
        if names_the_generator(&read(&path), &shared) {
            with_the_generator += 1;
        } else {
            let name = path.file_stem().expect("a test has a name");
            apart.insert(name.to_string_lossy().into_owned());
        }
    }
    assert!(
        with_the_generator > 500,
        "{with_the_generator} tests of sce-build name the generator, where hundreds do: the \
         reading broke"
    );
    let known: BTreeSet<String> = STAND_WITH_THE_GENERATOR
        .iter()
        .map(|(name, _)| name.to_string())
        .collect();
    let misplaced: Vec<&String> = apart.difference(&known).collect();
    assert!(
        misplaced.is_empty(),
        "these tests of sce-build name nothing of the generator, and each is linked with it and \
         run again for every change of it: move them to sce-repository-tests/tests, where what \
         they share is `sce_repository_tests`: {misplaced:?}"
    );
    let stale: Vec<&String> = known.difference(&apart).collect();
    assert!(
        stale.is_empty(),
        "STAND_WITH_THE_GENERATOR gives a reason for tests that name the generator or are gone: \
         {stale:?}"
    );
}

/// The packages of `generator` that the tables `tables` of `manifest` name, but
/// [`LINKED`].
fn linked(
    manifest: &toml::Value,
    tables: &[&str],
    generator: &BTreeSet<String>,
) -> BTreeSet<String> {
    tables
        .iter()
        .filter_map(|table| manifest.get(*table)?.as_table())
        .flat_map(|table| table.keys())
        .filter(|name| generator.contains(*name) && *name != LINKED)
        .cloned()
        .collect()
}

/// Turns red if a package outside the generator links it into its library or its
/// tests and is not said to have a reason, or if one said to have a reason links
/// nothing of it or is gone.
///
/// Cargo gives a dev-dependency to every test target of a package. So where one
/// test asks the generator a question, each test beside it is compiled again for
/// a line of the generator that changes nothing it is generated from, and no
/// compile cache answers for it. Such a question is asked in a package that is
/// for them (docs/adr/0245, the amendment of 2026-12-28).
///
/// A build script links what generates and not `sce-build`, the program above it,
/// whose judges of a generation a script never asks: with it, the script is run
/// again for a line of a judge.
#[test]
fn a_package_that_links_the_generator_has_a_reason() {
    let root = common::repository::root();
    let read = |member: &str| -> toml::Value {
        let path = root.join(member).join("Cargo.toml");
        fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
            .parse()
            .unwrap_or_else(|e| panic!("{} is no TOML: {e}", path.display()))
    };
    let generator: BTreeSet<String> = packages(&root).into_iter().map(|p| p.name).collect();
    assert!(generator.contains(LINKED), "{generator:?}");
    let known: BTreeSet<&str> = LINK_THE_GENERATOR.iter().map(|(at, _)| *at).collect();

    let workspace = read("");
    let members = workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members");
    let mut linking = BTreeSet::new();
    let mut scripts = 0;
    for member in members.iter().filter_map(|member| member.as_str()) {
        if Path::new(member).starts_with("sce-build") {
            continue;
        }
        let manifest = read(member);
        let of_the_code = linked(&manifest, &["dependencies", "dev-dependencies"], &generator);
        assert!(
            of_the_code.is_empty() || known.contains(member),
            "the library or a test of {member} links {of_the_code:?}, so every test of it is \
             compiled again for a change of the generator: put the one that asks the generator \
             into backends/rust/generator-judged, or say in LINK_THE_GENERATOR why it stands here"
        );
        if !of_the_code.is_empty() {
            linking.insert(member);
        }
        let of_the_script = linked(&manifest, &["build-dependencies"], &generator);
        assert!(
            !of_the_script.contains("sce-build"),
            "the build script of {member} links the generator's program, its judges among it: \
             what a script asks for is in sce-gen-emit or sce-gen-commands"
        );
        scripts += usize::from(!of_the_script.is_empty());
    }
    assert!(
        scripts > 5,
        "{scripts} build scripts link what generates, where a dozen do: the reading broke"
    );
    assert_eq!(
        linking, known,
        "LINK_THE_GENERATOR gives a reason for a package that links nothing of the generator or \
         is gone"
    );
}

/// Each way a test names the generator, and what only looks like one.
#[test]
fn what_names_the_generator_is_code() {
    let shared: BTreeSet<String> = ["corpus", "routes"].map(String::from).into();
    for source in [
        "use sce_build::generator::Language;",
        "fn f() { sce_build::nesting::DEEPEST; }",
        "const PROGRAM: &str = env!(\"CARGO_BIN_EXE_sce-codegen\");",
        "mod common;\nuse common::corpus;",
        "mod common;\nuse common::{workflow, corpus::Document};",
        "mod common;\nuse common::{\n    workflow::{a, b},\n    routes,\n};",
        "mod common;\nfn f() { common::routes::all(); }",
    ] {
        assert!(names_the_generator(source, &shared), "{source}");
    }
    for source in [
        "// sce_build::generator is what this is not about\nfn f() {}",
        "const PATH: &str = \"sce_build::generator\";",
        "fn sce_build_jobs() {}",
        "mod common;\nuse common::{workflow::{corpus, routes}, sourced};",
        "mod common;\nfn corpus() { common::workflow::corpus(); }",
        "use uncommon::corpus;",
    ] {
        assert!(!names_the_generator(source, &shared), "{source}");
    }
    let module = "//! pub mod prose;\npub mod corpus;\nmod routes;\npub use other::thing;\n";
    assert_eq!(declared(module), shared);
}
