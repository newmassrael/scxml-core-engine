// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0086, section 16.3, item 2: the generator names the storage of every
//! collection a Rust machine holds from the deployment of the machine it
//! generates. A machine holding a list, a text, a byte string and a map names
//! `Inline` for each when it is generated for a machine of `platform.class: mcu`
//! or with no deployment, and `Heap` for one of `ap`: the machine declares the
//! storage once, `StorageProbeStorage` (the machine's name and `Storage`), and
//! every collection type it holds names it through `SceStorage`. The
//! class is read from a deployment that places the machine, or from
//! `--platform-class` where no deployment is given.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;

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
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("storage_probe.scxml");
    std::fs::write(&path, DOCUMENT).expect("write the machine");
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
    let (dir, path) = written();
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(&deploy, deployment(class)).expect("write the deployment");
    let output = sce_build::compile_scxml_lang_with_deploy(
        path.to_str().expect("a UTF-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &deploy,
        None,
    )
    .unwrap_or_else(|e| panic!("the machine generates for a deployment of {class}: {e}"));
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
