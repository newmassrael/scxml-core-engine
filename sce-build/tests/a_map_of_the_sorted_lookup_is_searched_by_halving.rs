// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A map or a set whose type names the sorted lookup, `lookup:sorted`
//! (docs/adr/0263): the type the grammar reads, the cost it is charged, which
//! holds a body the hashed lookup's worst case refuses, the lanes that keep one
//! and the ones that refuse it by name, and the Rust both a machine and an
//! algorithm generate for it, which `rustc` compiles against the runtime.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::event_schema_check::ComposedLowering;
use sce_build::generator::Language;

use crate::common;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `ty` as an attribute spells it, `<` and `>` escaped.
fn escaped(ty: &str) -> String {
    ty.replace('<', "&lt;").replace('>', "&gt;")
}

/// `sce-codegen --error-format=json <args> <path>`: whether it passed, and
/// what it printed.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// An algorithm named `name` of the parameters `params`, each a name and a
/// type, that answers `ret`, declares `may-fail` where `may_fail` holds and
/// whose body is `body`.
fn algorithm(name: &str, params: &[(&str, &str)], ret: &str, may_fail: bool, body: &str) -> String {
    let params: String = params
        .iter()
        .map(|(name, ty)| {
            format!(
                "\n    <sce:param name=\"{name}\" type=\"{}\"/>",
                escaped(ty)
            )
        })
        .collect();
    let may_fail = if may_fail { r#" may-fail="true""# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>{params}
    <sce:return type="{}"{may_fail}/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#,
        escaped(ret)
    )
}

/// The directory the documents `files` (a name and a text) are written in, kept
/// while the guard lives, and the path of the first of them.
fn written(files: &[(&str, String)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join(files[0].0);
    (dir, path)
}

/// A body that looks up each of 16384 texts of 36 bytes in a map of 1024 of
/// them, whose worst case is what the type of the map says.
fn lookups(map: &str) -> String {
    algorithm(
        "known_of",
        &[("products", map), ("wanted", "list<string[36]>[16384]")],
        "bool",
        false,
        r#"<sce:var name="found" type="bool" init="false"/>
    <sce:foreach item="alias" in="wanted">
      <sce:if cond="has(products, alias)">
        <sce:assign target="found" expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="found"/>"#,
    )
}

/// docs/adr/0263, D5: the body is past the budget of a call over a map of the
/// hashed lookup, whose lookup is charged every entry (docs/adr/0169), and
/// within it over one of the sorted lookup, charged one key for each halving.
/// Turns red if a sorted lookup is charged as the hashed one is.
#[test]
fn a_sorted_lookup_holds_a_body_the_hashed_one_does_not() {
    let generated = |map: &str| {
        let (_dir, path) = written(&[("known_of.scxml", lookups(map))]);
        let out = tempfile::tempdir().expect("an output directory");
        let out = out.path().to_str().expect("a utf-8 path").to_string();
        run(&["generate", "-l", "rust", "-o", out.as_str()], &path)
    };
    let (ok, printed) = generated("map<string[36], uint32>[1024]");
    assert!(
        !ok && printed.contains("obligation/cost-over-budget"),
        "the hashed lookup's worst case is past the budget:\n{printed}"
    );
    let (ok, printed) = generated("map<string[36], uint32, lookup:sorted>[1024]");
    assert!(ok, "the sorted lookup is within it:\n{printed}");
}

/// A statechart of `sce-static` that declares `known` of `ty`.
fn statechart(ty: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="known" sce:type="{}"/>
  </datamodel>
  <state id="s"/>
</scxml>
"#,
        escaped(ty)
    )
}

