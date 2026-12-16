// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Every file the generator writes for a C++ statechart and the units it imports
// holds the rule set of docs/adr/0236 (D1) where the printer writes it (D5): the
// rules a reader can see in the text of a file are held here, on the files of a
// corpus of machines that import every kind of unit, so a lane that does not run
// the rule-set gate still holds them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// A `may-fail` algorithm over a `uint8`, whose `if` has an `else` that holds
/// another `if`: the conditions are computed before the branches they decide,
/// and its arithmetic and masks are on a type narrower than `int`.
const BRANCHING_ALGORITHM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_branches" version="1.0">
  <sce:signature>
    <sce:param name="m" type="uint8"/>
    <sce:return type="uint8" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="r" type="uint8" init="0"/>
    <sce:if cond="m &gt; 3">
      <sce:assign target="r" expr="m - 1"/>
      <sce:else>
        <sce:if cond="(m &amp; 1) === 1">
          <sce:assign target="r" expr="m &amp; 0x0F"/>
        </sce:if>
      </sce:else>
    </sce:if>
    <sce:return expr="r"/>
  </sce:body>
</scxml>
"#;

/// [`BRANCHING_ALGORITHM`] generated in C++: the text of its one file.
fn branching_algorithm() -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("probe_branches.scxml");
    std::fs::write(&path, BRANCHING_ALGORITHM).expect("write the document");
    let out = sce_build::compile_forge_file(
        &path,
        sce_build::generator::Language::Cpp,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the algorithm generates in C++: {e}"));
    out.files[0].1.clone()
}

/// The `sce-static` fixtures the corpus is generated from, each with its
/// imports: records, enums, a union, algorithms over numbers, texts and byte
/// strings, the stateless kinds a machine calls, and a machine that saves.
const CORPUS: [&str; 7] = [
    "static_record",
    "static_enum",
    "static_union",
    "static_deployed_frames",
    "static_state_algorithm",
    "static_forge_calls",
    "static_history",
];

/// Scratch directory of one test, emptied first, so a previous run's files are
/// never read as this one's.
fn scratch(scope: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_generated_cpp_file_holds_the_rule_set")
        .join(scope);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    dir
}

/// `sce-codegen generate -l cpp --with-imports` of the fixture `stem` into
/// `dir/stem`, each machine into a directory of its own as a build that
/// generates its machines apart writes them.
fn generate(dir: &Path, stem: &str) -> PathBuf {
    let out = dir.join(stem);
    let document = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel")
        .join(format!("{stem}.scxml"));
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "--with-imports", "-o"])
        .arg(&out)
        .arg(&document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp {stem} failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    out
}

/// Every C++ file under `dir`, by its path.
fn cpp_files(dir: &Path) -> Vec<PathBuf> {
    let mut pending = vec![dir.to_path_buf()];
    let mut found = Vec::new();
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .unwrap_or_else(|e| panic!("read {}: {e}", current.display()));
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "h") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The corpus generated into `dir`: each file's path and text.
fn corpus(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for stem in CORPUS {
        let out = generate(dir, stem);
        for path in cpp_files(&out) {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            files.push((path, text));
        }
    }
    assert!(
        files.len() > CORPUS.len() * 2,
        "the corpus is the machines and their imports, {} files in all",
        files.len()
    );
    files
}

/// Whether `line`, trimmed, is a comment or nothing.
fn is_comment_or_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with("//") || line.starts_with("/*") || line.starts_with('*')
}

/// The guard `text` is held by: the macro of its first directive, which is an
/// `#ifndef` the next line defines, and whose `#endif` is the file's last line.
/// `None` when the file is not one guard.
fn guard_of(text: &str) -> Option<String> {
    let mut code = text.lines().skip_while(|line| is_comment_or_blank(line));
    let guard = code
        .next()?
        .trim()
        .strip_prefix("#ifndef ")?
        .trim()
        .to_string();
    if code.next()?.trim() != format!("#define {guard}") {
        return None;
    }
    let last = text.lines().rev().find(|line| !line.trim().is_empty())?;
    last.trim().starts_with("#endif").then_some(guard)
}

#[test]
fn every_header_is_one_include_guard_and_holds_no_pragma() {
    let dir = scratch("guard");
    // The guard of each header by its file name, across the machines' directories:
    // a unit two machines import is written into each, and is one guard in both.
    let mut guards: BTreeMap<String, String> = BTreeMap::new();
    for (path, text) in corpus(&dir) {
        let shown = path.display();
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("#pragma")),
            "{shown} holds a #pragma"
        );
        let guard = guard_of(&text).unwrap_or_else(|| {
            panic!("{shown} is not one include guard from its first directive to its last line")
        });
        let name = path
            .file_name()
            .expect("a file has a name")
            .to_string_lossy()
            .into_owned();
        if let Some(seen) = guards.get(&name) {
            assert_eq!(
                seen, &guard,
                "{shown}: {name} is guarded by another macro in another machine's directory"
            );
        } else {
            guards.insert(name, guard);
        }
    }
    // The machine's header and its saved unit are guarded by the namespace they
    // declare in.
    assert_eq!(
        guards.get("static_record_sm.h").map(String::as_str),
        Some("SCE_GENERATED_STATIC_RECORD_SM_H")
    );
    assert_eq!(
        guards.get("static_record_sm_saved.h").map(String::as_str),
        Some("SCE_GENERATED_STATIC_RECORD_SM_SAVED_H")
    );
}

