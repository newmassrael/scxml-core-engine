// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine's save API is a unit a host includes (docs/adr/0236, D3): the
// machine's header declares what saving it and restoring it take, and its saved
// unit, `<stem>_sm_saved.h`, defines it with everything it needs of the
// saved-state runtime, as a C11 machine's `<name>_saved.h` is its own
// (docs/adr/0110, D2). A host that neither saves nor restores the machine never
// compiles the saved-state code; one that does includes the saved unit. And a
// machine that consults no script engine names the engine a caller may hand it by
// its declaration alone (docs/adr/0236, D4).
//
// The form is read from the generated text, so it holds on a host with no C++
// toolchain; where g++ is on the path, the machines are compiled each way, alone
// and through their saved units with every member of the save API called.

use crate::common;

use sce_build::toolchain;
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

/// The `sce-static` fixtures that save, each holding a part of a saved state the
/// others do not: a record and an algorithm's call, an enum, a history, a child
/// session started in line, a value that may be absent, and a record's schema at
/// a later revision.
const SAVING: [&str; 6] = [
    "static_record",
    "static_enum",
    "static_history",
    "static_invoke",
    "static_optional_record",
    "static_schema_revision",
];

/// Scratch directory of one test, emptied first, so a previous run's files are
/// never read as this one's.
fn scratch(scope: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_cpp_machine_saves_through_its_saved_unit")
        .join(scope);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    dir
}

/// `sce-codegen generate -l cpp --with-imports` of the fixture `stem` into
/// `dir/stem`: the machine, every child it starts and every document it imports.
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

/// Every directory under `dir`, `dir` included: where a run with its imports
/// may have placed a unit a header includes.
fn directories_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![dir.to_path_buf()];
    let mut index = 0;
    while index < found.len() {
        let current = found[index].clone();
        index += 1;
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.push(path);
            }
        }
    }
    found
}

/// The file `name` the run for `stem` wrote, read.
fn read(out: &Path, name: &str) -> String {
    std::fs::read_to_string(out.join(name))
        .unwrap_or_else(|e| panic!("read {}: {e}", out.join(name).display()))
}

/// The lines of `text` that are an `#include`, trimmed.
fn includes(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("#include"))
        .collect()
}

/// The lines of `text` that are an `#include` a build with the trace port off
/// compiles, trimmed: those outside each `#if (<NAME>_TRACE_PORT) != 0` block.
fn untraced_includes(text: &str) -> Vec<&str> {
    // Each open conditional, whether it is the trace port's.
    let mut open: Vec<bool> = Vec::new();
    let mut found = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with("#if") {
            open.push(line.contains("_TRACE_PORT) != 0"));
        } else if line.starts_with("#endif") {
            open.pop();
        } else if line.starts_with("#include") && !open.contains(&true) {
            found.push(line);
        }
    }
    found
}

#[test]
fn a_saving_machines_header_declares_the_save_api_and_its_saved_unit_defines_it() {
    let dir = scratch("form");
    for stem in SAVING {
        let out = generate(&dir, stem);
        let header = read(&out, &format!("{stem}_sm.h"));
        let saved = read(&out, &format!("{stem}_sm_saved.h"));
        // The control: the machine saves, so its header declares the API.
        assert!(
            header.contains("saveAt(std::int64_t wallNowMs);"),
            "{stem}: the machine's header declares no `saveAt`"
        );
        for runtime in ["\"saved/SavedEngine.h\"", "\"saved/SavedValues.h\""] {
            // With the trace port set, the machine writes its variables in their
            // saved form itself (docs/adr/0156, D17); with it off, only a save does.
            assert!(
                !untraced_includes(&header)
                    .iter()
                    .any(|line| line.contains(runtime)),
                "{stem}: the machine's header includes {runtime}, which only its saved unit needs"
            );
            assert!(
                includes(&saved).iter().any(|line| line.contains(runtime)),
                "{stem}: the saved unit does not include {runtime}"
            );
        }
        assert!(
            includes(&saved)
                .iter()
                .any(|line| *line == format!("#include \"{stem}_sm.h\"")),
            "{stem}: the saved unit does not include the machine it saves"
        );
        // Each member is defined once, out of the class, in the saved unit.
        for member in [
            "::saveAt(",
            "::judge(",
            "::restoreAt(",
            "::savedVariables()",
        ] {
            assert!(
                saved.contains(member),
                "{stem}: the saved unit does not define `{member}`"
            );
            assert!(
                !header.contains(member),
                "{stem}: the machine's header defines `{member}` out of its class"
            );
        }
        assert!(
            !header.contains("savedShape()"),
            "{stem}: the machine's header holds the shape a saved state is bound to"
        );
        assert!(
            saved.contains("savedShape()"),
            "{stem}: the saved unit holds no shape a saved state is bound to"
        );
    }
}