/// docs/adr/0263, D1: the lookup is written after the order, is one, and is
/// written `lookup:sorted` and in no other way.
#[test]
fn a_type_names_the_sorted_lookup_and_no_other_way_of_saying_it() {
    for ty in [
        "set<uint16, lookup:sorted>[4]",
        "map<uint16, uint16, lookup:sorted>[4]",
        "map<uint16, set<uint16, lookup:sorted>[2]>[4]",
    ] {
        let (_dir, path) = written(&[("probe.scxml", statechart(ty))]);
        let (ok, printed) = run(&["check"], &path);
        assert!(ok, "{ty} is read:\n{printed}");
    }
    for ty in [
        "set<uint16, lookup:hashed>[4]",
        "set<uint16, lookup>[4]",
        "set<uint16, sorted>[4]",
        "set<uint16, lookup:sorted, lookup:sorted>[4]",
        "set<uint16, lookup:sorted, order:Before>[4]",
    ] {
        let probe = algorithm(
            "probe",
            &[("known", ty)],
            "bool",
            false,
            r#"<sce:return expr="has(known, 1)"/>"#,
        );
        let (_dir, path) = written(&[("probe.scxml", probe)]);
        let (ok, printed) = run(&["check"], &path);
        assert!(
            !ok && printed.contains("lookup:sorted"),
            "{ty} is refused, naming the spelling:\n{printed}"
        );
    }
}

/// docs/adr/0263, D6: each lane whose lowering keeps a sorted map generates the
/// statechart, and every other refuses it by name.
#[test]
fn every_lane_keeps_a_sorted_map_or_refuses_it_by_name() {
    let (_dir, path) = written(&[("probe.scxml", statechart("set<uint16, lookup:sorted>[16]"))]);
    for &language in Language::ALL {
        let lowering = ComposedLowering::of(language);
        let lane = language.canonical_name();
        let out = tempfile::tempdir().expect("an output directory");
        let out = out.path().to_str().expect("a utf-8 path").to_string();
        let mut args = vec!["generate", "-l", lane, "-o", out.as_str()];
        if language == Language::Go {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (ok, printed) = run(&args, &path);
        if lowering.map_lookups {
            assert!(ok, "{lane} keeps a sorted map:\n{printed}");
            continue;
        }
        assert!(!ok, "{lane} keeps no sorted map:\n{printed}");
        assert!(
            printed.contains("\"code\":\"generate/unsupported-feature\"")
                && printed.contains("lookup:sorted"),
            "{lane}:\n{printed}"
        );
        let record = if lowering.maps {
            "(docs/adr/0263, D6)"
        } else {
            "(docs/adr/0108, D10)"
        };
        assert!(
            printed.contains(record),
            "{lane} names {record}:\n{printed}"
        );
    }
    let keeping = [
        ComposedLowering::of(Language::Rust),
        ComposedLowering::ECMASCRIPT,
    ];
    assert!(
        keeping.iter().all(|lowering| lowering.map_lookups),
        "Rust and the Interpreter keep a sorted map"
    );
}

/// An algorithm lent a set of the sorted lookup and one of none, that builds a
/// map of each lookup beside the sorted one it is lent: the storage of each is
/// the one its own type names (docs/adr/0263, D4).
fn counted() -> String {
    algorithm(
        "counted",
        &[
            ("known", "set<uint16, lookup:sorted>[8]"),
            ("others", "set<uint16>[8]"),
            ("wanted", "uint16"),
        ],
        "bool",
        true,
        r#"<sce:var name="seen" type="set&lt;uint16, lookup:sorted&gt;[4]"/>
    <sce:var name="plain" type="set&lt;uint16&gt;[4]"/>
    <sce:put target="seen" key="wanted"/>
    <sce:put target="plain" key="wanted"/>
    <sce:return expr="has(known, wanted) || has(others, wanted) || has(seen, wanted) || has(plain, wanted)"/>"#,
    )
}

/// The statechart that lends `counted` its sets, and puts into, reads and
/// removes from a sorted map of its own.
fn lending() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static" name="lending">
  <sce:import kind="algorithm" src="counted.scxml" as="counted"/>
  <datamodel>
    <data id="known" sce:type="set&lt;uint16, lookup:sorted&gt;[8]"/>
    <data id="others" sce:type="set&lt;uint16&gt;[8]"/>
    <data id="ranks" sce:type="map&lt;uint16, uint32, lookup:sorted&gt;[8]"/>
    <data id="last" sce:type="uint32" expr="0"/>
    <data id="found" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="s">
    <transition event="go">
      <sce:put target="known" key="3"/>
      <sce:put target="others" key="4"/>
      <sce:put target="ranks" key="3" expr="30"/>
      <assign location="found" expr="counted(known, others, 3)"/>
      <assign location="last" expr="ranks[3]"/>
      <sce:remove target="ranks" key="3"/>
    </transition>
  </state>
</scxml>
"#
    .to_string()
}

