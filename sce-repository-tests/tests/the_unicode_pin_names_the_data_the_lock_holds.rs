// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Unicode pin names the data the lock holds (docs/adr/0158, D6): every `icu_*` crate
//! `Cargo.lock` resolves is at the ICU4X version `unicode/pin.toml` names, or at the one it names
//! for that crate, and every `icu_*` crate the workspace requires, it requires exactly at that
//! version. So the Unicode a build reads moves only with the pin, never with a refresh of the lock.
//!
//! The conformance data of the normal forms is part of the pin (docs/adr/0188, D7): the committed
//! `unicode/NormalizationTest.txt` is the file the pin hashes, of the Unicode version it names, and
//! the growth of NFKC the pin names is the one the runtime bounds a normal form by (docs/adr/0188,
//! D1).
//!
//! So is the published test suite of MessageFormat 2 (docs/adr/0158, order of work 3): the files
//! under `unicode/message_format` are the ones the pin hashes, of the specification of the CLDR
//! version it names. And so are the files of CLDR under `unicode/cldr`: the plural rules, whose
//! samples the plural categories of a message are held to (order of work 5), and the texts in the
//! order of the root collation, which a host's collator is held to (order of work 7).

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};

const PIN: &str = include_str!("../../unicode/pin.toml");
const LOCK: &str = include_str!("../../Cargo.lock");
const WORKSPACE: &str = include_str!("../../Cargo.toml");
const CONFORMANCE: &[u8] = include_bytes!("../../unicode/NormalizationTest.txt");

fn table(text: &str, file: &str) -> toml::Table {
    text.parse()
        .unwrap_or_else(|error| panic!("{file} is TOML: {error}"))
}

#[test]
fn the_unicode_pin_names_the_data_the_lock_holds() {
    let pin = table(PIN, "unicode/pin.toml");
    let versions = pin["versions"]
        .as_table()
        .expect("unicode/pin.toml has a [versions] table");
    for name in ["icu4x", "unicode", "cldr"] {
        let version = versions
            .get(name)
            .and_then(toml::Value::as_str)
            .unwrap_or_else(|| panic!("unicode/pin.toml names the {name} version"));
        let parts: Vec<&str> = version.split('.').collect();
        assert!(
            parts.len() == 3 && parts.iter().all(|part| part.parse::<u32>().is_ok()),
            "the {name} version {version:?} is x.y.z"
        );
    }
    let icu4x = versions["icu4x"].as_str().expect("checked above");
    let apart = pin["icu4x_apart"]
        .as_table()
        .expect("unicode/pin.toml has an [icu4x_apart] table");
    let named = |name: &str| {
        let version = apart.get(name).map(|version| version.as_str());
        version.map_or(icu4x, |version| version.expect("a version is a string"))
    };

    let lock = table(LOCK, "Cargo.lock");
    let packages = lock["package"]
        .as_array()
        .expect("Cargo.lock lists packages");
    let mut locked = Vec::new();
    for package in packages {
        let name = package["name"].as_str().expect("a package has a name");
        if name.starts_with("icu_") {
            let version = package["version"]
                .as_str()
                .expect("a package has a version");
            locked.push((name, version));
        }
    }
    assert!(
        locked.iter().any(|(name, _)| *name == "icu_properties"),
        "Cargo.lock holds icu_properties: {locked:?}"
    );
    for (name, version) in &locked {
        let pinned = named(name);
        assert_eq!(
            *version, pinned,
            "Cargo.lock holds {name} {version}, and unicode/pin.toml names it at {pinned}"
        );
    }
    for (name, version) in apart {
        assert!(
            locked.iter().any(|(held, _)| held == name),
            "unicode/pin.toml names {name} at {version}, and Cargo.lock holds no such crate"
        );
        assert_ne!(
            named(name),
            icu4x,
            "unicode/pin.toml names {name} apart, at the version of every other crate"
        );
    }

    let workspace = table(WORKSPACE, "Cargo.toml");
    let required = workspace["workspace"]["dependencies"]
        .as_table()
        .expect("the root Cargo.toml has [workspace.dependencies]");
    let mut pinned = 0;
    for (name, requirement) in required {
        if name.starts_with("icu_") {
            let version = requirement
                .as_str()
                .or_else(|| requirement.get("version").and_then(toml::Value::as_str));
            assert_eq!(
                version,
                Some(format!("={}", named(name)).as_str()),
                "[workspace.dependencies] requires {name} as {requirement}, not exactly at the pin"
            );
            pinned += 1;
        }
    }
    assert!(
        pinned > 0,
        "[workspace.dependencies] requires no icu_* crate"
    );
}

