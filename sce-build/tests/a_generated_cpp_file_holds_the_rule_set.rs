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

/// docs/adr/0236, D1, on GCC 8.3 and GCC 9, which ignore `[[maybe_unused]]` with a
/// warning on the first parameter of a function defined out of its class template
/// with its return type behind it: a hook of a machine's saved unit names a
/// parameter where the document gives it something to read it by, and leaves it
/// unnamed where it does not. A machine with histories and no child and one with
/// a child and no history hold both forms of each hook between them.
///
/// Turns red where `saved_policy.jinja2` marks such a parameter again, or names
/// one its function does not read.
#[test]
fn a_saved_units_hook_names_a_parameter_only_where_it_reads_it() {
    let dir = scratch("saved_hooks");
    for (stem, hooks) in [
        (
            "static_history",
            [
                "invokeOwner(conststd::string&/*invokeId*/)->",
                "hostInvokeOwner(conststd::string&/*processorType*/,conststd::string&/*invokeId*/)->",
                "historyFromId(conststd::string&id)->",
                "historyIsDeep(Historyhistory)->",
                "savedChildren(std::int64_t/*wallNowMs*/)const->",
            ],
        ),
        (
            "static_invoke",
            [
                "invokeOwner(conststd::string&invokeId)->",
                "hostInvokeOwner(conststd::string&/*processorType*/,conststd::string&/*invokeId*/)->",
                "historyFromId(conststd::string&/*id*/)->",
                "historyIsDeep(History/*history*/)->",
                "savedChildren(std::int64_twallNowMs)const->",
            ],
        ),
    ] {
        let files = generated_files(&dir, stem);
        let saved = packed(named(&files, &format!("{stem}_sm_saved.h")));
        for hook in hooks {
            assert!(
                saved.contains(&format!("::{hook}")),
                "{stem}: the saved unit lacks `{hook}`"
            );
        }
        for signature in saved.split("inlineauto").skip(1) {
            let signature = signature.split_once('{').map_or(signature, |(head, _)| head);
            assert!(
                !signature.contains("[[maybe_unused]]"),
                "{stem}: `{signature}`"
            );
        }
    }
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

/// An algorithm over a `uint8` and a byte string, `may-fail`, whose rows hold
/// one that passes, one whose stated value is not the one computed, and one
/// whose call fails (the subtraction leaves the type).
const VECTORED_ALGORITHM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_vectors" version="1.0">
  <sce:signature>
    <sce:param name="m" type="uint8"/>
    <sce:param name="data" type="bytes[8]"/>
    <sce:return type="uint8" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="r" type="uint8" init="m - 1"/>
    <sce:foreach item="b" in="data">
      <sce:assign target="r" expr="r ^ b"/>
    </sce:foreach>
    <sce:return expr="r"/>
  </sce:body>
  <sce:test-vector value="0x04">
    <sce:given param="m" value="0x05"/>
    <sce:given param="data" value="0000"/>
  </sce:test-vector>
  <sce:test-vector value="0x09">
    <sce:given param="m" value="0x03"/>
    <sce:given param="data" value="01"/>
  </sce:test-vector>
  <sce:test-vector value="0x00">
    <sce:given param="m" value="0x00"/>
    <sce:given param="data" value="00"/>
  </sce:test-vector>
</scxml>
"#;

/// docs/adr/0236, D5 for the generated test headers: a C++ test-vector sidecar
/// declares nothing in the global namespace, holds no static local and no C
/// array, casts by name, compares a narrow value in the type the comparison is
/// done in, and writes no text: each failed row is handed to its caller's report.
/// Where g++ is on the path, the sidecar compiles with the conversions and the
/// old-style casts as errors, and its rows reach the report a host hands it.
///
/// Turns red where `forge/cpp/algorithm_test.h.jinja2` calls `std::fprintf`
/// again, or `vector_argument` declares a row's bytes as a static C array.
#[test]
fn a_test_vector_sidecar_holds_the_rule_set_and_reports_through_its_caller() {
    let dir = scratch("sidecar");
    let document = dir.join("probe_vectors.scxml");
    std::fs::write(&document, VECTORED_ALGORITHM).expect("write the document");
    let out = sce_build::compile_forge_file(
        &document,
        sce_build::generator::Language::Cpp,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the algorithm generates in C++: {e}"));
    for (name, text) in &out.files {
        std::fs::write(dir.join(name), text).expect("write a generated file");
    }
    let sidecar = &out
        .files
        .iter()
        .find(|(name, _)| name == "probe_vectors_test.h")
        .expect("the sidecar is generated")
        .1;
    for needle in [
        "namespace SCE::Generated::TestVectors {",
        "template <typename Report> std::uint32_t probe_vectors(Report &report) {",
        "constexpr std::array<std::uint8_t, 2U> arg1{{0x00U, 0x00U}};",
        "static_cast<std::uint32_t>(actual) != static_cast<std::uint32_t>(expected)",
        "report.differs(",
        "report.failed(",
    ] {
        assert!(sidecar.contains(needle), "missing `{needle}`:\n{sidecar}");
    }
    for refused in [
        "fprintf",
        "static ",
        "(uint8_t)",
        "int failures",
        "unsigned long long",
    ] {
        assert!(
            !sidecar.contains(refused),
            "the sidecar holds `{refused}`:\n{sidecar}"
        );
    }

    let Some(gpp) = sce_build::toolchain::locate("g++") else {
        sce_build::toolchain::skipped(
            "a_test_vector_sidecar_holds_the_rule_set_and_reports_through_its_caller: g++ not on PATH",
        );
        return;
    };
    let host = dir.join("host.cpp");
    std::fs::write(
        &host,
        r#"#include "probe_vectors_test.h"

namespace {

struct Report {
    std::uint32_t differed = 0U;
    std::uint32_t failedRows = 0U;
    std::uint32_t differedAt = 0U;

    template <typename T> void differs(std::uint32_t line, const T &, const T &) {
        ++differed;
        differedAt = line;
    }

    template <typename E> void failed(std::uint32_t, E) { ++failedRows; }
};

}  // namespace

int main() {
    Report report;
    const std::uint32_t failures = ::SCE::Generated::TestVectors::probe_vectors(report);
    const bool held = (failures == 2U) && (report.differed == 1U) && (report.failedRows == 1U) &&
                      (report.differedAt != 0U);
    return held ? 0 : 1;
}
"#,
    )
    .expect("write the host");
    let program = dir.join("host");
    let mut compile = Command::new(&gpp);
    compile.args([
        "-std=c++17",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wconversion",
        "-Wsign-conversion",
        "-Wold-style-cast",
        "-Wshadow",
    ]);
    compile
        .arg("-I")
        .arg(repo_root().join("backends/cpp/forge-runtime/include"))
        .arg("-I")
        .arg(&dir)
        .arg(&host)
        .arg("-o")
        .arg(&program);
    let compiled = compile.output().expect("run g++");
    assert!(
        compiled.status.success(),
        "g++ refused the sidecar:\n{sidecar}\nstderr: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&program).output().expect("run the host");
    assert!(
        ran.status.success(),
        "the rows did not reach the report as they fail: one differs, one fails, one holds"
    );
}

/// A machine with a text variable, a compound state, a final one and a
/// transition, so the generator writes its rows, its debug log and its policy's
/// run store.
const QUIET_MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="work" datamodel="sce-static" name="probe_quiet">
  <datamodel>
    <data id="label" sce:type="string[8]" expr="''" sce:direction="out"/>
  </datamodel>
  <state id="work" initial="idle">
    <state id="idle">
      <transition event="go" target="done"/>
    </state>
  </state>
  <final id="done"/>
</scxml>
"#;

/// [`QUIET_MACHINE`] generated in C++ into `dir`.
fn quiet_machine(dir: &Path) -> Vec<(PathBuf, String)> {
    let document = dir.join("probe_quiet.scxml");
    std::fs::write(&document, QUIET_MACHINE).expect("write the document");
    let out = dir.join("out");
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "--with-imports", "-o"])
        .arg(&out)
        .arg(&document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp probe_quiet failed\nstderr: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    cpp_files(&out)
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (path, text)
        })
        .collect()
}