#[test]
fn a_machine_that_saves_nothing_writes_a_saved_unit_that_declares_nothing() {
    let dir = scratch("nothing");
    let document = dir.join("plain.scxml");
    std::fs::write(
        &document,
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="plain"
       initial="idle" datamodel="null">
  <state id="idle"><transition event="go" target="done"/></state>
  <final id="done"/>
</scxml>
"#,
    )
    .expect("write the document");
    let out = dir.join("out");
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "-o"])
        .arg(&out)
        .arg(&document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp plain failed\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = read(&out, "plain_sm_saved.h");
    assert_eq!(
        includes(&saved),
        ["#include \"plain_sm.h\""],
        "a machine that saves nothing has a saved unit that includes it and nothing else:\n{saved}"
    );
    assert!(
        !saved.contains("namespace"),
        "a machine that saves nothing has a saved unit that declares nothing:\n{saved}"
    );
    let header = read(&out, "plain_sm.h");
    assert!(
        !header.contains("saveAt("),
        "a machine that saves nothing declares no save API"
    );
}

#[test]
fn a_machine_that_consults_no_script_engine_includes_none() {
    let dir = scratch("engine");
    for stem in SAVING {
        let out = generate(&dir, stem);
        let header = read(&out, &format!("{stem}_sm.h"));
        assert!(
            !includes(&header)
                .iter()
                .any(|line| line.contains("\"scripting/")),
            "{stem}: a `sce-static` machine includes the script engine it never consults"
        );
        assert!(
            header.contains("class IScriptEngine;"),
            "{stem}: the engine a caller may hand the machine is not declared"
        );
    }
}

/// A unit that includes each of `headers`, then `body`.
fn unit(headers: &[String], body: &str) -> String {
    let mut text = String::new();
    for header in headers {
        text.push_str(&format!("#include \"{header}\"\n"));
    }
    text.push_str(body);
    text
}

/// The standard a host may compile a machine at, with nothing more asked of it.
const PLAIN: [&str; 1] = ["-std=c++17"];

/// The standard and the warnings the engine's own build compiles its hosts with,
/// each warning an error: a generated unit a host includes is held to the rule set
/// the host's own code is (docs/adr/0236, D1).
const STRICT: [&str; 4] = ["-std=c++20", "-Wall", "-Wextra", "-Werror"];

/// g++ with `flags` and `defines`, against the engine's headers and every
/// directory in `include`.
fn gpp_command(gpp: &Path, include: &[PathBuf], flags: &[&str], defines: &[&str]) -> Command {
    let mut compile = Command::new(gpp);
    compile.args(flags);
    for define in defines {
        compile.arg(format!("-D{define}"));
    }
    for directory in common::cpp_engine::engine_include_dirs()
        .into_iter()
        .chain(include.iter().cloned())
    {
        compile.arg("-I").arg(directory);
    }
    // A library the engine uses is held to its own rules, not to the host's.
    compile
        .arg("-isystem")
        .arg(common::third_party::third_party_dir("spdlog").join("include"));
    compile
}

