// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0086, section 16.3, item 2: the generator names the storage of every
//! collection a Rust machine holds from the deployment of the machine it
//! generates. A machine holding a list, a text, a byte string and a map names
//! `Inline` for each when it is generated for a machine of `platform.class: mcu`
//! or with no deployment, and `Heap` for one of `ap`: the machine declares the
//! storage once, `StorageProbeStorage` (the machine's name and `Storage`), and
//! every collection type it holds names it through `SceStorage`. The
//! class is read from a deployment that places the machine, from
//! `--platform-class` where no deployment is given, and from the class a build
//! script names (`compile_scxml_for_class`) or, where it names none, its
//! target's (section 16.11).
//!
//! docs/adr/0249, D2: a machine whose deployment keeps its tables by their rows holds each map and
//! set it declares in the storage that records what moved in it, and all else, what a table's own
//! entries hold among it, where its class keeps it.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::mesh::deploy::PlatformClass;

/// A machine that holds one collection of each kind.
const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="storage_probe">
  <datamodel>
    <data id="tags" sce:type="list&lt;uint16&gt;[4]" sce:direction="out"/>
    <data id="label" sce:type="string[16]" expr="'idle'" sce:direction="out"/>
    <data id="frame" sce:type="bytes[8]" expr="'ab'" sce:direction="out"/>
    <data id="counts" sce:type="map&lt;uint32, uint32&gt;[4]" sce:direction="out"/>
  </datamodel>
  <state id="idle"/>
</scxml>
"#;

/// A deployment that places the machine on a platform of `class`.
fn deployment(class: &str) -> String {
    let os = if class == "mcu" {
        "bare_metal"
    } else {
        "linux"
    };
    format!(
        "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      storage_probe:\n        \
         source: storage_probe.scxml\n        platform:\n          class: {class}\n          \
         os: {os}\n"
    )
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The machine written into a fresh directory, and its path.
fn written() -> (tempfile::TempDir, PathBuf) {
    written_as(DOCUMENT)
}

/// The machine `document` written into a fresh directory, and its path.
fn written_as(document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("storage_probe.scxml");
    std::fs::write(&path, document).expect("write the machine");
    (dir, path)
}

/// The Rust files `sce-codegen generate` writes for the machine given
/// `extra`, or what it printed where it refused.
fn generated_by_cli(extra: &[&str]) -> Result<String, String> {
    let (dir, path) = written();
    let out_dir = dir.path().join("out");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust", "-o"])
        .arg(&out_dir)
        .args(extra)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned()
            + &String::from_utf8_lossy(&out.stdout));
    }
    let mut code = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    Ok(code)
}

/// The Rust the library generates for the machine under a deployment that
/// places it on a platform of `class`.
fn generated_with_deployment(class: &str) -> String {
    generated_under(DOCUMENT, &deployment(class))
}