/// docs/adr/0263, D4: the machine holds its sorted map and set in the
/// runtime's sorted storage and the algorithm it lends them to searches that
/// storage, and what both generate compiles. Turns red if either names a
/// storage its value is not held in.
#[test]
fn the_generated_rust_keeps_and_searches_the_sorted_storage() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile a generated machine of sorted maps",
    ) else {
        return;
    };
    let (_dir, path) = written(&[("lending.scxml", lending()), ("counted.scxml", counted())]);
    let out = tempfile::tempdir().expect("an output directory");
    let out_dir = out.path().to_str().expect("a utf-8 path").to_string();
    let (ok, printed) = run(
        &[
            "generate",
            "-l",
            "rust",
            "-o",
            out_dir.as_str(),
            "--with-imports",
        ],
        &path,
    );
    assert!(ok, "rust generates the machine:\n{printed}");
    let mut files: Vec<PathBuf> = std::fs::read_dir(out.path())
        .expect("the output directory is read")
        .map(|entry| entry.expect("an entry").path())
        .filter(|file| file.extension().is_some_and(|written| written == "rs"))
        .collect();
    files.sort();
    let text: String = files
        .iter()
        .map(|file| std::fs::read_to_string(file).expect("read a unit"))
        .collect();
    for part in [
        "::sce_rust_runtime::portable::Sorted<SceStorage>",
        "SearchedByKey",
        "MapStorage>::ByKey",
        "MapStorage>::Plain",
    ] {
        assert!(text.contains(part), "no `{part}` in\n{text}");
    }
    let modules: String = files
        .iter()
        .map(|file| {
            let stem = file
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a unit has a name");
            format!("#[path = \"{}\"]\npub mod {stem};\n", file.display())
        })
        .collect();
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let root = scratch.path().join("lib.rs");
    std::fs::write(&root, modules).expect("write the crate root");
    let built = Command::new(&rustc)
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "rlib",
            "--crate-name",
            "lending",
        ])
        .args(common::rust_runtime::statechart_rustc_flags(scratch.path()))
        .arg("--out-dir")
        .arg(scratch.path())
        .arg(&root)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the generated units do not compile:\n{}\n{text}",
        String::from_utf8_lossy(&built.stderr)
    );
}

/// docs/adr/0263, D6: an algorithm that holds a sorted map is refused by name
/// by a lane that keeps none in an algorithm, and an event schema's field,
/// which the lane's hash index searches, holds none.
#[test]
fn an_algorithm_and_a_schema_refuse_what_they_do_not_keep() {
    let (_dir, path) = written(&[("counted.scxml", counted())]);
    let out = tempfile::tempdir().expect("an output directory");
    let out = out.path().to_str().expect("a utf-8 path").to_string();
    let (ok, printed) = run(&["generate", "-l", "c11", "-o", out.as_str()], &path);
    assert!(
        !ok && printed.contains("generate/unsupported-feature")
            && printed.contains("does not keep one in an algorithm yet (docs/adr/0263, D6)"),
        "c11 keeps no sorted map in an algorithm:\n{printed}"
    );

    let schema = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="hat" sce:event-name="hat.sent">
  <datamodel>
    <data id="subs" sce:type="set&lt;uint16, lookup:sorted&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;
    let (_dir, path) = written(&[("hat.scxml", schema.to_string())]);
    let (ok, printed) = run(&["check"], &path);
    assert!(
        !ok && printed.contains("by the lane's hash index") && printed.contains("lookup:sorted"),
        "a schema's field holds no sorted set:\n{printed}"
    );
}
