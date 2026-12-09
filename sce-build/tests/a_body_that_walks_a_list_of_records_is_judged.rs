// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The integer arithmetic contract (SCE_FORGE.md §3.4.1) judges the body of an
//! algorithm that walks a list of records, as it judges any other. The range
//! analysis reads the element of the list a `<sce:foreach>` walks to learn the
//! item's range, and an element of a list of records is never read whole by index:
//! that read of its own is no refusal of the body, which is judged all the
//! same, a list parameter's walk and a list buffer's alike, on every backend.
//! A record is appended and returned by the name that holds it, which is no
//! value either: the body around it is judged.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// A record of one `uint8`.
const ITEM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_item" sce:event-name="probe.item">
  <datamodel>
    <data id="n" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm named `name` over a list of [`ITEM`] records, whose signature
/// returns `returns` and whose body is `body`.
fn over_items(name: &str, returns: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="probe_item.scxml" as="Item"/>
  <sce:signature>
    <sce:param name="items" type="list&lt;record:Item&gt;[64]"/>
    <sce:return type="{returns}"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// A sum of the items' numbers in a `uint8` that nothing bounds, over the list
/// parameter.
fn summed() -> String {
    over_items(
        "summed",
        "uint8",
        r#"<sce:var name="total" type="uint8" init="0"/>
    <sce:foreach item="it" in="items">
      <sce:assign target="total" expr="total + it.n"/>
    </sce:foreach>
    <sce:return expr="total"/>"#,
    )
}

/// The same sum, over a list buffer of the records the body builds and
/// returns.
fn kept() -> String {
    over_items(
        "kept",
        "list&lt;record:Item&gt;[4]",
        r#"<sce:var name="out" type="list&lt;record:Item&gt;[4]"/>
    <sce:foreach item="it" in="items">
      <sce:append target="out" expr="it"/>
    </sce:foreach>
    <sce:var name="total" type="uint8" init="0"/>
    <sce:foreach item="o" in="out">
      <sce:assign target="total" expr="total + o.n"/>
    </sce:foreach>
    <sce:return expr="out"/>"#,
    )
}

/// The same sum, kept in a record the body returns by its name.
fn held() -> String {
    over_items(
        "held",
        "record:Item",
        r#"<sce:var name="total" type="uint8" init="0"/>
    <sce:foreach item="it" in="items">
      <sce:assign target="total" expr="total + it.n"/>
    </sce:foreach>
    <sce:var name="sum" type="record:Item">
      <sce:set name="n" expr="total"/>
    </sce:var>
    <sce:return expr="sum"/>"#,
    )
}

/// A directory that holds [`ITEM`] and `document` as `<name>.scxml`, and the
/// document's path.
fn written(name: &str, document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("probe_item.scxml"), ITEM).expect("write the record");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(&path, document).expect("write the document");
    (dir, path)
}

/// What `language` generates for the document at `path`. Go is handed the module
/// path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// Every backend refuses the unbounded sum of a body that walks a list of
/// records, at the sum, whether it walks a parameter or a buffer it builds.
#[test]
fn an_overflow_in_a_walk_of_a_list_of_records_is_refused() {
    for (name, document, sum) in [
        ("summed", summed(), "`total + it.n`"),
        ("kept", kept(), "`total + o.n`"),
        ("held", held(), "`total + it.n`"),
    ] {
        let (_dir, path) = written(name, &document);
        for &language in Language::ALL {
            let lane = language.canonical_name();
            let err = match generated(&path, language) {
                Ok(_) => panic!("{lane} generated {name}, whose sum can overflow"),
                Err(refusal) => refusal,
            };
            let record = err.error.to_diagnostics().remove(0);
            let why = err.error.to_string();
            assert!(
                matches!(
                    record.code,
                    DiagnosticCode::AlgorithmUndeclaredIntegerFailure
                ),
                "{lane}: {name}: {:?}: {why}",
                record.code
            );
            assert!(
                why.contains(&format!("{sum} can overflow")),
                "{lane}: {name}: {why}"
            );
        }
    }
}
