// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Unicode pin names the data the lock holds (docs/adr/0158, D6): every `icu_*` crate
//! `Cargo.lock` resolves is at the ICU4X version `unicode/pin.toml` names, and every `icu_*`
//! crate the workspace requires, it requires exactly at that version. So the Unicode a build
//! reads moves only with the pin, never with a refresh of the lock.
//!
//! The conformance data of the normal forms is part of the pin (docs/adr/0188, D7): the committed
//! `unicode/NormalizationTest.txt` is the file the pin hashes, of the Unicode version it names, and
//! the growth of NFKC the pin names is the one the runtime bounds a normal form by (docs/adr/0188,
//! D1).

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
        assert_eq!(
            *version, icu4x,
            "Cargo.lock holds {name} {version}, and unicode/pin.toml names ICU4X {icu4x}"
        );
    }

    let workspace = table(WORKSPACE, "Cargo.toml");
    let required = workspace["workspace"]["dependencies"]
        .as_table()
        .expect("the root Cargo.toml has [workspace.dependencies]");
    let exactly = format!("={icu4x}");
    let mut pinned = 0;
    for (name, requirement) in required {
        if name.starts_with("icu_") {
            let version = requirement
                .as_str()
                .or_else(|| requirement.get("version").and_then(toml::Value::as_str));
            assert_eq!(
                version,
                Some(exactly.as_str()),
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