/// `source`, written to `dir/name`, accepted by `compile`.
fn accepts(mut compile: Command, dir: &Path, name: &str, source: &str) {
    let path = dir.join(name);
    std::fs::write(&path, source).expect("write the unit");
    let output = compile.arg(&path).output().expect("run g++");
    assert!(
        output.status.success(),
        "g++ refused {name}:\n{source}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `g++ -fsyntax-only` of `source` with `flags`, written to `dir/name`, against
/// the engine's headers and every directory in `include`, with `defines`.
fn compiles(
    gpp: &Path,
    dir: &Path,
    name: &str,
    source: &str,
    include: &[PathBuf],
    flags: &[&str],
    defines: &[&str],
) {
    let mut compile = gpp_command(gpp, include, flags, defines);
    compile.arg("-fsyntax-only");
    accepts(compile, dir, name, source);
}

/// [`compiles`], to an object: what g++ says only past its front end is asked
/// too, among it that each inline function the unit uses is defined in it.
fn compiles_to_object(
    gpp: &Path,
    dir: &Path,
    name: &str,
    source: &str,
    include: &[PathBuf],
    flags: &[&str],
    defines: &[&str],
) {
    let mut compile = gpp_command(gpp, include, flags, defines);
    compile
        .arg("-c")
        .arg("-o")
        .arg(dir.join(format!("{name}.o")));
    accepts(compile, dir, name, source);
}

/// A `main` after a function per machine of `stems` that calls each member of its
/// save API: the saved unit defines all of them, and the policy's hooks they reach.
fn save_api_calls(stems: &[&str]) -> String {
    let mut calls = String::new();
    for (index, stem) in stems.iter().enumerate() {
        calls.push_str(&format!(
            "[[maybe_unused]] inline ::SCE::Saved::SavedState probe{index}(\
             ::SCE::Generated::{stem}::{stem} &machine) {{\n\
             \x20   ::SCE::Saved::SavedState saved = machine.saveAt(0);\n\
             \x20   ::SCE::Generated::{stem}::{stem}::judge(saved);\n\
             \x20   machine.restoreAt(saved, 0);\n\
             \x20   machine.restore(saved);\n\
             \x20   return machine.save();\n\
             }}\n"
        ));
    }
    calls.push_str("int main() { return 0; }\n");
    calls
}

#[test]
fn a_machine_compiles_alone_and_saves_through_its_saved_unit() {
    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_machine_compiles_alone_and_saves_through_its_saved_unit: g++ not on PATH",
        );
        return;
    };
    let dir = scratch("compile");
    let mut include = Vec::new();
    for stem in SAVING {
        include.extend(directories_under(&generate(&dir, stem)));
    }
    let cores: Vec<String> = SAVING.iter().map(|stem| format!("{stem}_sm.h")).collect();
    let units: Vec<String> = SAVING
        .iter()
        .map(|stem| format!("{stem}_sm_saved.h"))
        .collect();
    let calls = save_api_calls(&SAVING);
    // Alone: a host that neither saves nor restores compiles none of it.
    compiles(
        &gpp,
        &dir,
        "alone.cpp",
        &unit(&cores, "int main() { return 0; }\n"),
        &include,
        &PLAIN,
        &[],
    );
    // Through the saved units, with the trace port off and on: the variables a run
    // trace says are written by the saved unit too (docs/adr/0156, D17).
    compiles(
        &gpp,
        &dir,
        "saved.cpp",
        &unit(&units, &calls),
        &include,
        &PLAIN,
        &[],
    );
    compiles(
        &gpp,
        &dir,
        "traced.cpp",
        &unit(&units, &calls),
        &include,
        &PLAIN,
        &["SCE_TRACE_PORT=1"],
    );
}

/// A machine that holds records of a schema at every depth a state can hold one:
/// one a variable holds itself, with no step to it, and ones held below a value,
/// with the steps to each.
const HELD_AT_EVERY_DEPTH: &str = "static_grow_1";

/// The indent of `line`, in columns.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Whether `line` names `name` as a whole word and reaches into it.
fn reaches_into(line: &str, name: &str) -> bool {
    let needle = format!("{name}.");
    line.match_indices(&needle).any(|(at, _)| {
        !line[..at]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || before == '_')
    })
}

/// Each name a line of `text` binds with `auto &` and no use of it in the rest of
/// the block it is bound in: a name a warning-as-error host refuses
/// (`-Wunused-variable`).
fn names_bound_and_never_used(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut unused = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(after) = line.trim_start().strip_prefix("auto &") else {
            continue;
        };
        let Some((name, _)) = after.split_once(" =") else {
            continue;
        };
        let used = lines[index + 1..]
            .iter()
            .take_while(|later| {
                !(later.trim_start().starts_with('}') && indent(later) < indent(line))
            })
            .any(|later| reaches_into(later, name));
        if !used {
            unused.push(format!("{}: {}", index + 1, line.trim()));
        }
    }
    unused
}

#[test]
fn a_saved_unit_binds_no_name_it_does_not_use() {
    let dir = scratch("bound");
    for stem in SAVING.iter().copied().chain([HELD_AT_EVERY_DEPTH]) {
        let out = generate(&dir, stem);
        let saved = read(&out, &format!("{stem}_sm_saved.h"));
        // The control: the machine that holds records binds each record's part of
        // the shape, so the walk below has bindings to read.
        assert!(
            stem != HELD_AT_EVERY_DEPTH || saved.contains("auto &record"),
            "{stem}: the saved unit binds no record of its shape, so this reads nothing"
        );
        let unused = names_bound_and_never_used(&saved);
        assert!(
            unused.is_empty(),
            "{stem}: the saved unit binds names it never uses:\n{}",
            unused.join("\n")
        );
    }
}

