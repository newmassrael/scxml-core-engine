// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0153, step 4: the build prints where a state of a machine holds a
//! reference to a blob, at every depth D4 names, so that the write that keeps the
//! state names every blob it reaches. What the runtime lists by it, of a machine
//! that runs, is held by `backends/rust/scenarios/src/blob.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

/// The unit `sce-codegen generate -l rust` writes of the document at `path`.
fn unit(path: &Path) -> String {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf();
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(root)
        .args(["generate", "--with-imports", "-l", "rust", "-o"])
        .arg(out_dir.path())
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "{}: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stem = path.file_stem().expect("a file").to_string_lossy();
    std::fs::read_to_string(out_dir.path().join(format!("{stem}_sm.rs"))).expect("the unit")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Each place `unit` names in the list `list` of its `BLOBS`: what it is below,
/// and its steps with the runtime's path taken off.
fn places(unit: &str, list: &str) -> Vec<(String, String)> {
    let blobs = unit
        .split_once("const BLOBS:")
        .unwrap_or_else(|| panic!("no BLOBS in:\n{unit}"))
        .1;
    let list = blobs
        .lines()
        .find_map(|line| line.trim().strip_prefix(&format!("{list}: &[")))
        .unwrap_or_else(|| panic!("no list `{list}` in:\n{blobs}"));
    list.split("BlobPlace { of: \"")
        .skip(1)
        .map(|place| {
            let (of, path) = place.split_once("\", path: &[").expect("a path");
            let path = path.split_once("] }").expect("its end").0;
            (
                of.to_string(),
                path.replace("::sce_rust_runtime::saved_state::HeldStep::", ""),
            )
        })
        .collect()
}

fn named(places: &[(&str, &str)]) -> Vec<(String, String)> {
    places
        .iter()
        .map(|(of, path)| (of.to_string(), path.to_string()))
        .collect()
}

/// A variable that is a reference, a record's field, an element of a list, a value
/// of a map and a case of a union are each named, and so is a reference in the data
/// of an event the machine is sent or sends; a case that holds none is not.
#[test]
fn a_machine_prints_the_place_of_every_reference_its_state_holds() {
    let unit = unit(&fixture("blob_machine/blob_shelf.scxml"));
    let pictured = r#"Case { tag: "kind", variant: "pictured" }"#;
    let item = |before: &str| {
        [
            format!(r#"{before}Field("photo")"#),
            format!(r#"{before}Field("more"), Items"#),
        ]
    };
    let of_item = item("");
    let of_fact = item(&format!("{pictured}, "));
    assert_eq!(
        places(&unit, "variables"),
        named(&[
            ("cover", ""),
            ("item", &of_item[0]),
            ("item", &of_item[1]),
            ("photos", "Items"),
            ("numbered", "Items, Part(1)"),
            ("fact", &of_fact[0]),
            ("fact", &of_fact[1]),
        ])
    );
    let put_item = item(r#"Field("item"), "#);
    let put_fact = item(&format!(r#"Field("fact"), {pictured}, "#));
    assert_eq!(
        places(&unit, "events"),
        named(&[
            ("host.blob.ref", ""),
            ("shelf.item", &of_item[0]),
            ("shelf.item", &of_item[1]),
            ("shelf.put", r#"Field("cover")"#),
            ("shelf.put", &put_item[0]),
            ("shelf.put", &put_item[1]),
            ("shelf.put", r#"Field("photos"), Items"#),
            ("shelf.put", &put_fact[0]),
            ("shelf.put", &put_fact[1]),
            ("shelf.shown", r#"Field("cover")"#),
        ])
    );
    assert!(
        unit.contains(r#"ChildBlobPlaces { invoke: "loan", document: "#),
        "the child that holds one is named:\n{unit}"
    );
}

/// docs/adr/0153, D3: each send of an event whose data may hold a reference passes
/// the door where it leaves the session, the two of `shelf.shown` and no other.
#[test]
fn a_send_of_an_event_that_carries_a_reference_passes_the_door() {
    let unit = unit(&fixture("blob_machine/blob_shelf.scxml"));
    let crossings = unit.matches("engine.blobs_sent(").count();
    let of_shown =
        r#"engine.blobs_sent(self.session_id.as_deref().unwrap_or(""), "shelf.shown", event_data)"#;
    assert_eq!(unit.matches(of_shown).count(), 2, "{unit}");
    assert_eq!(crossings, 2);
}

/// A machine whose types reach no reference, and whose child's reach none, is
/// printed as it was before there were any.
#[test]
fn a_machine_that_reaches_no_blob_prints_no_place() {
    for name in [
        "decimal_machine/decimal_order.scxml",
        "decimal_machine/decimal_split.scxml",
    ] {
        let unit = unit(&fixture(name));
        assert!(!unit.contains("BLOBS"), "{name}:\n{unit}");
        assert!(!unit.contains("blobs_sent"), "{name}:\n{unit}");
    }
}