/// Whether `line` defines a macro that takes arguments.
fn defines_a_function_like_macro(line: &str) -> bool {
    let Some(rest) = line.trim_start().strip_prefix("#define ") else {
        return false;
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    !name.is_empty() && rest[name.len()..].starts_with('(')
}

/// docs/adr/0256, on the machines of the corpus and on [`QUIET_MACHINE`]: no
/// function-like macro is defined, each debug log stands under the switch, the
/// run store is handed out by lvalue-qualified members with the rvalue one
/// deleted, and no row widens a
/// narrowed absent id.
///
/// Turns red where `state_machine.jinja2` defines `AOT_DEBUG` again, or where
/// the generator writes `SCE_ENGINE_ABSENT` into a row.
#[test]
fn a_machine_defines_no_function_like_macro_and_widens_no_narrowed_id() {
    let dir = scratch("quiet");
    let mut files = corpus(&dir);
    let quiet = quiet_machine(&dir);
    let machine = packed(named(&quiet, "probe_quiet_sm.h"));
    for needle in [
        "EngineRun&engineRun()&noexcept",
        "constEngineRun&engineRun()const&noexcept",
        "constEngineRun&engineRun()const&&=delete;",
        "static_cast<std::uint32_t>(parent)==SCE_ENGINE_ABSENT_VALUE",
        "SCE_STATE_ROW(SCE_ENGINE_ABSENT_VALUE,",
        "#defineSCE_GENERATED_DEBUG_LOG1",
    ] {
        assert!(machine.contains(needle), "missing `{needle}`");
    }
    files.extend(quiet);
    assert!(
        files
            .iter()
            .any(|(_, text)| text.contains("#if SCE_GENERATED_DEBUG_LOG")),
        "no machine of the corpus writes a debug log, so the switch is judged on nothing"
    );
    for (path, text) in &files {
        let mut previous = "";
        for line in text.lines() {
            let shown = path.display();
            assert!(
                !defines_a_function_like_macro(line),
                "{shown} defines a function-like macro: {line}"
            );
            assert!(
                !line.contains("AOT_DEBUG"),
                "{shown} names AOT_DEBUG: {line}"
            );
            assert!(
                !(line.contains("SCE_STATE_ROW(") || line.contains("SCE_TRANSITION_ROW("))
                    || !line
                        .replace("SCE_ENGINE_ABSENT_VALUE", "")
                        .contains("SCE_ENGINE_ABSENT"),
                "{shown} hands a row a narrowed absent id: {line}"
            );
            if line.trim_start().starts_with("SCE_LOG_DEBUG(") {
                assert_eq!(
                    previous, "#if SCE_GENERATED_DEBUG_LOG",
                    "{shown}: a debug log stands under no switch: {line}"
                );
            }
            if !line.trim().is_empty() {
                previous = line.trim();
            }
        }
    }
}

/// The machines of [`QUIET_MACHINE`] and [`HELD_TEXTS`] and one of the corpus
/// that writes debug logs compile against the headers a source tree holds, with the debug log compiled
/// and without it (docs/adr/0256).
///
/// Turns red where a debug site's `#if` leaves a statement half written.
#[test]
fn a_machine_compiles_from_the_source_tree_with_and_without_its_debug_log() {
    let Some(gpp) = sce_build::toolchain::locate("g++") else {
        sce_build::toolchain::skipped(
            "a_machine_compiles_from_the_source_tree_with_and_without_its_debug_log: g++ not on PATH",
        );
        return;
    };
    let dir = scratch("compiles");
    quiet_machine(&dir);
    let corpus_machine = generate(&dir, "static_forge_calls");
    assert!(
        named(
            &generated_files(&dir, "static_forge_calls"),
            "static_forge_calls_sm.h"
        )
        .contains("#if SCE_GENERATED_DEBUG_LOG"),
        "the corpus machine writes a debug log"
    );
    let held = held_texts_machine(&dir);
    let unit = dir.join("unit.cpp");
    for (header, generated) in [
        ("probe_quiet_sm.h", dir.join("out")),
        ("probe_held_sm.h", held),
        ("static_forge_calls_sm.h", corpus_machine),
    ] {
        std::fs::write(&unit, format!("#include \"{header}\"\n")).expect("write the unit");
        for debug in [&[][..], &["-DNDEBUG"][..]] {
            let mut compile = Command::new(&gpp);
            compile
                .args(["-std=c++17", "-fsyntax-only", "-Wall", "-Wextra"])
                .args(debug);
            for include in [
                "sce/include",
                "backends/cpp/forge-runtime/include",
                "backends/c/runtime/include",
                "backends/c/forge-runtime/include",
            ] {
                compile.arg("-I").arg(repo_root().join(include));
            }
            compile.arg("-I").arg(&generated).arg(&unit);
            let compiled = compile.output().expect("run g++");
            assert!(
                compiled.status.success(),
                "g++ {debug:?} refused {header}:\n{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
        }
    }
}

/// docs/adr/0256: the event a policy holds is default constructed by a
/// constructor of its own, so no string of it is made from the literal `""`,
/// which a consumer's analyser reported as an allocation of the generated
/// policy's constructor.
///
/// Turns red where a parameter of `EventMetadata`'s constructors defaults to
/// `""` again.
#[test]
fn the_event_a_policy_holds_is_built_from_no_literal() {
    let header = std::fs::read_to_string(repo_root().join("sce/include/core/EventMetadata.h"))
        .expect("read the event metadata header");
    assert!(header.contains("EventMetadata() = default;"));
    assert!(
        !header.contains("= \"\""),
        "a parameter of the event's constructors defaults to a literal"
    );
}

/// A machine whose `<foreach>` and `<if>` end on a `<raise>`, whose code ends in
/// a debug log, each followed by what the enclosing block writes next.
const RAISING_BLOCKS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="ecmascript" name="probe_blocks">
  <datamodel>
    <data id="list" expr="[1, 2]"/>
    <data id="item"/>
    <data id="index"/>
    <data id="total" expr="0"/>
  </datamodel>
  <state id="a">
    <onentry>
      <foreach array="list" item="item" index="index">
        <raise event="each"/>
        <assign location="total" expr="total + item"/>
        <raise event="each"/>
      </foreach>
      <if cond="total > 0">
        <raise event="some"/>
        <elseif cond="total &lt; 0"/>
        <raise event="negative"/>
        <else/>
        <raise event="zero"/>
      </if>
      <raise event="last"/>
    </onentry>
    <transition event="last" target="b">
      <raise event="taken"/>
    </transition>
  </state>
  <final id="b"/>
</scxml>
"#;

/// A machine that reads every field of its event and invokes a child that sends
/// to it, so its policy and the child's hold every text a policy holds, and each
/// place that reads one is compiled.
const HELD_TEXTS: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="ecmascript" name="probe_held">
  <datamodel>
    <data id="seen" expr="''"/>
  </datamodel>
  <state id="a">
    <invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c" datamodel="ecmascript">
          <state id="c">
            <onentry>
              <send target="#_parent" event="told"/>
            </onentry>
          </state>
        </scxml>
      </content>
    </invoke>
    <transition event="told" target="b">
      <assign location="seen" expr="_event.name + _event.type + _event.sendid + _event.origin + _event.origintype + _event.invokeid + _event.data"/>
    </transition>
  </state>
  <final id="b"/>
</scxml>
"##;

/// [`HELD_TEXTS`] generated into `dir`: where its files are.
fn held_texts_machine(dir: &Path) -> PathBuf {
    let document = dir.join("probe_held.scxml");
    std::fs::write(&document, HELD_TEXTS).expect("write the document");
    let out = dir.join("held");
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "--with-imports", "-o"])
        .arg(&out)
        .arg(&document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp probe_held failed\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    out
}

/// Whether `line` declares a `std::string` data member of a policy: four
/// columns in, as the policy's own members stand, and named as one.
fn declares_a_string_member(line: &str) -> bool {
    let Some(member) = line.strip_prefix("    ") else {
        return false;
    };
    let member = member.strip_prefix("mutable ").unwrap_or(member);
    let member = member.strip_prefix("::").unwrap_or(member);
    member
        .strip_prefix("std::string ")
        .and_then(|rest| rest.split([';', ' ']).next())
        .is_some_and(|name| name.ends_with('_'))
}

/// docs/adr/0256, on the machines of the corpus, [`QUIET_MACHINE`] and
/// [`HELD_TEXTS`]: a policy declares no `std::string` of its own, so building
/// one constructs none; each text it holds is a `HeldText`.
///
/// Turns red where `state_machine.jinja2` or `scriptengine_helpers.jinja2`
/// declares a member as a `std::string` again.
#[test]
fn a_policy_declares_no_string_of_its_own() {
    assert!(declares_a_string_member(
        "    mutable ::std::string pendingEventData_;"
    ));
    assert!(declares_a_string_member("    std::string invokeId_;"));
    assert!(!declares_a_string_member("        std::string sessionId;"));
    let dir = scratch("strings");
    let mut files = corpus(&dir);
    files.extend(quiet_machine(&dir));
    let held = held_texts_machine(&dir);
    for path in cpp_files(&held) {
        let text = std::fs::read_to_string(&path).expect("read a generated file");
        files.push((path, text));
    }
    for member in ["pendingEventData_", "invokeId_", "childSessionId_"] {
        let declared = format!("::SCE::Core::HeldText {member};");
        assert!(
            files.iter().any(|(_, text)| text.contains(&declared)),
            "no machine declares {member}, so it is judged on nothing"
        );
    }
    for (path, text) in &files {
        for line in text.lines() {
            assert!(
                !declares_a_string_member(line),
                "{} declares a string of its policy: {line}",
                path.display()
            );
        }
    }
}

/// The lines of `text` on which a directive shares its line with code: one
/// behind other text, one with tokens after its `#endif`, and one a backslash
/// joins to a neighbour.
fn directives_that_share_a_line(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut before = "";
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let mut shared = false;
        for directive in ["#endif", "#if SCE_GENERATED_DEBUG_LOG"] {
            if line.contains(directive) && !trimmed.starts_with("//") {
                shared |= !trimmed.starts_with(directive);
                let after = trimmed.split_once(directive).map_or("", |(_, rest)| rest);
                let after = after.trim_start();
                shared |= !(after.is_empty() || after.starts_with("//") || after.starts_with("/*"));
            }
        }
        if trimmed.starts_with("#if") || trimmed.starts_with("#endif") {
            // A line a backslash joins to this one holds nothing else.
            shared |= before
                .trim_end()
                .strip_suffix('\\')
                .is_some_and(|joined| !joined.trim().is_empty());
            shared |= trimmed.ends_with('\\');
        }
        if shared {
            found.push(format!("{}: {line}", number + 1));
        }
        before = line;
    }
    found
}