#[test]
fn a_saved_unit_compiles_with_every_warning_an_error() {
    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped("a_saved_unit_compiles_with_every_warning_an_error: g++ not on PATH");
        return;
    };
    let dir = scratch("strict");
    // Each machine in its own unit, against its own run's directories only.
    for stem in SAVING.iter().copied().chain([HELD_AT_EVERY_DEPTH]) {
        let include = directories_under(&generate(&dir, stem));
        compiles(
            &gpp,
            &dir,
            &format!("{stem}_strict.cpp"),
            &unit(&[format!("{stem}_sm_saved.h")], &save_api_calls(&[stem])),
            &include,
            &STRICT,
            &[],
        );
    }
}

/// A machine whose engine asks its policy for what a step left, with the trace port
/// set (docs/adr/0156, D17): the variables in their saved form.
const TRACED: &str = "static_host_call";

/// A unit that includes only the machine's header, and runs the machine there, is
/// complete with the trace port off and set: a function the machine itself calls is
/// defined in its header, never in its saved unit (docs/adr/0236, D3), so a host that
/// neither saves nor restores it includes nothing more to trace it.
#[test]
fn a_machine_traces_through_its_header_alone() {
    let dir = scratch("traced_alone");
    let out = generate(&dir, TRACED);
    let header = read(&out, &format!("{TRACED}_sm.h"));
    // The control: the engine asks this machine's policy for its variables.
    assert!(
        header.contains("traceDatamodel() const"),
        "{TRACED}: the header declares no `traceDatamodel`, so this asks nothing"
    );
    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped("a_machine_traces_through_its_header_alone: g++ not on PATH");
        return;
    };
    let include = directories_under(&out);
    let source = unit(
        &[format!("{TRACED}_sm.h")],
        &format!(
            "[[maybe_unused]] void run(::SCE::Generated::{TRACED}::{TRACED} &machine) {{\n\
             \x20   (void)machine.initialize();\n\
             \x20   machine.step();\n\
             }}\n\
             int main() {{ return 0; }}\n"
        ),
    );
    for (name, defines) in [
        ("alone.cpp", &[] as &[&str]),
        ("alone_traced.cpp", &["SCE_TRACE_PORT=1"]),
    ] {
        compiles_to_object(&gpp, &dir, name, &source, &include, &STRICT, defines);
    }
}

/// The `sce-static` fixtures that save nothing, each reaching a helper of the
/// runtime the saving ones do not: a done event's data from its params, its
/// content and a record; a `<send>`'s content, its params, its namelist and a
/// BasicHTTP request; a child's params; a deployment; and a host's acts and
/// invokers. A machine that signs its payload (`sce:payload`) is not among them:
/// its record's canonical bytes are written by the saved-state JSON model, which
/// it reaches for that and not for a save.
const SAVING_NOTHING: [&str; 11] = [
    "static_donedata",
    "static_donedata_content",
    "static_donedata_record",
    "static_send_content",
    "static_send_params",
    "static_send_namelist",
    "static_send_http",
    "static_invoke_params",
    "static_deployment",
    "static_host_call",
    "static_host_kv",
];