/// The Rust the library generates for the machine `document` under `deployment`.
fn generated_under(document: &str, deployment: &str) -> String {
    let (dir, path) = written_as(document);
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(&deploy, deployment).expect("write the deployment");
    let output = sce_build::compile_scxml_lang_with_deploy(
        path.to_str().expect("a UTF-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &deploy,
        None,
    )
    .unwrap_or_else(|e| panic!("the machine generates under {deployment}: {e}"));
    output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `code` declares its storage as `marker`, and each collection it holds names
/// that storage.
fn holds_each_collection_in(code: &str, marker: &str, how: &str) {
    let declared =
        format!("pub type StorageProbeStorage = ::sce_rust_runtime::portable::{marker};");
    assert!(
        code.contains(&declared),
        "{how}: the machine declares its storage as {marker}:\n{code}"
    );
    assert!(
        code.contains("type SceStorage = StorageProbeStorage;"),
        "{how}: the machine names its storage by the one identifier its types name:\n{code}"
    );
    for held in [
        "::sce_rust_runtime::portable::BoundedList<u16, 4, SceStorage>",
        "::sce_rust_runtime::portable::SceString<16, SceStorage>",
        "::sce_rust_runtime::portable::SceBytes<8, SceStorage>",
        "::sce_rust_runtime::BoundedMap<u32, u32, 4, SceStorage>",
    ] {
        assert!(
            code.contains(held),
            "{how}: the machine holds `{held}`:\n{code}"
        );
    }
    // A machine that keeps its collections in itself holds each event's payload
    // in place, so its payload enum is as large as its largest event by design,
    // and it alone allows the lint that asks for a box.
    assert_eq!(
        code.contains("#![allow(clippy::large_enum_variant)]"),
        marker == "Inline",
        "{how}: a machine allows a payload enum as large as its largest event \
         exactly where it keeps its collections inline:\n{code}"
    );
    let other = if marker == "Inline" { "Heap" } else { "Inline" };
    assert!(
        !code.contains(&format!(
            "pub type StorageProbeStorage = ::sce_rust_runtime::portable::{other};"
        )),
        "{how}: the machine declares one storage, {marker}:\n{code}"
    );
}

#[test]
fn a_machine_generated_with_no_deployment_keeps_its_collections_inline() {
    let code = generated_by_cli(&[]).unwrap_or_else(|why| panic!("the machine generates: {why}"));
    holds_each_collection_in(&code, "Inline", "with no deployment");
}

#[test]
fn a_machine_of_a_microcontroller_keeps_its_collections_inline() {
    let code = generated_by_cli(&["--platform-class", "mcu"])
        .unwrap_or_else(|why| panic!("the machine generates for mcu: {why}"));
    holds_each_collection_in(&code, "Inline", "--platform-class mcu");
    holds_each_collection_in(
        &generated_with_deployment("mcu"),
        "Inline",
        "a deployment of class mcu",
    );
}

#[test]
fn a_machine_of_an_application_processor_grows_its_collections() {
    let code = generated_by_cli(&["--platform-class", "ap"])
        .unwrap_or_else(|why| panic!("the machine generates for ap: {why}"));
    holds_each_collection_in(&code, "Heap", "--platform-class ap");
    holds_each_collection_in(
        &generated_with_deployment("ap"),
        "Heap",
        "a deployment of class ap",
    );
}

/// docs/adr/0249, D2: only a table is held in the storage that records what moved in it, where the
/// deployment says `tables: rows`, and a map a table's entry holds is not one. Red if a deployment
/// that does not say so pays for the record, or if an inner map records its own rows, which no store
/// keeps.
#[test]
fn only_the_tables_of_a_machine_record_what_moved_in_them() {
    let document = DOCUMENT.replace(
        "  </datamodel>",
        r#"    <data id="shelves" sce:type="map&lt;uint32, map&lt;uint32, uint32&gt;[2]&gt;[4]"/>
    <data id="seen" sce:type="set&lt;uint32&gt;[4]"/>
  </datamodel>"#,
    );
    let pool = |tables: &str| {
        generated_under(
            &document,
            &format!(
                "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      storage_probe:\n        \
                 source: storage_probe.scxml\n        sessions: {{ key_from: none, idle_ms: \
                 1000{tables} }}\n"
            ),
        )
    };
    let by_rows = pool(", tables: rows");
    let whole = pool("");
    const RECORDS: &str = "type SceTableStorage = ::sce_rust_runtime::portable::Rows;";
    assert!(by_rows.contains(RECORDS), "{by_rows}");
    assert!(!whole.contains("SceTableStorage"), "{whole}");
    const INNER: &str = "::sce_rust_runtime::BoundedMap<u32, u32, 2, SceStorage>";
    for (held, storage) in [
        (
            "::sce_rust_runtime::BoundedMap<u32, u32, 4".to_string(),
            "SceTableStorage",
        ),
        (
            format!("::sce_rust_runtime::BoundedMap<u32, {INNER}, 4"),
            "SceTableStorage",
        ),
        (
            "::sce_rust_runtime::BoundedSet<u32, 4".to_string(),
            "SceTableStorage",
        ),
        (
            "::sce_rust_runtime::portable::BoundedList<u16, 4".to_string(),
            "SceStorage",
        ),
        (
            "::sce_rust_runtime::portable::SceString<16".to_string(),
            "SceStorage",
        ),
        (
            "::sce_rust_runtime::portable::SceBytes<8".to_string(),
            "SceStorage",
        ),
    ] {
        let here = format!("{held}, {storage}>");
        assert!(by_rows.contains(&here), "`{here}`:\n{by_rows}");
        let there = format!("{held}, SceStorage>");
        assert!(whole.contains(&there), "`{there}`:\n{whole}");
    }
}

/// docs/adr/0263, D6: a table the deployment keeps by its rows is searched by
/// its hash index, and one whose type names the sorted lookup is refused by
/// name, as the same machine generates where the tables are kept whole. Red if
/// a sorted table is held in the storage that records what moved, which keeps
/// no order of its keys.
#[test]
fn a_table_of_the_sorted_lookup_is_not_kept_by_its_rows() {
    let document = DOCUMENT.replace(
        "  </datamodel>",
        r#"    <data id="seen" sce:type="set&lt;uint32, lookup:sorted&gt;[4]"/>
  </datamodel>"#,
    );
    let pool = |tables: &str| {
        let (dir, path) = written_as(&document);
        let deploy = dir.path().join("deploy.yaml");
        std::fs::write(
            &deploy,
            format!(
                "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      storage_probe:\n        \
                 source: storage_probe.scxml\n        sessions: {{ key_from: none, idle_ms: \
                 1000{tables} }}\n"
            ),
        )
        .expect("write the deployment");
        sce_build::compile_scxml_lang_with_deploy(
            path.to_str().expect("a UTF-8 path"),
            &sce_build::find_template_dir_for(Language::Rust),
            Language::Rust,
            &deploy,
            None,
        )
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
    };
    assert_eq!(pool(""), Ok(()));
    let refusal = pool(", tables: rows").expect_err("a sorted table is kept by no rows");
    assert!(
        refusal.contains("the sorted lookup") && refusal.contains("docs/adr/0263, D6"),
        "{refusal}"
    );
}

/// The Rust files a build script writes into its `OUT_DIR` for the machine,
/// through `compile_scxml_for_class` where `class` is given and through
/// `compile_scxml` where none is, Cargo stating the target's system as
/// `target_os` where one is given and stating none otherwise. The include
/// shims are left out.
fn generated_by_build_script(class: Option<PlatformClass>, target_os: Option<&str>) -> String {
    let (dir, path) = written();
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("an output directory");
    // The one test of this file that sets `OUT_DIR` and `CARGO_CFG_TARGET_OS`,
    // which a build script reads.
    std::env::set_var("OUT_DIR", &out_dir);
    match target_os {
        Some(os) => std::env::set_var("CARGO_CFG_TARGET_OS", os),
        None => std::env::remove_var("CARGO_CFG_TARGET_OS"),
    }
    let files = [path.to_str().expect("a UTF-8 path")];
    match class {
        Some(class) => sce_build::compile_scxml_for_class(&files, class),
        None => sce_build::compile_scxml(&files),
    }
    std::env::remove_var("CARGO_CFG_TARGET_OS");
    let mut code = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".rs") && !name.ends_with(".include.rs") {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    code
}

/// A build script, which no deployment speaks for, names the class of the host
/// it builds for whatever its target is; with none it builds for its target's
/// (docs/adr/0086, section 16.11): a hosted one keeps the collections on the
/// heap and one with no system keeps them in the machine, and where nothing
/// states a target they stay inline. Turns red when `compile_scxml_configured`
/// lets the target override a class the script names, or stops reading it.
#[test]
fn a_build_script_names_the_class_of_its_host() {
    holds_each_collection_in(
        &generated_by_build_script(Some(PlatformClass::Ap), Some("none")),
        "Heap",
        "a build script for ap",
    );
    holds_each_collection_in(
        &generated_by_build_script(Some(PlatformClass::Mcu), Some("linux")),
        "Inline",
        "a build script for mcu",
    );
    holds_each_collection_in(
        &generated_by_build_script(None, Some("linux")),
        "Heap",
        "a build script that names no class, for a hosted target",
    );
    holds_each_collection_in(
        &generated_by_build_script(None, Some("none")),
        "Inline",
        "a build script that names no class, for a target with no system",
    );
    holds_each_collection_in(
        &generated_by_build_script(None, None),
        "Inline",
        "a build script that names no class and no target",
    );
}

/// The class is the deployment's where one places the machine, so the flag is
/// not given beside one; a class the flag does not know is refused by name.
#[test]
fn the_class_is_given_once_and_by_its_name() {
    let (dir, _) = written();
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(&deploy, deployment("ap")).expect("write the deployment");
    let deploy = deploy.to_str().expect("a UTF-8 path").to_string();
    assert!(
        generated_by_cli(&["--platform-class", "ap", "--deploy", &deploy]).is_err(),
        "a class beside a deployment is refused"
    );
    let why = generated_by_cli(&["--platform-class", "desktop"])
        .expect_err("a class no platform has is refused");
    assert!(
        why.contains("desktop"),
        "the refusal names the class:\n{why}"
    );
}