#[test]
fn the_versions_a_unit_asserts_are_the_ones_the_pin_names() {
    let pin = table(PIN, "unicode/pin.toml");
    for (name, asserted) in [
        ("unicode", sce_rust_text::UNICODE_VERSION),
        ("cldr", sce_rust_text::CLDR_VERSION),
    ] {
        assert_eq!(
            pin["versions"][name].as_str(),
            Some(asserted),
            "sce-rust-text holds a unit to the {name} version unicode/pin.toml names"
        );
    }
    assert!(sce_rust_text::is_cldr_version(sce_rust_text::CLDR_VERSION));
    assert!(!sce_rust_text::is_cldr_version("48.2.1"));
    assert!(!sce_rust_text::is_cldr_version("48.2"));
}

#[test]
fn the_conformance_data_is_the_file_the_pin_hashes_of_the_version_it_names() {
    let pin = table(PIN, "unicode/pin.toml");
    let conformance = pin["conformance"]
        .as_table()
        .expect("unicode/pin.toml has a [conformance] table");
    assert_eq!(
        conformance
            .get("normalization_test")
            .and_then(toml::Value::as_str),
        Some("NormalizationTest.txt"),
        "unicode/pin.toml names the conformance data this test reads"
    );
    let digest = format!("{:x}", Sha256::digest(CONFORMANCE));
    assert_eq!(
        conformance.get("sha256").and_then(toml::Value::as_str),
        Some(digest.as_str()),
        "unicode/pin.toml names the SHA-256 of the committed unicode/NormalizationTest.txt"
    );

    let unicode = pin["versions"]["unicode"]
        .as_str()
        .expect("unicode/pin.toml names the Unicode version");
    let header = std::str::from_utf8(CONFORMANCE)
        .expect("unicode/NormalizationTest.txt is UTF-8")
        .lines()
        .next();
    assert_eq!(
        header,
        Some(format!("# NormalizationTest-{unicode}.txt").as_str()),
        "unicode/NormalizationTest.txt is the conformance data of Unicode {unicode}"
    );
}

/// Every file under `current`, by its path from `root` with `/` between its parts, and its
/// SHA-256.
fn digests_under(root: &Path, current: &Path, out: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(current).expect("the directory reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            digests_under(root, &path, out);
            continue;
        }
        let parts: Vec<&str> = path
            .strip_prefix(root)
            .expect("the file is under the directory walked")
            .iter()
            .map(|part| part.to_str().expect("a UTF-8 path"))
            .collect();
        let bytes = std::fs::read(&path).expect("the file reads");
        out.insert(parts.join("/"), format!("{:x}", Sha256::digest(bytes)));
    }
}

/// Holds the directory `directory` under `unicode/` to the files the table `vendored` of the pin
/// hashes.
fn holds_the_files_of(vendored: &toml::Value, directory: &str) {
    let named: BTreeMap<String, String> = vendored["sha256"]
        .as_table()
        .expect("the pin hashes the files of a directory in a table sha256")
        .iter()
        .map(|(path, digest)| {
            let digest = digest.as_str().expect("a digest is a string");
            (path.clone(), digest.to_string())
        })
        .collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../unicode")
        .join(directory);
    let mut held = BTreeMap::new();
    digests_under(&root, &root, &mut held);
    assert_eq!(
        held, named,
        "unicode/{directory} holds the files unicode/pin.toml names, each at its SHA-256"
    );
}

/// The CLDR version `pin` names, as CLDR writes a release of it: with no last part that is zero.
fn cldr_release(pin: &toml::Table) -> &str {
    let cldr = pin["versions"]["cldr"]
        .as_str()
        .expect("unicode/pin.toml names the CLDR version");
    cldr.strip_suffix(".0").unwrap_or(cldr)
}

#[test]
fn the_message_format_suite_is_the_files_the_pin_hashes() {
    let pin = table(PIN, "unicode/pin.toml");
    let suite = &pin["message_format"];
    holds_the_files_of(suite, "message_format");
    let released = cldr_release(&pin);
    assert_eq!(
        suite["tag"].as_str(),
        Some(format!("LDML{released}").as_str()),
        "the suite is the one of the specification of CLDR {released}"
    );
}

#[test]
fn the_cldr_files_are_the_files_the_pin_hashes() {
    let pin = table(PIN, "unicode/pin.toml");
    let files = &pin["cldr"];
    holds_the_files_of(files, "cldr");
    let released = cldr_release(&pin);
    assert_eq!(
        files["tag"].as_str(),
        Some(format!("release-{}", released.replace('.', "-")).as_str()),
        "the files are those of CLDR {released}"
    );
}

#[test]
fn the_pins_nfkc_growth_is_the_one_the_runtime_bounds_a_normal_form_by() {
    let pin = table(PIN, "unicode/pin.toml");
    let growth = pin
        .get("normalization")
        .and_then(|normalization| normalization.get("nfkc_growth"))
        .and_then(toml::Value::as_integer)
        .expect("unicode/pin.toml names [normalization] nfkc_growth");
    assert_eq!(
        usize::try_from(growth).ok(),
        Some(sce_rust_regexp::NFKC_GROWTH),
        "unicode/pin.toml names an NFKC growth of {growth}, and sce_rust_regexp::NFKC_GROWTH is {}",
        sce_rust_regexp::NFKC_GROWTH
    );
}