/// docs/adr/0236, D1, "include-after-code": no `#include` stands after a line of
/// code, and no file is included into a class body: a machine is its header and
/// its saved unit, and the policy's methods are written in its class body.
///
/// Turns red where `state_machine.jinja2` includes the policy's methods from a
/// file of their own again, or `render_cpp` writes that file.
#[test]
fn no_include_stands_after_code_and_a_machine_is_its_header_and_its_saved_unit() {
    let dir = scratch("include");
    for (path, text) in corpus(&dir) {
        let mut lines = text.lines().map(str::trim);
        let code = lines
            .by_ref()
            .find(|line| !is_comment_or_blank(line) && !line.starts_with('#'));
        assert!(code.is_some(), "{} declares nothing", path.display());
        let late: Vec<&str> = lines.filter(|line| line.starts_with("#include")).collect();
        assert!(
            late.is_empty(),
            "{} includes after its first line of code: {late:?}",
            path.display()
        );
    }
    for stem in CORPUS {
        let mut names: Vec<String> = std::fs::read_dir(dir.join(stem))
            .unwrap_or_else(|e| panic!("read the files of {stem}: {e}"))
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(&format!("{stem}_sm")))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [format!("{stem}_sm.h"), format!("{stem}_sm_saved.h")],
            "the files of the machine {stem}"
        );
    }
}

/// docs/adr/0236, D1, "if-chain-without-else": the condition of an `if` in an
/// algorithm that can fail is computed in a block of its own and its failure
/// returned there, so the branch it decides is a plain `if`, and no chain of
/// `if` and `else if` without an `else` is written to hold the two.
///
/// Turns red where `braced_if_header` writes the C++ condition in the `if`'s
/// initializer again, before an `else if` on its value.
#[test]
fn an_algorithm_condition_is_computed_in_a_block_of_its_own() {
    let text = branching_algorithm();
    assert!(
        !text.contains("else if"),
        "an if-chain with no else:\n{text}"
    );
    // Each condition's name, as its declaration writes it.
    let names: Vec<&str> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("const bool "))
        .filter_map(|rest| rest.split(' ').next())
        .filter(|name| name.starts_with("sce_cond"))
        .collect();
    assert_eq!(names.len(), 2, "one condition for each if:\n{text}");
    for name in names {
        assert!(
            text.contains(&format!("if ({name}) {{")),
            "the branch on {name} is a plain if:\n{text}"
        );
    }
}

/// docs/adr/0236, D1 ("signedness or category change", "implicit narrowing",
/// "signed bitwise operand", "missing parentheses"): an operation on a `uint8`
/// is written in `std::uint32_t`, its operand cast to it, a literal there
/// written with `U`, and every binary operand of a bitwise operator grouped.
///
/// Turns red where `cpp_operation_type` leaves the `uint8` to the promotion
/// to `int` C++ makes implicitly.
#[test]
fn an_algorithms_narrow_operation_is_written_in_the_type_it_is_done_in() {
    let text = branching_algorithm();
    for needle in [
        "static_cast<std::uint32_t>(m) & 0x0FU",
        "(static_cast<std::uint32_t>(m) & 1U) == 1U",
    ] {
        assert!(text.contains(needle), "missing `{needle}`:\n{text}");
    }
}