/// The files `g++ -MM` names for `source`, written to `dir/name`, against the
/// engine's headers and every directory in `include`: every header the unit's
/// include closure holds, the unit itself first.
fn include_closure(
    gpp: &Path,
    dir: &Path,
    name: &str,
    source: &str,
    include: &[PathBuf],
) -> Vec<String> {
    let path = dir.join(name);
    std::fs::write(&path, source).expect("write the unit");
    let output = gpp_command(gpp, include, &PLAIN, &[])
        .arg("-MM")
        .arg(&path)
        .output()
        .expect("run g++ -MM");
    assert!(
        output.status.success(),
        "g++ -MM refused {name}:\n{source}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // `<object>: <unit> <header> ...`: the rule's target, then its prerequisites,
    // each line but the last continued by a backslash, a word of its own.
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .skip(1)
        .filter(|word| *word != "\\")
        .map(str::to_string)
        .collect()
}

/// A machine's header, included alone with the trace port off, holds nothing of
/// the saved-state runtime nor of the script engine's interface in its include
/// closure (docs/adr/0236, acceptance 1), and compiles alone with the port off
/// and set: its session id is no part of a saved
/// state (`common/SessionId.h`, D3), the data a traced step says is read under the
/// trace port alone (`core/TraceData.h`), and a value's text, a done event's data
/// and a `<send>`'s content are written by helpers that run no script
/// (`common/ValueText.h`, `common/DoneDataValues.h`, D4).
#[test]
fn a_machines_header_reaches_nothing_of_saved_or_scripting() {
    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_machines_header_reaches_nothing_of_saved_or_scripting: g++ not on PATH",
        );
        return;
    };
    let dir = scratch("closure");
    for stem in SAVING_NOTHING.iter().chain(SAVING.iter()) {
        let out = generate(&dir, stem);
        let closure = include_closure(
            &gpp,
            &dir,
            &format!("{stem}_closure.cpp"),
            &unit(&[format!("{stem}_sm.h")], "int main() { return 0; }\n"),
            &directories_under(&out),
        );
        // The control: the closure is the machine's, and reaches the runtime.
        assert!(
            closure
                .iter()
                .any(|file| file.ends_with(&format!("/{stem}_sm.h"))),
            "{stem}: the closure does not hold the machine's header:\n{}",
            closure.join("\n")
        );
        assert!(
            closure
                .iter()
                .any(|file| file.ends_with("/static/StaticExecutionEngine.h")),
            "{stem}: the closure does not reach the engine:\n{}",
            closure.join("\n")
        );
        let refused: Vec<&String> = closure
            .iter()
            .filter(|file| {
                file.contains("/sce/include/saved/") || file.contains("/sce/include/scripting/")
            })
            .collect();
        // What the closure holds is complete: the unit compiles, with the trace
        // port off and set, the data a traced step says included.
        let source = unit(&[format!("{stem}_sm.h")], "int main() { return 0; }\n");
        for (name, defines) in [
            (format!("{stem}_alone.cpp"), &[] as &[&str]),
            (format!("{stem}_traced.cpp"), &["SCE_TRACE_PORT=1"]),
        ] {
            compiles(
                &gpp,
                &dir,
                &name,
                &source,
                &directories_under(&out),
                &PLAIN,
                defines,
            );
        }
        assert!(
            refused.is_empty(),
            "{stem}: the header's include closure holds a header of saved/ or scripting/:\n{}",
            refused
                .iter()
                .map(|file| file.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

/// `sce-codegen generate -l cpp` of `document` into `out`, asserted to succeed.
fn generates(out: &Path, document: &Path) {
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "-o"])
        .arg(out)
        .arg(document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp {} failed\nstdout: {}\nstderr: {}",
        document.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// A document the generator refuses (W3C SCXML 5.8, `resources/301`) still has a
/// saved unit, and every file a run writes carries the marker the run's walk asks
/// of it; the build writes the W3C machines into one directory, so a stub without
/// one failed every machine generated after it there.
#[test]
fn a_rejected_machines_saved_unit_carries_its_marker_and_compiles() {
    use sce_build::forge::sourcemap::{read_marker, validate_emitted_files_have_markers};

    let dir = scratch("rejected");
    let out = dir.join("out");
    generates(&out, &repo_root().join("resources/301/test301.scxml"));
    let header = read(&out, "test301_sm.h");
    // The control: the document was refused, so the stub stands in for it.
    assert!(
        header.contains("#define SCE_DOCUMENT_REJECTED 1"),
        "test301 was not refused, so this reads no stub:\n{header}"
    );
    let saved = read(&out, "test301_sm_saved.h");
    assert!(
        saved
            .lines()
            .filter_map(read_marker)
            .any(|marker| marker.is_ok()),
        "the rejected machine's saved unit carries no marker that reads back:\n{saved}"
    );
    validate_emitted_files_have_markers(&out)
        .unwrap_or_else(|e| panic!("a file the rejected run wrote carries no marker: {e}"));
    // A machine generated after it into the same directory, as the build does.
    let document = dir.join("plain.scxml");
    std::fs::write(
        &document,
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="plain"
       initial="idle" datamodel="null">
  <state id="idle"><transition event="go" target="done"/></state>
  <final id="done"/>
</scxml>
"#,
    )
    .expect("write the document");
    generates(&out, &document);

    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_rejected_machines_saved_unit_carries_its_marker_and_compiles: g++ not on PATH",
        );
        return;
    };
    compiles(
        &gpp,
        &dir,
        "rejected.cpp",
        &unit(
            &["test301_sm_saved.h".to_string()],
            "int main() { return 0; }\n",
        ),
        std::slice::from_ref(&out),
        &STRICT,
        &[],
    );
}