#[test]
fn a_directive_that_shares_its_line_is_found() {
    for broken in [
        "#endif}",
        "#endif \\",
        "x();#if SCE_GENERATED_DEBUG_LOG",
        "x(); \\\n#endif",
    ] {
        assert!(
            !directives_that_share_a_line(broken).is_empty(),
            "{broken:?}"
        );
    }
    let held = "  \\\n#if SCE_GENERATED_DEBUG_LOG\nx();\n#endif  // GUARD\n";
    assert!(directives_that_share_a_line(held).is_empty());
}

/// Every C++ statechart of the W3C corpus and of the `sce-static` fixtures, and
/// [`RAISING_BLOCKS`]: each preprocessor directive stands on a line of its own.
/// A document the generator refuses writes no file and is not judged.
///
/// Turns red where `action_code` stops ending an `#endif` line, as a
/// `<foreach>` or an `<if>` that ends on a `<raise>` then joins the directive to
/// what follows it.
#[test]
fn no_directive_of_a_generated_machine_shares_its_line() {
    let dir = scratch("directives");
    let blocks = dir.join("probe_blocks.scxml");
    std::fs::write(&blocks, RAISING_BLOCKS).expect("write the document");
    let mut documents = vec![blocks.clone()];
    let root = repo_root();
    for entry in std::fs::read_dir(root.join("sce-build/tests/fixtures/static_datamodel"))
        .expect("read the static fixtures")
        .chain(
            std::fs::read_dir(root.join("resources"))
                .expect("read the W3C corpus")
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .flat_map(|entry| std::fs::read_dir(entry.path()).expect("read a W3C test")),
        )
    {
        let path = entry.expect("a directory entry").path();
        if path
            .extension()
            .is_some_and(|extension| extension == "scxml")
        {
            documents.push(path);
        }
    }
    documents.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let generated = std::sync::atomic::AtomicUsize::new(0);
    let shared = std::sync::Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let number = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(document) = documents.get(number) else {
                    break;
                };
                let out = dir.join(format!("{number}"));
                let output = Command::new(sce_codegen_bin())
                    .env("SCE_WORKSPACE_ROOT", repo_root())
                    .args(["generate", "-l", "cpp", "--with-imports", "-o"])
                    .arg(&out)
                    .arg(document)
                    .output()
                    .expect("spawn sce-codegen");
                if !output.status.success() {
                    assert!(
                        document != &blocks,
                        "generate -l cpp probe_blocks failed\n{}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    continue;
                }
                generated.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                for path in cpp_files(&out) {
                    let text = std::fs::read_to_string(&path).expect("read a generated file");
                    let found = directives_that_share_a_line(&text);
                    if !found.is_empty() {
                        shared
                            .lock()
                            .expect("no worker panicked")
                            .push(format!("{}: {found:?}", document.display()));
                    }
                }
                let _ = std::fs::remove_dir_all(&out);
            });
        }
    });
    let shared = shared.into_inner().expect("no worker panicked");
    assert!(
        shared.is_empty(),
        "{} files hold a directive that shares its line:\n{}",
        shared.len(),
        shared.join("\n")
    );
    let generated = generated.into_inner();
    assert!(
        generated > 200,
        "only {generated} documents generated, so the corpus was not judged"
    );
}