/// docs/adr/0236, D1, "c-array": a text a C++ file holds as its characters (a
/// payload's JSON Schema, an answer schema's two grammars) is a `std::array`, and
/// so is the machine's table of answer schemas, which a host reads through
/// `std::begin` and `std::end` as it read the C array.
///
/// Turns red where `event_schema.h.jinja2` or `state_machine.jinja2` declares
/// the text as `char NAME[]` again.
#[test]
fn a_text_and_a_table_are_held_in_a_std_array() {
    let dir = scratch("array");
    let out = generate(&dir, "static_host_model");
    let files: Vec<(PathBuf, String)> = cpp_files(&out)
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (path, text)
        })
        .collect();
    for (path, text) in &files {
        for line in text.lines() {
            assert!(
                !(line.contains("constexpr char ") && line.contains("[]")),
                "{}: a text held in a C array: {line}",
                path.display()
            );
        }
    }
    let machine = &files
        .iter()
        .find(|(path, _)| path.ends_with("static_host_model_sm.h"))
        .expect("the machine's header is generated")
        .1;
    // Read with no whitespace, as the formatter the generator runs lays it out.
    let packed = |text: &str| -> String { text.split_whitespace().collect() };
    let machine_packed = packed(machine);
    for needle in [
        "inlineconstexprstd::array<::SCE::AnswerSchema,1>ANSWER_SCHEMAS{{",
        "ANSWER_SCHEMA_JSON_0.data(),ANSWER_SCHEMA_GBNF_0.data()}",
        "#include<array>",
    ] {
        assert!(
            machine_packed.contains(needle),
            "missing `{needle}`:\n{machine}"
        );
    }
    assert!(
        files
            .iter()
            .any(|(_, text)| packed(text).contains(">JSON_SCHEMA{{")),
        "an imported event schema holds its JSON Schema in a std::array"
    );
}

/// The files `generate` writes for `stem` into `dir`, each with its text.
fn generated_files(dir: &Path, stem: &str) -> Vec<(PathBuf, String)> {
    cpp_files(&generate(dir, stem))
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (path, text)
        })
        .collect()
}

/// `text` with no whitespace, as the formatter the generator runs may lay it out.
fn packed(text: &str) -> String {
    text.split_whitespace().collect()
}

/// The text of the file of `files` whose name is `name`.
fn named<'a>(files: &'a [(PathBuf, String)], name: &str) -> &'a str {
    &files
        .iter()
        .find(|(path, _)| path.file_name().is_some_and(|file| file == name))
        .unwrap_or_else(|| panic!("{name} is generated"))
        .1
}

/// docs/adr/0236, D1, on a machine's own files: its saved unit builds the shape
/// in place in a value it returns, with no static local and no lambda, judges a
/// saved state with no cast to `void` and restores each variable with no object
/// left moved from; its policy's document order is a fixed-width number and its
/// `bindSessionId` is no `const` member that writes a `mutable` one.
///
/// Turns red where `state_machine_saved.jinja2` holds the shape in a
/// `static const` built by a lambda again.
#[test]
fn a_machines_own_files_hold_the_rule_set() {
    let dir = scratch("machine");
    let files = generated_files(&dir, "static_history");
    let saved = packed(named(&files, "static_history_sm_saved.h"));
    for absent in [
        "staticconst::SCE::Saved::SavedShape",
        "=[]{",
        "static_cast<void>(::SCE::Saved::",
        "=std::move(read",
        "std::move(children)",
        "std::move(holder)",
        "std::move(record)",
        "std::move(members)",
    ] {
        assert!(!saved.contains(absent), "the saved unit holds `{absent}`");
    }
    for present in [
        "inline::SCE::Saved::SavedShapesavedShape(){",
        "[[maybe_unused]]constautojudgedHistory=",
        "this->policy_.setHistoryValue(recorded,states);",
    ] {
        assert!(saved.contains(present), "the saved unit lacks `{present}`");
    }
    let machine = packed(named(&files, "static_history_sm.h"));
    assert!(
        machine.contains("staticconstexprstd::int32_tgetDocumentOrder("),
        "the document order is a fixed-width number"
    );
    assert!(
        machine.contains("voidbindSessionId(std::stringid){")
            && !machine.contains("bindSessionId(std::stringid)const"),
        "bindSessionId writes the policy and is no const member"
    );
}

/// docs/adr/0236, D1, "name-hiding" and "base-not-initialized": the slots a parent
/// hands a child's variables are a struct of the namespace, so a slot named as the
/// variable it seeds hides no member of the policy, and every constructor of a
/// machine names the engine it is built on in its initializer list.
///
/// Turns red where `state_machine.jinja2` declares `InvokeParams` inside the
/// policy again.
#[test]
fn a_childs_slots_hide_no_member_and_a_constructor_names_its_base() {
    let dir = scratch("seeded");
    let files = generated_files(&dir, "static_invoke_optional");
    let machines: Vec<String> = files
        .iter()
        .filter(|(path, _)| path.to_string_lossy().ends_with("_sm.h"))
        .map(|(_, text)| packed(text))
        .collect();
    assert!(
        machines
            .iter()
            .any(|text| text.contains("InvokeParams{") && text.contains("usingInvokeParams=")),
        "a seeded child declares its slots at namespace scope and names them in its policy"
    );
    for text in &machines {
        assert!(
            !text.contains("structInvokeParams{"),
            "a policy declares a struct of slots inside itself"
        );
    }
    assert!(
        machines
            .iter()
            .any(|text| text.contains(":::SCE::Static::StaticExecutionEngine<")),
        "a machine with a constructor of its own names its base in it"
    );
}
